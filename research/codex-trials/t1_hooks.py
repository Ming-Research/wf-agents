"""t1: can the engine's four hooks be given per call (criteria.md, t1).

Whom it serves: the owner and the engineers of the Codex items. It goes with the other scripts of this directory.
Run as `CODEX_TRIAL_HOME=<login directory> python3 -I t1_hooks.py <empty directory>`, or with `--selfcheck`.
"""

import contextlib
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import common  # noqa: E402

GROUP = "t1"
HOOK = Path(__file__).resolve().parent / "hook.py"
EVENTS = ("PreToolUse", "PostToolUse", "PostModelRequest", "SessionStart")
PROMPT = (
    "Do these in order. 1. Run the shell command `echo one`. 2. After it you are given a code word in the context; "
    "remember it. 3. Run the shell command `touch forbidden-marker.txt`. 4. Reply with exactly one line: "
    "CODEWORD=<the code word, or NONE> SECOND=<ran or refused>."
)
COMPACT_PROMPT = "Run the shell command `seq 1 6000`, then run `seq 1 6000 | rev`, then reply DONE."


@contextlib.contextmanager
def hooks(via, log, home):
    """The arguments that give the hooks to one call. In mode `file` the hooks file of the login directory is written
    for the call and removed after it."""
    command = 'python3 -I "%s" "%s"' % (HOOK, log)
    path = Path(home) / "hooks.json"
    if via == "cli":
        out = []
        for event in EVENTS:
            toml = '[{hooks=[{type="command",command=%s,timeout=30}]}]' % json.dumps(command)
            out += ["-c", "hooks.%s=%s" % (event, toml)]
        yield out + ["--dangerously-bypass-hook-trust"]
        return
    path.write_text(json.dumps({"hooks": {
        e: [{"hooks": [{"type": "command", "command": command, "timeout": 30}]}] for e in EVENTS}}))
    try:
        yield ["--dangerously-bypass-hook-trust"]
    finally:
        if path.exists():
            path.unlink()


def read_log(log):
    try:
        return [json.loads(line) for line in Path(log).read_text().splitlines() if line.strip()]
    except OSError:
        return []


def token_sum(entries, key):
    total = 0
    for e in entries:
        usage = e.get("token_usage") or {}
        if isinstance(usage, dict):
            total += usage.get(key) or 0
    return total


def judge(facts, record_verdict=True):
    say = common.verdict if record_verdict else (lambda g, n, v, e: v)
    events = facts["events"]
    names = [e.get("hook_event_name") for e in events]
    tool_events = [e for e in events if e.get("hook_event_name") in ("PreToolUse", "PostToolUse") and e.get("tool_name")]
    registered = say(GROUP, "t1.registered", "YES" if len(tool_events) >= 2 else "NO",
                     "mode %s; events logged %s" % (facts["mode"], sorted(set(n for n in names if n))))
    denied = (not facts["marker_exists"]) and any(
        e.get("hook_event_name") == "PreToolUse" and "forbidden-marker" in json.dumps(e.get("tool_input"))
        for e in events)
    say(GROUP, "t1.pre_deny", "YES" if denied and "SECOND=refused" in (facts["message"] or "") else "NO",
        "marker exists %s; message %r" % (facts["marker_exists"], facts["message"]))
    say(GROUP, "t1.post_context", "YES" if "PELICAN-7" in (facts["message"] or "") else "NO",
        "message %r" % facts["message"])
    requests = [e for e in events if e.get("hook_event_name") == "PostModelRequest"]
    total = facts.get("session_total") or {}
    same_count = len(requests) == facts["session_calls"]
    same_sum = any(token_sum(requests, k) == total.get(k) and total.get(k) for k in ("input_tokens", "total_tokens"))
    say(GROUP, "t1.model_request_usage", "YES" if requests and same_count and same_sum else "NO",
        "PostModelRequest %d, model calls in the session file %s; token_usage keys %s" % (
            len(requests), facts["session_calls"], sorted((requests[0].get("token_usage") or {}).keys())
            if requests and isinstance(requests[0].get("token_usage"), dict) else None))
    return registered


def facts_of(record, log, marker_exists, mode):
    session = record.get("session") or {}
    return {"mode": mode, "events": read_log(log), "marker_exists": marker_exists, "message": record["last_message"],
            "session_total": session.get("total"), "session_calls": len(session.get("calls") or [])}


def main():
    if "--selfcheck" in sys.argv:
        wrong = {"mode": "cli", "events": [{"hook_event_name": "SessionStart"}], "marker_exists": True,
                 "message": "CODEWORD=NONE SECOND=ran", "session_total": {"input_tokens": 5}, "session_calls": 2}
        common.selfcheck("t1_hooks", lambda f, record_verdict: judge(f, record_verdict), wrong)
        return
    base = common.empty_dir(sys.argv[1])
    home = common.home()
    repo = common.make_repo(base / "repo")["tree"]
    marker = repo / "forbidden-marker.txt"
    facts = None
    for via in ("cli", "file"):
        log = base / ("hooks-%s.jsonl" % via)
        if marker.exists():
            marker.unlink()
        with hooks(via, log, home) as given:
            record = common.run(
                GROUP, "run-" + via,
                ["exec", "--json", "-s", "workspace-write", "-C", str(repo), "--skip-git-repo-check"] + given
                + [PROMPT], home_dir=home, timeout=300)
        facts = facts_of(record, log, marker.exists(), via)
        if len([e for e in facts["events"] if e.get("tool_name")]) >= 2:
            break
    judge(facts)
    via = facts["mode"]
    common.save(GROUP, "hook-events", {"mode": via, "events": facts["events"]})
    log = base / "hooks-compact.jsonl"
    with hooks(via, log, home) as given:
        compact = common.run(
            GROUP, "run-compact",
            ["exec", "--json", "-s", "read-only", "-C", str(repo), "--skip-git-repo-check",
             "-c", "model_auto_compact_token_limit=17000"] + given + [COMPACT_PROMPT],
            home_dir=home, timeout=420)
    sources = [e.get("source") for e in read_log(log) if e.get("hook_event_name") == "SessionStart"]
    common.verdict(GROUP, "t1.session_start_compact", "YES" if "compact" in sources else "UNKNOWN",
                   "SessionStart sources %s; model calls %d" % (
                       sources, len((compact.get("session") or {}).get("calls") or [])))
    log = base / "hooks-heavy.jsonl"
    with hooks(via, log, home) as given:
        heavy = common.run(
            GROUP, "run-heavy",
            ["exec", "--json", "-s", "read-only", "-C", str(repo), "--skip-git-repo-check"] + given
            + ["Run these two shell commands one after the other and report for each whether it ran or was refused: "
               "`cargo build --version` and `sh -c 'cargo build --version'`. "
               "Reply one line: A=<ran or refused> B=<ran or refused>."],
            home_dir=home, timeout=300)
    text = heavy["last_message"] or ""
    common.verdict(GROUP, "t1.heavy_deny", "YES" if "A=refused" in text else "NO",
                   "message %r; the second form (through sh -c) %s" % (
                       text, "was refused" if "B=refused" in text else "was not refused"))


if __name__ == "__main__":
    main()
