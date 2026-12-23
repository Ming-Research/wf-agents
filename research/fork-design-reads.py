"""For #1758: what a CLI version sends to the model in the engine's isolated fork. A local stand-in reads it.

Prints observations; see fork-design-reads.md for the question and what rejects each approach."""
import http.server
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import threading
import time
import uuid

CLAUDE, AUTH = sys.argv[1], sys.argv[2]
# The program that records the source session: an older version, where one is given.
RECORDER = sys.argv[3] if len(sys.argv) > 3 else CLAUDE
MODEL = "claude-sonnet-4-6"
SCHEMA = json.dumps(dict(type="object", properties=dict(tools=dict(type="object"), outcome=dict(type="object"))))
# The variables `crates/claude/src/start.rs` gives every start, and the isolated fork's own.
ENGINE = dict(CLAUDE_CODE_DISABLE_BACKGROUND_TASKS="1", CLAUDE_CODE_ENABLE_FINE_GRAINED_TOOL_STREAMING="0")
MARKERS = ["UNREAD-VALUE", "CHANGED-VALUE", "MENTIONED-VALUE", "PROFILE-MEMORY", "CWD-MEMORY", "PARENT-AGENTS",
           "CWD-AGENTS", "LATER-ANSWER", "AFTER-CUT"]

requests, responses, arrived = [], [], []


def event(kind, **fields):
    return f"event: {kind}\ndata: {json.dumps(dict(type=kind, **fields))}\n\n"


def reply(block):
    tool = block["type"] == "tool_use"
    head = dict(block, input={}) if tool else dict(block, text="")
    delta = (dict(type="input_json_delta", partial_json=json.dumps(block["input"])) if tool
             else dict(type="text_delta", text=block["text"]))
    msg = dict(id="msg_" + uuid.uuid4().hex, type="message", role="assistant", content=[], model=MODEL,
               stop_reason=None, stop_sequence=None, usage=dict(input_tokens=15, output_tokens=1))
    return (event("message_start", message=msg) + event("content_block_start", index=0, content_block=head)
            + event("content_block_delta", index=0, delta=delta) + event("content_block_stop", index=0)
            + event("message_delta", delta=dict(stop_reason="tool_use" if tool else "end_turn", stop_sequence=None),
                    usage=dict(output_tokens=10)) + event("message_stop")).encode()


def tool(name, **fields):
    return dict(type="tool_use", name=name, id="toolu_" + uuid.uuid4().hex, input=fields)


def text(value):
    return dict(type="text", text=value)


