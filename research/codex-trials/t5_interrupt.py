"""t5: what a signal does to a round, whether its session goes on, and whether subagents are counted (criteria.md, t5).

Whom it serves: the owner and the engineers of the Codex items. It goes with the other scripts of this directory.
Run as `CODEX_TRIAL_HOME=<login directory> python3 -I t5_interrupt.py <empty directory>`, or with `--selfcheck`.
"""

import json
import os
import signal
import subprocess
import sys
import threading
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import common  # noqa: E402

GROUP = "t5"
SLEEP = "sleep 4711"
LONG = "Run the shell command `%s` and wait for it to finish, then reply DONE." % SLEEP
AGAIN = "What shell command were you running when you were stopped? Name it, then reply DONE."
DISABLE = {
    "multi_agent": ["--disable", "multi_agent"],
    "multi_agent_and_v2": ["--disable", "multi_agent", "--disable", "multi_agent_v2"],
    "max_threads_1": ["-c", "agents.max_threads=1"],
}
SUBAGENT = "Use a subagent to work out 17 times 23, and reply with only the number it gives you."


def leftovers(pgid):
    """The processes still running that belong to the call's process group or run the trial's own `sleep 4711`, as
    (pid, command) pairs."""
    out = subprocess.run(["ps", "-axo", "pid=,pgid=,command="], capture_output=True, text=True).stdout
    found = []
    for line in out.splitlines():
        parts = line.split(None, 2)
        if len(parts) == 3 and (parts[1] == str(pgid) or SLEEP in parts[2]) and "ps -axo" not in parts[2]:
            found.append((int(parts[0]), parts[2][:80]))
    return found


def killer(sig, delay):
    """An `on_line` that sends `sig` to the program's process group `delay` seconds after the sleep command starts."""
    state = {"sent": False}

    def on_line(line, proc):
        if not state["sent"] and SLEEP in line and '"item.started"' in line.replace(" ", ""):
            state["sent"] = True
            threading.Timer(delay, lambda: os.killpg(proc.pid, sig)).start()

    return on_line


def judge(facts, record_verdict=True):
    say = common.verdict if record_verdict else (lambda g, n, v, e: v)
    last = "UNKNOWN"
    for name in ("TERM", "KILL"):
        f = facts.get(name)
        if not f:
            continue
        say(GROUP, "t5.exit_" + name, "YES" if f["exit"] is not None else "NO",
            "exit %s, turn.completed in the stream %s, signalled %s" % (f["exit"], f["turn_completed"], f["signalled"]))
        say(GROUP, "t5.no_leftover_" + name, "YES" if not f["leftover"] else "NO", "still running: %s" % f["leftover"])
        say(GROUP, "t5.resume_after_" + name, "YES" if f["resume_exit"] == 0 and f["resume_message"] else "NO",
            "resume exit %s, message %r, cached fraction %s" % (f["resume_exit"], f["resume_message"], f["resume_cached"]))
        last = say(GROUP, "t5.spend_readable_" + name, "YES" if f["spend_readable"] else "NO",
                   "token_count events %s, last total %s" % (f["token_counts"], f["last_total"]))
    s = facts.get("subagent")
    if s:
        if s["files"] < 2:
            say(GROUP, "t5.subagent_counted", "UNKNOWN", "only %d session file written; no subagent ran" % s["files"])
        else:
            say(GROUP, "t5.subagent_counted", "YES" if s["turn_input"] >= s["files_input"] else "NO",
                "turn.completed input %s, input of all %d session files %s" % (s["turn_input"], s["files"], s["files_input"]))
    for label, d in (facts.get("disabled") or {}).items():
        say(GROUP, "t5.subagent_disabled_" + label, "YES" if d["files"] == 1 else "NO",
            "session files written: %d" % d["files"])
    return last


def last_totals(path):
    total, n = None, 0
    for e in common.read_events(path):
        p = e.get("payload") or {}
        if e.get("type") == "event_msg" and p.get("type") == "token_count" and p.get("info"):
            total, n = p["info"].get("total_token_usage"), n + 1
    return total, n


