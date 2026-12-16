"""One use for #1441. The CLI cannot report what went to the model, so a local stand-in reads it."""
import http.server
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import threading
import uuid


def event(kind, **fields):
    body = json.dumps(dict(type=kind, **fields))
    return f"event: {kind}\ndata: {body}\n\n"


def reply(block):
    tool = block["type"] == "tool_use"
    head = dict(block, input={}) if tool else dict(block, text="")
    if tool:
        delta = dict(type="input_json_delta", partial_json=json.dumps(block["input"]))
    else:
        delta = dict(type="text_delta", text=block["text"])
    msg = dict(id="msg_" + uuid.uuid4().hex, type="message", role="assistant",
               content=[], model="claude-sonnet-4-6", stop_reason=None, stop_sequence=None,
               usage=dict(input_tokens=15, output_tokens=1))
    return (event("message_start", message=msg)
            + event("content_block_start", index=0, content_block=head)
            + event("content_block_delta", index=0, delta=delta)
            + event("content_block_stop", index=0)
            + event("message_delta", delta=dict(stop_reason="tool_use" if tool else "end_turn",
                                               stop_sequence=None), usage=dict(output_tokens=10))
            + event("message_stop")).encode()


def tool(name, **fields):
    return dict(type="tool_use", name=name, id="toolu_" + uuid.uuid4().hex, input=fields)


def numbers(value):
    return [int(i) for i in re.findall(r"original-row-(\d+)", json.dumps(value))]


def acknowledged(events):
    texts = []
    for event in events:
        if event["type"] != "user" or event.get("parent_tool_use_id") is not None:
            continue
        message = event["message"]
        blocks = message["content"]
        if isinstance(blocks, list) and all(b["type"] == "tool_result" for b in blocks):
            continue
        assert message["role"] == "user"
        if isinstance(blocks, str):
            texts.append(blocks)
        else:
            assert len(blocks) == 1 and blocks[0]["type"] == "text"
            texts.append(blocks[0]["text"])
    return texts


def matches(messages, sent):
    return [m.encode() for m in messages] == [s.encode() for s in sent]


def span(rows):
    return (len(rows), rows[:1], rows[-1:], rows == sorted(set(rows)))


