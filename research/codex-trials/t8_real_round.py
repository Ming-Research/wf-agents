"""t8: one round of the size the engine sends, run through `codex exec` (criteria.md, t8). Its session is the one t3 and
t7 go on in.

Whom it serves: the owner and the engineers of the Codex items. It goes with the other scripts of this directory.
Run as `CODEX_TRIAL_HOME=<login directory> python3 -I t8_real_round.py <empty directory>`, or with `--selfcheck`.
The system prompt, the message and the form are in results/inputs/i1-situation.md (the output of `wf-agents flow
situations`); what the file leaves open as `{name}` is filled with the fixed texts of FILL.
"""

import json
import re
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import common  # noqa: E402
import strict  # noqa: E402

GROUP = "t8"
MODEL_ARGS = ["-m", "gpt-6.2-astra", "-c", 'model_reasoning_effort="high"']
SITUATION = Path(__file__).resolve().parent / "results" / "inputs" / "i1-situation.md"
SAMPLE = ("The change adds a retry with backoff to the job queue's worker. The worker now waits twice as long after each "
          "failed attempt, up to a bound, and gives the job back to the queue after the last one. The plan asks for a test "
          "that fails before the change and passes after it, and for the measurement of the queue's throughput. ") * 4
FILL = {"content": SAMPLE, "by": ", written on the line `engineer`", "number": "2", "first_number": "1",
        "each_version": "(the versions are as given above)", "name": "plan_agent", "your_line": "engineer",
        "work": "W530", "item": "#530", "item_title": "Run Codex for real", "versions": "1, 2",
        "store": "the store", "named_checks": "lint", "measure": "none", "main": "main", "changes": "none"}
LIMIT_POINTS = 5.0
LIMIT_SECONDS = 480


def parts():
    text = SITUATION.read_text()
    system = text.split("===== system prompt =====")[1].split("===== message =====")[0].strip()
    message = text.split("===== message =====")[1].split("===== return form =====")[0].strip()
    form = json.loads(text.split("===== return form =====")[1])

    def fill(s):
        return re.sub(r"(?<!\{)\{([a-z_]+)\}(?!\})", lambda m: FILL.get(m.group(1), "sample"), s)

    return fill(system), fill(message), form


def judge(facts, record_verdict=True):
    say = common.Says(record_verdict)
    form = parts()[2] if "form" not in facts else facts["form"]
    problem = None
    try:
        value = json.loads(facts["message"])
        errors = strict.validate(strict.from_strict(value, form), form)
        problem = "; ".join(errors[:2]) if errors else None
    except (TypeError, ValueError):
        problem = "the message is not JSON"
    if problem is None and not facts["turn_completed"]:
        problem = "the turn did not complete"
    say(GROUP, "t8.finished", "YES" if problem is None else "NO",
        "turn.completed %s, exit %s, %s s, message fits the form: %s" % (
            facts["turn_completed"], facts["exit"], facts["seconds"], "yes" if problem is None else "no, " + problem))
    return say.out


def facts_of(text, completed=True):
    """The facts of a round that ended with `text` as its message."""
    return {"turn_completed": completed, "exit": 0, "seconds": 20, "message": text}