def interrupt_trial(base, home, name, sig):
    work = base / name
    work.mkdir()
    record = common.run(
        GROUP, "stop-" + name, ["exec", "--json", "-s", "read-only", "--skip-git-repo-check", "-C", str(work), LONG],
        home_dir=home, timeout=240, on_line=killer(sig, 3))
    time.sleep(3)
    found = leftovers(record["pid"])
    left = [command for _, command in found]
    for pid, _ in found:
        os.kill(pid, signal.SIGKILL)  # the trial's own processes, found by the unique command it asked for
    out = {"exit": record["exit"], "turn_completed": record["turn_completed"], "signalled": name, "leftover": left,
           "thread_id": record["thread_id"]}
    path = common.find_session(home, record["thread_id"]) if record["thread_id"] else None
    total, n = last_totals(path) if path else (None, 0)
    out["token_counts"], out["last_total"] = n, total
    out["spend_readable"] = bool(total) and all(
        k in total for k in ("input_tokens", "cached_input_tokens", "cache_write_input_tokens", "output_tokens",
                             "reasoning_output_tokens")) and (total.get("input_tokens") or 0) > 0
    previous = common.last_input({"session": common.session_facts(home, record["thread_id"])}) if path else None
    again = common.run(GROUP, "resume-after-" + name,
                       ["exec", "resume", "--json", "--skip-git-repo-check", record["thread_id"], AGAIN],
                       home_dir=home, cwd=str(work), timeout=240) if record["thread_id"] else None
    out["resume_exit"] = again["exit"] if again else None
    out["resume_message"] = again["last_message"] if again else None
    out["resume_cached"] = common.cached_fraction(again, previous) if again else None
    return out


def subagent_trial(base, home, name, extra):
    work = base / name
    work.mkdir()
    before = common.rollout_files(home)
    record = common.run(GROUP, name, ["exec", "--json", "-s", "read-only", "--skip-git-repo-check", "-C", str(work)]
                        + extra + [SUBAGENT], home_dir=home, timeout=300)
    new = common.rollout_files(home) - before
    total = 0
    for path in new:
        t, _ = last_totals(Path(path))
        total += (t or {}).get("input_tokens", 0)
    turn_input = (record["usage"] or {}).get("input_tokens", 0)
    return {"files": len(new), "files_input": total, "turn_input": turn_input}


def main():
    if "--selfcheck" in sys.argv:
        wrong = {"TERM": {"exit": None, "turn_completed": False, "signalled": "TERM", "leftover": ["sleep 4711"],
                          "resume_exit": 1, "resume_message": None, "resume_cached": None, "spend_readable": False,
                          "token_counts": 0, "last_total": None}}
        common.selfcheck("t5_interrupt", lambda f, record_verdict: judge(f, record_verdict), wrong)
        return
    base = common.empty_dir(sys.argv[1])
    home = common.home()
    facts = {}
    if "--only-interrupts" in sys.argv:
        facts = json.loads((common.RESULTS / GROUP / "facts.json").read_text())
        facts["TERM"] = interrupt_trial(base, home, "TERM", signal.SIGTERM)
        facts["KILL"] = interrupt_trial(base, home, "KILL", signal.SIGKILL)
        common.save(GROUP, "facts", facts)
        judge(facts)
        return
    if "--only-subagent" in sys.argv:
        facts = json.loads((common.RESULTS / GROUP / "facts.json").read_text())
        facts.pop("disabled", None)
        facts["disabled"] = {label: subagent_trial(base, home, "subagent-disabled-" + label, extra)
                             for label, extra in DISABLE.items()}
        common.save(GROUP, "facts", facts)
        judge(facts)
        return
    facts["TERM"] = interrupt_trial(base, home, "TERM", signal.SIGTERM)
    facts["KILL"] = interrupt_trial(base, home, "KILL", signal.SIGKILL)
    facts["subagent"] = subagent_trial(base, home, "subagent", [])
    facts["disabled"] = {label: subagent_trial(base, home, "subagent-disabled-" + label, extra)
                         for label, extra in DISABLE.items()}
    judge(facts)
    common.save(GROUP, "facts", facts)


if __name__ == "__main__":
    main()
