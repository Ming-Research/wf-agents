"""Does the agents' program, forked at a message before its session was compacted, send the model the session as it
stood at that message? Run as

    python3 -I fork-before-compaction.py <program> <session file> <before> <after> <empty directory>

where <session file> is a session's file of the program (`<id>.jsonl`, its side directory beside it), <before> the last
message of a round that ended before the session's compaction and <after> that of a round that ended after it. It
copies the session into the directory, runs the program three times on the copy (forked at <before>, at <after>, and
at the session's end) with the model's API pointed at a server of its own that keeps each request and answers it with
an error, so that no model is called, and prints what the first request of each holds (see fork-before-compaction.md).

Whom it serves: whoever checks again, once the program changes how it loads a session, whether a fork may begin before
a compaction. It is kept with its report.
"""

import json
import os
import re
import shutil
import subprocess
import sys
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

PROGRAM, SESSION, BEFORE, AFTER, DIR = sys.argv[1:6]
SUMMARY = "continued from a previous conversation"

requests = []


class Keep(BaseHTTPRequestHandler):
    """Keeps each request the program sends and answers it with an error; the program tries a few times, then ends."""

    def do_POST(self):
        body = self.rfile.read(int(self.headers.get("content-length") or 0))
        requests.append((self.path, body))
        said = json.dumps({"type": "error", "error": {"type": "invalid_request_error", "message": "kept, not answered"}})
        self.send_response(400)
        self.send_header("content-type", "application/json")
        self.send_header("content-length", str(len(said)))
        self.end_headers()
        self.wfile.write(said.encode())

    def do_GET(self):
        requests.append((self.path, b""))
        self.send_response(404)
        self.send_header("content-length", "0")
        self.end_headers()

    def log_message(self, *_):
        pass


def pieces(row):
    """The texts and the tool calls' ids of a message of the session's file, by which it is found in a request."""
    content = (row.get("message") or {}).get("content")
    if isinstance(content, str):
        return [content] if len(content) > 8 else []
    out = []
    for part in content or []:
        if not isinstance(part, dict):
            continue
        out.append({"text": part.get("text"), "tool_use": part.get("id"), "tool_result": part.get("tool_use_id")}.get(
            part.get("type")))
    return [p for p in out if p and len(p) > 8]


def compare(rows, at, sent):
    """Of the chain that ends at the message `at` and of the messages written after it, how many the request holds."""
    blob = json.dumps(sent["messages"])
    held = lambda row: all(json.dumps(p)[1:-1][:400] in blob for p in pieces(row))
    by = {r["uuid"]: (i, r) for i, r in enumerate(rows) if r.get("uuid")}
    chain, u = [], at
    while u in by:
        chain.append(by[u][1])
        u = by[u][1].get("parentUuid")
    said = [r for r in chain if r.get("type") in ("user", "assistant") and pieces(r)]
    own = {p for r in chain for p in pieces(r)}
    line = by[at][0]
    later = [r for i, r in by.values() if i > line and r.get("type") in ("user", "assistant") and not r.get("isSidechain")]
    later = [r for r in later if pieces(r) and not set(pieces(r)) <= own]
    return {
        "chain": len(said),
        "held": sum(held(r) for r in said),
        "later held": sum(held(r) for r in later),
        "summary": SUMMARY in blob,
    }


def run(name, at, rows, port):
    """Runs the program forked on a fresh copy of the session, at `at` or at its end, and gives its first request."""
    cwd = os.path.realpath(os.path.join(DIR, name, "cwd"))
    config = os.path.join(DIR, name, "config")
    os.makedirs(cwd)
    projects = os.path.join(config, "projects", re.sub(r"[^A-Za-z0-9]", "-", cwd))
    os.makedirs(projects)
    shutil.copy(SESSION, projects)
    side = SESSION[: -len(".jsonl")]
    if os.path.isdir(side):
        shutil.copytree(side, os.path.join(projects, os.path.basename(side)))
    session = os.path.basename(side)
    args = [PROGRAM, "-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose",
            "--resume", session, "--fork-session"]
    if at:
        args += ["--resume-session-at", at]
    env = {"HOME": cwd, "PATH": "/usr/bin:/bin", "CLAUDE_CONFIG_DIR": config,
           "ANTHROPIC_BASE_URL": f"http://127.0.0.1:{port}", "ANTHROPIC_API_KEY": "sk-ant-kept-not-sent",
           "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC": "1", "DISABLE_AUTOUPDATER": "1"}
    message = json.dumps({"type": "user", "message": {"role": "user", "content": [{"type": "text", "text": "Say OK."}]}})
    first = len(requests)
    done = subprocess.run(args, input=message + "\n", capture_output=True, text=True, cwd=cwd, env=env, timeout=120)
    sent = [json.loads(body) for path, body in requests[first:] if path.startswith("/v1/messages") and body]
    print(f"{name}: exit {done.returncode}, {len(sent)} requests to the model", end="")
    if not sent:
        print(f"; it said: {(done.stdout + done.stderr)[-400:]}")
        return
    print(f", the first of {len(sent[0]['messages'])} messages")
    return sent[0]


def main():
    rows = [json.loads(line) for line in open(SESSION)]
    bounds = [(i + 1, r.get("version")) for i, r in enumerate(rows) if r.get("subtype") == "compact_boundary"]
    line_of = {r["uuid"]: i + 1 for i, r in enumerate(rows) if r.get("uuid")}
    print(f"session: {len(rows)} lines, compaction boundaries at lines (written by version) {bounds}")
    print(f"before: line {line_of.get(BEFORE)}; after: line {line_of.get(AFTER)}; last line: {len(rows)}")
    print("program:", subprocess.run([PROGRAM, "--version"], capture_output=True, text=True).stdout.strip())
    server = ThreadingHTTPServer(("127.0.0.1", 0), Keep)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    last = next(r["uuid"] for r in reversed(rows) if r.get("type") in ("user", "assistant") and r.get("uuid")
                and not r.get("isSidechain"))
    for name, at in [("before", BEFORE), ("after", AFTER), ("end", None)]:
        sent = run(name, at, rows, server.server_address[1])
        if sent:
            print(f"  against the chain ending at {name}'s message:", compare(rows, at or last, sent))
            if name == "after":
                print("  against the chain ending at before's message:", compare(rows, BEFORE, sent))
    server.shutdown()


main()