def main():
    if "--selfcheck" in sys.argv:
        # Each wrong input is a round that ended well but for a message broken in one way, so that NO can only come from
        # the validator; the right input is a message that fits, so that a judging that says NO to everything fails.
        legal, broken = strict.legal_and_broken(parts()[2])
        wrong = [common.Wrong({"turn_completed": False, "exit": -9, "seconds": 480, "message": None},
                              name="cut_off_by_the_limit", because="the message is not JSON")]
        wrong += [common.Wrong(facts_of(text), name=name, because=because) for name, text, because in broken]
        wrong.append(common.Wrong(facts_of(legal, completed=False), name="turn_not_completed",
                                  because="the turn did not complete"))
        common.selfcheck("t8_real_round", lambda f, record_verdict: judge(f, record_verdict), wrong,
                         rights=[common.Right(facts_of(legal), name="a_message_that_fits")])
        return
    if "--rejudge" in sys.argv:
        # the round already made, judged again by the judging as it is now
        record = json.loads((common.RESULTS / GROUP / "round.json").read_text())
        judge({"turn_completed": record["turn_completed"], "exit": record["exit"], "seconds": record["seconds"],
               "message": record["last_message"] if not record["timed_out"] else None})
        return
    base = common.empty_dir(sys.argv[1])
    home = common.home()
    system, message, form = parts()
    (common.RESULTS / "inputs").mkdir(parents=True, exist_ok=True)
    (common.RESULTS / "inputs" / "fill.json").write_text(json.dumps(FILL, indent=1, sort_keys=True) + "\n")
    schema = base / "strict-form.json"
    schema.write_text(json.dumps(strict.to_strict(form)))
    clone = base / "clone"
    clone.mkdir()
    top = common.HERE.parents[1]
    archive = subprocess.run(["git", "-C", str(top), "archive", "HEAD"], capture_output=True, check=True).stdout
    subprocess.run(["tar", "-x", "-C", str(clone)], input=archive, check=True)
    subprocess.run(["git", "init", "-q", "-b", "main", str(clone)], check=True)
    common.git(clone, "add", "-A")
    common.git(clone, "-c", "user.name=trial", "-c", "user.email=trial@example.invalid", "commit", "-q", "-m", "one-off")
    # The windows read in a call's session file may not yet hold that call's own use, so the round's share is the
    # difference between two minimal calls, one just before the round and one just after it.
    probe = base / "probe"
    probe.mkdir()

    def reading(label):
        call = common.run(GROUP, label, ["exec", "--json", "-s", "read-only", "--skip-git-repo-check", "-C", str(probe),
                                         common.one_word_prompt()], home_dir=home, timeout=180)
        s = call.get("session") or {}
        return {k: s.get(k) for k in ("primary_used_percent", "secondary_used_percent", "credits_used_since_series_start")}

    before = reading("probe-before")
    record = common.run(
        GROUP, "round",
        ["exec", "--json", "-s", "read-only", "--skip-git-repo-check", "-C", str(clone)] + MODEL_ARGS
        + ["--output-schema", str(schema), "-c", "developer_instructions=" + json.dumps(system),
           "-c", "project_doc_max_bytes=0", "-"],
        stdin_text=message, home_dir=home, timeout=LIMIT_SECONDS)
    after = reading("probe-after")
    facts = {"turn_completed": record["turn_completed"], "exit": record["exit"], "seconds": record["seconds"],
             "message": record["last_message"] if not record["timed_out"] else None, "form": form}
    session = record.get("session") or {}
    summary = {
        "thread_id": record["thread_id"], "model": session.get("model"), "effort": session.get("effort"),
        "turn_usage": record["usage"], "model_calls": len(session.get("calls") or []),
        "calls": [c["usage"] for c in session.get("calls") or []], "seconds": record["seconds"],
        "windows_before": before, "windows_after": after,
        "system_prompt_chars": len(system), "message_chars": len(message), "form_chars": len(json.dumps(form)),
        "timed_out": record["timed_out"],
    }
    def points(key):
        if before.get(key) is None or after.get(key) is None:
            return None
        return round(after[key] - before[key], 2)

    summary["primary_points"], summary["secondary_points"] = points("primary_used_percent"), points("secondary_used_percent")
    # None when the windows could not be read before or after: the cap was then not checked
    summary["cap_exceeded"] = True if record["timed_out"] else (
        None if summary["secondary_points"] is None else summary["secondary_points"] > LIMIT_POINTS)
    common.save(GROUP, "summary", summary)
    (Path(tempfile.gettempdir()) / "codex-trials-t8-state.json").write_text(
        json.dumps({"thread_id": record["thread_id"], "clone": str(clone)}))
    judge(facts)
    print("t8.tokens", json.dumps(summary["turn_usage"]), "model calls", summary["model_calls"], "seconds", summary["seconds"])
    print("t8.quota windows", before, "->", after, "points", summary["primary_points"], summary["secondary_points"],
          "cap exceeded", summary["cap_exceeded"])


if __name__ == "__main__":
    main()
