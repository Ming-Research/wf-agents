"""t6: what each kind of failure is reported as, in what words, with what exit code (criteria.md, t6).

Whom it serves: the owner and the engineers of the Codex items. It goes with the other scripts of this directory.
Run as `CODEX_TRIAL_HOME=<login directory> python3 -I t6_failures.py <empty directory>`, or with `--selfcheck`.
The usage limit is not reached on purpose: it is only looked for in what the trials wrote.
"""

import json
import random
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import common  # noqa: E402

GROUP = "t6"
CASES = ("bad_model", "made_up_login", "bad_api_key", "no_network", "large_input", "past_window", "too_many_characters",
         "schema_not_strict", "unknown_session")


def final_of(record):
    """The words that end a failed call: the `turn.failed` message, else the `Error:` line on standard error."""
    for e in reversed(record["events"]):
        if e.get("type") == "turn.failed":
            return (e.get("error") or {}).get("message") or e.get("message")
    lines = [l for l in (record["stderr"] or "").splitlines() if l.startswith("Error")]
    return lines[-1] if lines else None


def notices_of(record):
    return [e.get("message") for e in record["events"] if e.get("type") == "error"
            and str(e.get("message")).startswith("Reconnecting")]


def words(record):
    text = final_of(record) or ""
    text = re.sub(r"[0-9a-f]{8}-[0-9a-f-]{27}|\d+", "N", text)
    return " ".join(text.split())[:80]


def judge(records, record_verdict=True):
    say = common.Says(record_verdict)
    prints = {name: (r["exit"], words(r)) for name, r in records.items()}
    for name, r in records.items():
        twins = [other for other, p in prints.items() if other != name and p == prints[name]]
        if r["exit"] == 0:
            say(GROUP, "t6." + name, "UNKNOWN", "the call did not fail: it ended with exit 0 and used %s input tokens" % (
                (r.get("usage") or {}).get("input_tokens")))
            continue
        notices = notices_of(r)
        say(GROUP, "t6." + name, "NO" if twins or not final_of(r) and not r["timed_out"] else "YES",
            "exit %s%s; final words %r; %d notices before it%s; events %s; same as %s" % (
                r["exit"], " (stopped by the script after its time)" if r["timed_out"] else "", final_of(r), len(notices),
                " (the last: %r)" % notices[-1] if notices else "", [t for t in r.get("event_order", [])][:8] or
                [e.get("type") for e in r["events"]][:8], twins or "none"))
    hits = [name for name, r in records.items()
            if re.search(r"usage limit|rate.?limit", json.dumps(r["error_messages"]) + (r["stderr"] or ""), re.I)]
    say(GROUP, "t6.usage_limit", "YES" if hits else "UNKNOWN",
        "a usage-limit report appeared in %s" % hits if hits else "not reached; it is not caused on purpose")
    return say.out


def main():
    if "--selfcheck" in sys.argv:
        same = {"exit": 1, "error_messages": ["boom"], "stderr": "", "timed_out": False,
                "events": [{"type": "turn.failed", "error": {"message": "boom"}}]}
        none = {"exit": 1, "error_messages": [], "stderr": "", "timed_out": False, "events": []}
        common.selfcheck("t6_failures", lambda r, record_verdict: judge(r, record_verdict),
                         [{"bad_model": dict(same), "unknown_session": dict(same), "no_final": dict(none)}],
                         allow=("t6.usage_limit",))
        return
    base = common.empty_dir(sys.argv[1])
    home = common.home()
    only = sys.argv[sys.argv.index("--only") + 1].split(",") if "--only" in sys.argv else list(CASES)
    only = [name for name in only if name != "none"]
    work = base / "work"
    work.mkdir()
    flags = ["--json", "--skip-git-repo-check", "-s", "read-only"]
    here = ["-C", str(work)]
    fake = base / "fake-home"
    fake.mkdir()
    (fake / "auth.json").write_text(json.dumps({
        "OPENAI_API_KEY": None, "last_refresh": "2020-01-01T00:00:00Z",
        "tokens": {"id_token": "a.b.c", "access_token": "x", "refresh_token": "y", "account_id": "z"}}))
    empty = base / "empty-home"
    empty.mkdir()
    proxy = {"HTTPS_PROXY": "http://127.0.0.1:9", "HTTP_PROXY": "http://127.0.0.1:9", "ALL_PROXY": "http://127.0.0.1:9"}
    schema = base / "loose.json"
    schema.write_text(json.dumps({"type": "object", "properties": {"a": {"type": "string"}}}))
    random.seed(4711)

    def long_text(n):
        return " ".join("w%07d" % random.randrange(10 ** 7) for _ in range(n)) + "\nReply OK."

    plans = {
        "bad_model": dict(args=["exec", *flags, *here, "-m", "no-such-model-4711", common.one_word_prompt()], home_dir=home),
        "made_up_login": dict(args=["exec", *flags, *here, common.one_word_prompt()], home_dir=fake),
        "bad_api_key": dict(args=["exec", *flags, *here, common.one_word_prompt()], home_dir=empty,
                            env_set={"CODEX_API_KEY": "sk-not-a-real-key-4711"}),
        "no_network": dict(args=["exec", *flags, *here, common.one_word_prompt()], home_dir=home, env_set=proxy, timeout=150),
        "large_input": dict(args=["exec", *flags, *here, "-"], stdin_text=long_text(100000), home_dir=home, timeout=300),
        "past_window": dict(args=["exec", *flags, *here, "-"], stdin_text=long_text(115500), home_dir=home, timeout=300),
        "too_many_characters": dict(args=["exec", *flags, *here, "-"], stdin_text=long_text(150000), home_dir=home),
        "schema_not_strict": dict(args=["exec", *flags, *here, "--output-schema", str(schema), common.one_word_prompt()],
                                  home_dir=home),
        "unknown_session": dict(args=["exec", "resume", "--json", "--skip-git-repo-check",
                                      "00000000-0000-0000-0000-000000000000", "hello"], home_dir=home, cwd=str(work)),
    }
    for name in only:
        plan = dict(plans[name])
        plan.setdefault("timeout", 120)
        common.run(GROUP, name, **plan)
    records = {name: json.loads((common.RESULTS / GROUP / (name + ".json")).read_text()) for name in CASES
               if (common.RESULTS / GROUP / (name + ".json")).exists()}
    judge(records)


if __name__ == "__main__":
    main()
