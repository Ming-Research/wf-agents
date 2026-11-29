"""t3: how much of the prompt cache a resume, a change of effort, a fork, a keep-warm ping and a resume after a gap read,
on the session t8 made (criteria.md, t3).

Whom it serves: the owner and the engineers of the Codex items. It goes with the other scripts of this directory.
Run as `CODEX_TRIAL_HOME=<login directory> python3 -I t3_cache.py <empty directory> <mode>` with the mode one of
resume, effort, fork, fork_again, ping, gap, or with `--selfcheck`. It makes one call and waits for nothing: how long
it has been since the session's last model call is read from the session file and kept with the result.
"""

import json
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import common  # noqa: E402
import strict  # noqa: E402
import t8_real_round  # noqa: E402

GROUP = "t3"
MODES = ("resume", "effort", "fork", "fork_again", "fork_resume", "ping", "gap", "resume_bare", "gap_bare")
ASK = {
    "resume": "Reply with the single word OK.",
    "effort": "Reply with the single word OK.",
    "fork": "In one sentence, what was the task you were given?",
    "fork_again": "In one sentence, what was the task you were given?",
    "fork_resume": "Reply with the single word OK.",
    "ping": "Reply with the single word OK. Do not use any tool.",
    "resume_bare": "Reply with the single word OK.",
    "gap_bare": "Reply with the single word OK.",
    "gap": "Reply with the single word OK.",
}
STATE = Path(tempfile.gettempdir()) / "codex-trials-t8-state.json"


def judge(fact, record_verdict=True):
    say = common.Says(record_verdict)
    fraction = fact["fraction"]
    line = "the first model call read %s of the previous input of %s tokens (%s read, %s written); gap %s minutes" % (
        fraction, fact["previous"], fact["read"], fact["written"], fact["gap"])
    mode = fact["mode"]
    if mode == "fork_again":
        enough = fact["read"] is not None and fact["read"] >= 0.5 * fact["first_fork_input"]
        say(GROUP, "t3.fork_shares", "YES" if enough else "NO",
            "a second fork of the same parent read %s of its %s input tokens; the first fork's input was %s and the "
            "program reports %s tokens written to the cache" % (
                fact["read"], fact["input"], fact["first_fork_input"], fact["first_fork_written"]))
        return say.out
    if mode == "fork_resume":
        say(GROUP, "t3.fork_own_cache", "YES" if fraction is not None and fraction >= 0.5 else "NO",
            "a resume of the fork's own thread: " + line)
        return say.out
    if mode in ("gap", "gap_bare"):
        if fact["gap"] is None or fact["gap"] < 30:
            say(GROUP, "t3.gap_30", "UNKNOWN", "no gap of 30 minutes or more came by (this one: %s minutes)" % fact["gap"])
        else:
            say(GROUP, "t3.gap_30", "YES" if fraction is not None and fraction >= 0.5 else "NO", line)
    if mode == "resume_bare":
        say(GROUP, "t3.resume_without_system_prompt", "YES" if fraction is not None and fraction >= 0.5 else "NO",
            "a resume that does not give `developer_instructions` again: " + line + "; developer messages in the session "
            "file %s before, %s after" % (fact.get("developer_messages_before"), fact.get("developer_messages_after")))
        return say.out
    if mode == "ping":
        say(GROUP, "t3.ping_cost", "UNKNOWN", "a measurement, no verdict: %s tokens in, %s read, %s out, credits used so far %s" % (
            fact["input"], fact["read"], fact["output"], fact["credits"]))
    say(GROUP, "t3.reads_%s_%s" % (mode, fact["n"]), "YES" if fraction is not None and fraction >= 0.5 else "NO", line)
    return say.out


def main():
    if "--selfcheck" in sys.argv:
        base = {"n": 0, "fraction": 0.05, "previous": 100000, "read": 5000, "written": 95000, "gap": 40, "input": 100000,
                "output": 5, "credits": 0, "first_fork_input": 100000, "first_fork_written": 0}
        wrong = [dict(base, mode=m) for m in MODES]
        common.selfcheck("t3_cache", lambda f, record_verdict: judge(f, record_verdict), wrong, allow=("t3.ping_cost",))
        return
    if "--rejudge" in sys.argv:
        # the fact of a call already made, judged again after its criterion was corrected (see report.md)
        fact = json.loads((common.RESULTS / GROUP / "fact-fork_again-0.json").read_text())
        first = json.loads((common.RESULTS / GROUP / "fork-0.json").read_text())["session"]
        usage = (first["new_calls"] or first["calls"])[0]["usage"]
        fact["first_fork_written"], fact["first_fork_input"] = usage.get("cache_write_input_tokens"), usage.get("input_tokens")
        common.save(GROUP, "fact-fork_again-0", fact)
        judge(fact)
        return
    base = common.empty_dir(sys.argv[1])
    mode = sys.argv[2]
    home = common.home()
    state = json.loads(STATE.read_text())
    thread = state["thread_id"]
    clone = state["clone"]
    if mode == "fork_resume":
        thread = json.loads((common.RESULTS / GROUP / "fact-fork-0.json").read_text())["forked_thread"]
    before = common.session_facts(home, thread)
    previous = common.last_input({"session": before})
    gap = common.gap_minutes(home, thread)
    n = len(list((common.RESULTS / GROUP).glob(mode + "-*.json"))) if (common.RESULTS / GROUP).exists() else 0
    system, _, form = t8_real_round.parts()
    schema = base / "strict-form.json"
    schema.write_text(json.dumps(strict.to_strict(form)))
    # the same settings as the round of t8 made the session with, so that only what the trial changes differs
    args = ["exec", "fork" if mode in ("fork", "fork_again") else "resume", "--json", "--skip-git-repo-check",
            "-c", 'sandbox_mode="read-only"']
    if mode not in ("resume_bare", "gap_bare"):  # these do not give the system prompt again
        args += ["-c", "developer_instructions=" + json.dumps(system)]
    args += ["-c", "project_doc_max_bytes=0", "--output-schema", str(schema)]
    if mode == "effort":
        args += ["-c", 'model_reasoning_effort="low"']
    args += [thread, ASK[mode]]
    record = common.run(GROUP, "%s-%d" % (mode, n), args, home_dir=home, cwd=clone, timeout=300)
    call = common.first_new_call(record)
    fact = {"mode": mode, "n": n, "gap": gap, "previous": previous, "fraction": common.cached_fraction(record, previous),
            "read": call.get("cached_input_tokens"), "written": call.get("cache_write_input_tokens"),
            "input": call.get("input_tokens"), "output": call.get("output_tokens"),
            "credits": (record.get("session") or {}).get("credits_used_since_series_start"),
            "forked_thread": record["thread_id"], "exit": record["exit"],
            "developer_messages_before": (before or {}).get("developer_messages"),
            "developer_messages_after": (record.get("session") or {}).get("developer_messages")}
    if mode == "fork_again":
        first = json.loads(sorted((common.RESULTS / GROUP).glob("fork-*.json"))[0].read_text())["session"]
        usage = (first["new_calls"] or first["calls"])[0]["usage"]
        fact["first_fork_written"] = usage.get("cache_write_input_tokens")
        fact["first_fork_input"] = usage.get("input_tokens")
    common.save(GROUP, "fact-%s-%d" % (mode, n), fact)
    judge(fact)


if __name__ == "__main__":
    main()