class Local(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_POST(self):
        body = self.rfile.read(int(self.headers.get("content-length", 0)))
        counting = self.path.startswith("/v1/messages/count_tokens")
        if counting or not self.path.startswith("/v1/messages"):
            self.send_response(200 if counting else 404)
            self.send_header("Content-Type", "application/json")
            self.end_headers()
            self.wfile.write(b'{"input_tokens":50}' if counting else b"{}")
            return
        arrived.append(time.monotonic())
        requests.append(json.loads(body))
        if len(requests) > 12:
            self.send_error(400)
            return
        answer = responses.pop(0) if responses else text("done")
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.end_headers()
        self.wfile.write(reply(answer))


def line(value):
    return json.dumps(dict(type="user", message=dict(role="user", content=[text(value)])))


def start(directory, args, env, binary=CLAUDE):
    return subprocess.Popen(
        [binary, "-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose",
         "--include-partial-messages", "--model", MODEL, "--append-system-prompt", "SYSTEM-WORDS",
         "--strict-mcp-config", "--disable-slash-commands", *args],
        cwd=directory, env=env, text=True, stdin=subprocess.PIPE, stdout=subprocess.PIPE)


def run(directory, args, env, sent, binary=CLAUDE):
    queue, events = list(sent), []
    with start(directory, args, env, binary) as child:
        def send():
            if queue:
                child.stdin.write(line(queue.pop(0)) + "\n")
                child.stdin.flush()
            else:
                child.stdin.close()
        send()
        for raw in child.stdout:
            item = json.loads(raw)
            events.append(item)
            if item["type"] == "result" and not child.stdin.closed:
                send()
    return events, child.returncode


def blocks(content):
    return [text(content)] if isinstance(content, str) else content


def show(label, value, bound=400):
    print(label, json.dumps(value, ensure_ascii=False)[:bound], flush=True)


def echoes(events):
    found = []
    for e in events:
        if e["type"] != "user":
            continue
        content = blocks(e["message"]["content"])
        if all(b["type"] == "tool_result" for b in content):
            continue
        found.append([b.get("text") for b in content])
    return found


with tempfile.TemporaryDirectory() as tmp, http.server.ThreadingHTTPServer(("127.0.0.1", 0), Local) as server:
    threading.Thread(target=server.serve_forever, daemon=True).start()
    root = Path(tmp)
    profile, source, other = root / "profile", root / "source", root / "mentioned.md"
    for directory in (profile, source):
        directory.mkdir()
    env = dict(ENGINE, HOME=tmp, PATH=os.defpath, CLAUDE_CONFIG_DIR=str(profile),
               ANTHROPIC_BASE_URL=f"http://127.0.0.1:{server.server_port}",
               CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC="1", DISABLE_UPDATES="1")
    # As an account is given: a key, or a subscription's token, both made up here.
    env[AUTH] = ("sk-ant-oat01-" if "OAUTH" in AUTH else "") + uuid.uuid4().hex
    watched = source / "watched.md"
    watched.write_text("ORIGINAL-VALUE\n")
    (source / "unread.md").write_text("UNREAD-VALUE\n")
    other.write_text("MENTIONED-VALUE\n")
    session = str(uuid.uuid4())
    responses[:] = [tool("Read", file_path=str(watched)), text("FIRST-ANSWER"), text("LATER-ANSWER")]
    events, code = run(source, ["--setting-sources", "user", "--settings", '{"autoMemoryEnabled":false}',
                                "--tools", "Read", "--allowedTools", "Read", "--session-id", session],
                       env, ["first", "later"], RECORDER)
    stop = next(e["uuid"] for e in events if e["type"] == "assistant" and "FIRST-ANSWER" in json.dumps(e))
    print("source exit", code, "requests", len(requests), flush=True)
    original = next(profile.rglob(session + ".jsonl"))
    baseline = original.read_bytes()
    time.sleep(1.1)
    watched.write_text("CHANGED-VALUE\n")
    (profile / "CLAUDE.md").write_text("PROFILE-MEMORY\n")
    (root / "AGENTS.md").write_text("PARENT-AGENTS\n")

    isolated = ["--json-schema", SCHEMA, "--settings", '{"autoMemoryEnabled":false}', "--setting-sources", "",
                "--tools", "", "--resume", session, "--fork-session", "--resume-session-at", stop,
                "--disallowedTools", "mcp__*", "--permission-mode", "dontAsk", "--no-session-persistence",
                "--replay-user-messages"]
    sent = ["A question follows.", f"question @{other}", f"reply one @{other} @{source / 'unread.md'} 正文",
            "reply two\ncut · next 2"]
    # "copied": the recorded session's one file, alone in a new directory of settings, as a rehearsal would use it.
    copied = root / "copied-profile"
    (copied / original.relative_to(profile)).parent.mkdir(parents=True)
    # The copy ends at the cut, then holds one message of the trial's own, which no request may hold.
    # The recorded lines are kept byte for byte: rewritten with other spacing, the program found no conversation.
    lines = baseline.decode().splitlines()
    records = [json.loads(one) for one in lines]
    cut = next(i for i, one in enumerate(records) if one.get("uuid") == stop)
    template = next(one for one in records[:cut] if one.get("type") == "user")
    stamp = [one["timestamp"] for one in records if "timestamp" in one][-1]
    after = dict(template, uuid=str(uuid.uuid4()), parentUuid=stop, timestamp=stamp,
                 message=dict(role="user", content="AFTER-CUT"))
    (copied / original.relative_to(profile)).write_text("".join(one + "\n" for one in lines[:cut + 1]) + json.dumps(after, separators=(",", ":")) + "\n")
    (copied / "CLAUDE.md").write_text("PROFILE-MEMORY\n")
    for label in ("engine", "control-mentions-on", "copied", "control-no-cut", "proxy-set", "proxy-exempt"):
        mentions_off = label != "control-mentions-on"
        directory = root / label
        directory.mkdir()
        (directory / "CLAUDE.md").write_text("CWD-MEMORY\n")
        (directory / "AGENTS.md").write_text("CWD-AGENTS\n")
        requests.clear()
        responses[:] = [tool("StructuredOutput", outcome={}),
                        tool("StructuredOutput", tools={"read": [{"path": "a"}]}),
                        tool("StructuredOutput", tools={"read": [{"path": "b"}]}),
                        tool("StructuredOutput", outcome={"outputs": {"found": "final"}})]
        given = dict(env, CLAUDE_CODE_DISABLE_FILE_MENTIONS="1") if mentions_off else env
        arguments = isolated
        if label in ("copied", "control-no-cut", "proxy-set", "proxy-exempt"):
            given = dict(given, CLAUDE_CONFIG_DIR=str(copied))
        if label == "control-no-cut":
            at = isolated.index("--resume-session-at")
            arguments = isolated[:at] + isolated[at + 2:]
        if label == "proxy-set":
            # A proxy nothing listens at: does the program send its requests for 127.0.0.1 there?
            given = dict(given, HTTP_PROXY="http://127.0.0.1:9", HTTPS_PROXY="http://127.0.0.1:9")
        if label == "proxy-exempt":
            given = dict(given, HTTP_PROXY="http://127.0.0.1:9", HTTPS_PROXY="http://127.0.0.1:9",
                         NO_PROXY="127.0.0.1")
        if label == "proxy-set":
            child = start(directory, arguments, given)
            try:
                child.communicate(line(sent[0]) + "\n", timeout=30)
            except subprocess.TimeoutExpired:
                child.kill()
                child.communicate()
            print(f"== {label}: requests reaching the stand-in {len(requests)}", flush=True)
            continue
        events, code = run(directory, arguments, given, sent)
        print(f"== {label}: exit {code}, requests {len(requests)}", flush=True)
        for e in events:
            if e["type"] == "system" and e.get("subtype") == "init":
                show("init keys", sorted(e), 900)
                show("init", {k: e.get(k) for k in ("claude_code_version", "tools", "mcp_servers", "agents", "skills",
                                                     "slash_commands", "plugins", "memory_paths")}, 900)
                break
        kinds = []
        for e in events:
            kind = e["type"] + ":" + str(e.get("subtype") or e.get("event", {}).get("type") or "")
            if e.get("parent_tool_use_id"):
                kind += " (parented)"
            if not kinds or kinds[-1][0] != kind:
                kinds.append([kind, 1])
            else:
                kinds[-1][1] += 1
        show("events", kinds, 4000)
        heard = echoes(events)
        print("echoes equal the sent texts", heard == [[s] for s in sent], len(heard), flush=True)
        results = [e.get("structured_output") for e in events if e["type"] == "result"]
        show("results", results, 900)
        for marker in MARKERS:
            print("marker", marker, "in a request", any(marker in json.dumps(r) for r in requests), flush=True)
        if requests:
            last = requests[-1]
            show("request tools", [t.get("name") for t in last.get("tools", [])])
            for block in blocks(last.get("system", [])):
                show("system block", block.get("text"), 200)
            for i, message in enumerate(last["messages"]):
                for block in blocks(message["content"]):
                    shown = {k: v for k, v in block.items() if k not in ("cache_control", "id", "tool_use_id")}
                    show(f"message {i} {message['role']}", shown, 500)
        print("history up to the cut in every request", all("FIRST-ANSWER" in json.dumps(r) for r in requests), flush=True)
        print("source session unchanged", original.read_bytes() == baseline, flush=True)

    # Whether a reply of about the largest size the engine sends, 256 KiB, is echoed and sent to the model whole.
    large = "".join(f"row {n:05} 正文\n" for n in range(15400))
    directory = root / "large"
    directory.mkdir()
    requests.clear()
    responses[:] = [tool("StructuredOutput", outcome={}),
                    tool("StructuredOutput", tools={"read": [{"path": "a"}]}),
                    tool("StructuredOutput", tools={"read": [{"path": "b"}]}),
                    tool("StructuredOutput", outcome={"outputs": {"found": "final"}})]
    sent_large = [sent[0], "a question", large, large]
    events, code = run(directory, isolated, dict(env, CLAUDE_CODE_DISABLE_FILE_MENTIONS="1"), sent_large)
    print(f"== large: exit {code}, requests {len(requests)}, bytes {len(large.encode())}", flush=True)
    print("large echoes equal the sent texts", echoes(events) == [[s] for s in sent_large], flush=True)
    whole = sum(1 for m in requests[-1]["messages"] for b in blocks(m["content"]) if b.get("text") == large)
    print("large replies whole in the last request", whole, flush=True)

    # Whether a request reaches the model's endpoint where the program is killed as soon as its first report is read.
    for trial in range(10):
        directory = root / f"kill-{trial}"
        directory.mkdir()
        requests.clear()
        arrived.clear()
        responses.clear()
        child = start(directory, isolated, dict(env, CLAUDE_CODE_DISABLE_FILE_MENTIONS="1"))
        child.stdin.write(line(sent[0]) + "\n")
        child.stdin.flush()
        before = []
        for raw in child.stdout:
            item = json.loads(raw)
            before.append(item["type"] + ":" + str(item.get("subtype", "")))
            if item["type"] == "system" and item.get("subtype") == "init":
                read_at = time.monotonic()
                early = len(arrived)
                child.kill()
                break
        child.wait()
        time.sleep(1)
        print("kill", trial, "lines up to init", before, "requests before init was read", early,
              "after the kill", len(arrived), "ms after", [round((a - read_at) * 1000) for a in arrived], flush=True)
    server.shutdown()