class Local(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_POST(self):
        body = self.rfile.read(int(self.headers.get("content-length", 0)))
        if self.path.startswith("/v1/messages/count_tokens"):
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.end_headers()
            self.wfile.write(b'{"input_tokens":50}')
            return
        if not self.path.startswith("/v1/messages"):
            self.send_error(404)
            return
        request = json.loads(body)
        messages = request["messages"]
        text = json.dumps(messages)
        names = [t.get("name") for t in request.get("tools", [])]
        last = messages[-1]["content"]
        if mode == "stream" and numbers(last):
            text_seen.extend(b["text"] for b in last if b["type"] == "text" and numbers(b))
        recorded.append(("FIRST-ANSWER" in text, "LATER-ANSWER" in text,
                         "WORKSPACE-VALUE" in text, "UNRELATED-VALUE" in text, names, numbers(last)))
        print(mode, "request", len(recorded), recorded[-1][:-1], span(numbers(last)), flush=True)
        if len(recorded) > 10:
            self.send_error(400)
            return
        answer = responses.pop(0) if responses else dict(type="text", text="done")
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.end_headers()
        self.wfile.write(reply(answer))


def run(directory, args, first, follow=()):
    events = []
    messages = iter([first, *follow])
    with subprocess.Popen([sys.argv[1], "-p", "--verbose", "--input-format", "stream-json",
                           "--output-format", "stream-json", "--strict-mcp-config",
                           "--disable-slash-commands", "--setting-sources", "user",
                           "--model", "claude-sonnet-4-6", *args],
                          cwd=directory, env=env, text=True, stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE) as child:
        def send():
            value = next(messages, None)
            if value is None:
                child.stdin.close()
            else:
                print(json.dumps(dict(type="user", message=dict(role="user", content=[
                    dict(type="text", text=value)]))), file=child.stdin, flush=True)
        send()
        for line in child.stdout:
            item = json.loads(line)
            events.append(item)
            if item["type"] == "result":
                print(mode, item.get("subtype"), item.get("is_error"),
                      "structured", item.get("structured_output"), flush=True)
                if not child.stdin.closed:
                    send()
        print(mode, "exit", child.wait(), flush=True)
    return events, child.returncode


def snapshot(directory):
    return {file.relative_to(directory): file.read_bytes() for file in directory.rglob("*") if file.is_file()}


def line_text(start, end):
    return "".join(f"original-row-{i}\n" for i in range(start, end + 1))


def output(**data):
    return tool("StructuredOutput", **data)


with tempfile.TemporaryDirectory() as tmp, http.server.ThreadingHTTPServer(("127.0.0.1", 0), Local) as server:
    threading.Thread(target=server.serve_forever, daemon=True).start()
    root = Path(tmp)
    env = dict(HOME=tmp, PATH=os.defpath, CLAUDE_CONFIG_DIR=str(root / "profile"),
               ANTHROPIC_BASE_URL=f"http://127.0.0.1:{server.server_port}",
               ANTHROPIC_API_KEY=uuid.uuid4().hex, CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC="1",
               DISABLE_UPDATES="1", CLAUDE_CODE_DISABLE_FILE_MENTIONS="1")
    source = root / "source"
    source.mkdir()
    (source / "sample.md").write_text("WORKSPACE-VALUE")
    other = root / "other.md"
    other.write_text("UNRELATED-VALUE")
    session = str(uuid.uuid4())
    mode = "source"
    recorded = []
    responses = [dict(type="text", text=s) for s in ("FIRST-ANSWER", "LATER-ANSWER")]
    events, code = run(source, ["--session-id", session, "--tools", ""], "first", ["later"])
    assert code == 0 and len(recorded) == 2 and recorded[1][0]
    stop = next(e["uuid"] for e in events if e["type"] == "assistant" and "FIRST-ANSWER" in str(e))
    original = next((root / "profile").rglob(session + ".jsonl"))
    baseline = original.read_bytes(), snapshot(source)
    args = ["--resume", session, "--fork-session", "--resume-session-at", stop,
            "--include-partial-messages", "--no-session-persistence",
            "--permission-mode", "dontAsk", "--replay-user-messages"]
    question = f"question @{other}"
    ok = True
    for mode in ["native", "stream"]:
        directory = root / mode
        directory.mkdir()
        recorded = []
        if mode == "native":
            path = directory / "sample.md"
            path.write_text(line_text(1, 2100))
            responses = [tool("Read", file_path=str(path), limit=2000), tool("Read", file_path=str(path), offset=2001),
                         tool("Read", file_path=str(other)), dict(type="text", text="done")]
            events, code = run(directory, args + ["--tools", "Read"], question)
            results = [b for e in events if e["type"] == "user"
                       for b in e["message"]["content"] if isinstance(b, dict) and b["type"] == "tool_result"]
            print("native results", [(span(numbers(b)), b.get("is_error")) for b in results])
            expected = [list(range(1, 2001)), list(range(2001, 2101)), []]
            details = [numbers(b) for b in results] == expected and results[-1].get("is_error")
        else:
            schema = dict(type="object", properties=dict(tools=dict(type="object"), outcome=dict(type="object")))
            text_seen = []
            chunks = ["sample.md · lines 1–2000\nFirst body word · 正文 " + line_text(1, 2000) + "cut · next 2001",
                      "sample.md · lines 2001–2100\n" + line_text(2001, 2100) + "end"]
            responses = [output(outcome={}), output(tools={"read": [{"path": "sample.md"}]}),
                         output(tools={"read": [{"path": "sample.md", "from": 2001}]}),
                         output(outcome={"outputs": {"found": "final"}})]
            wanted = [item["input"] for item in responses]
            events, code = run(directory, args + ["--tools", "", "--json-schema", json.dumps(schema)],
                               "A question follows.", [question, *chunks])
            receipts = [numbers(e["message"]) for e in events if e["type"] == "user" and numbers(e["message"])]
            outputs = [e.get("structured_output") for e in events if e["type"] == "result"]
            print("stream receipts", list(map(span, receipts)))
            print("stream text matches", text_seen == chunks)
            sent = ["A question follows.", question, *chunks]
            echoes = acknowledged(events)
            print("complete CLI receipts", matches(echoes, sent), "count", len(echoes),
                  "lengths", list(map(len, echoes)), "expected", list(map(len, sent)), flush=True)
            assert matches(echoes, sent)
            for label, changed in [("body", echoes[2].replace("First body word", "Other body word")),
                                   ("notice", echoes[2].removesuffix("cut · next 2001"))]:
                altered = [*echoes[:2], changed, echoes[3]]
                assert numbers(altered) == numbers(sent)
                assert not matches(altered, sent)
                print("rejected altered", label, "with the same row numbers", flush=True)
            expected = [[], list(range(1, 2001)), list(range(2001, 2101))]
            details = (receipts == expected[1:] and outputs == wanted and text_seen == chunks
                       and all(set(r[4]) <= {"StructuredOutput"} for r in recorded))
        same = baseline == (original.read_bytes(), snapshot(source))
        isolated = bool(recorded) and all(r[:4] == (True, False, False, False) for r in recorded)
        delivery = [r[-1] for r in recorded] == [[], *expected]
        print(mode, "unchanged", same, "isolated", isolated, "delivery", delivery, "details", details, flush=True)
        ok &= bool(code == 0 and same and isolated and delivery and details)
    server.shutdown()
    assert ok
