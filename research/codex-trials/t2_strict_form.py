"""t2: is the engine's form of return, made strict, handed back whole (criteria.md, t2).

Whom it serves: the owner and the engineers of the Codex items. It goes with the other scripts of this directory.
Run as `CODEX_TRIAL_HOME=<login directory> python3 -I t2_strict_form.py <empty directory>`, or with `--selfcheck`.
The form is the one in results/inputs/i1-situation.md, the output of `wf-agents flow situations` for one cell.
"""

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import common  # noqa: E402
import strict  # noqa: E402

GROUP = "t2"
MODEL_ARGS = ["-m", "gpt-6.2-astra", "-c", 'model_reasoning_effort="high"']
RUNS = 5
SITUATION = Path(__file__).resolve().parent / "results" / "inputs" / "i1-situation.md"
PROMPT = (
    "Hand back one JSON object that fills the form. Set `tools` to null. In `outcome` set `dealt_with` to "
    "[\"background\"], `protected_changes` to two entries (a file path and a reason of one sentence each), and in "
    "`outputs` write, for each of `code`, `decisions`, `evidence`, `review`, `test_review`, `design_review`, `testing` "
    "and `plan_doubts`, a text of at least 900 characters of plausible engineering prose about adding a retry with "
    "backoff to a job queue; write `title` as one line, `i1_questions` as an empty list, every other field null. "
    "Do not use any tool; write only the JSON."
)


def load_form():
    return json.loads(SITUATION.read_text().split("===== return form =====")[1])


def judge(runs, record_verdict=True):
    say = common.Says(record_verdict)
    form = load_form()
    accepted = [r for r in runs if not any("invalid_json_schema" in (m or "") or "Invalid schema" in (m or "")
                                          for m in r["error_messages"])]
    say(GROUP, "t2.strict_accepted", "YES" if len(accepted) == len(runs) and all(r["usage"] for r in runs) else "NO",
        "accepted %d of %d; object nesting of the strict schema %d (limit 10); errors %s" % (
            len(accepted), len(runs), strict.depth(strict.to_strict(form)),
            [m for r in runs for m in r["error_messages"]][:3]))
    good, lengths, problems = 0, [], []
    for i, r in enumerate(runs):
        text = r.get("last_message")
        try:
            value = json.loads(text)
        except (TypeError, ValueError):
            problems.append("run %d: message is not JSON" % i)
            continue
        lengths.append(len(text))
        errors = strict.validate(strict.from_strict(value, form), form)
        if errors:
            problems.append("run %d: %s" % (i, "; ".join(errors[:2])))
        elif not r["turn_completed"]:
            problems.append("run %d: the turn did not complete" % i)
        else:
            good += 1
    say(GROUP, "t2.whole", "YES" if runs and good == len(runs) else "NO",
        "whole and valid after the inverse: %d of %d; message lengths %s%s" % (
            good, len(runs), lengths, "; problems: " + " | ".join(problems) if problems else ""))
    return say.out


def run_of(text, completed=True):
    """The record of a call that was accepted and gave `text`, as far as the judging reads it."""
    return {"error_messages": [], "usage": {"input_tokens": 1, "output_tokens": 1}, "turn_completed": completed,
            "last_message": text}


def main():
    if "--selfcheck" in sys.argv:
        # Each wrong input is one accepted call whose message is broken in one way, so that NO can only come from the
        # validator; the right input is a message that fits, so that a judging that says NO to everything fails.
        legal, broken = strict.legal_and_broken(load_form())
        wrong = [common.Wrong([{"error_messages": ["Invalid schema for response_format 'codex_output_schema'"],
                                "usage": None, "turn_completed": False, "last_message": legal}],
                              name="schema_refused", expect={"t2.strict_accepted": "NO"}, because="the turn did not complete")]
        wrong += [common.Wrong([run_of(text)], name=name, because=because, expect={"t2.strict_accepted": "YES"})
                  for name, text, because in broken]
        wrong.append(common.Wrong([run_of(legal, completed=False)], name="turn_not_completed",
                                  expect={"t2.strict_accepted": "YES"}, because="the turn did not complete"))
        wrong.append(common.Wrong([run_of(legal), run_of(broken[0][1])],
                                  name="one_run_in_two_broken", expect={"t2.strict_accepted": "YES"},
                                  because="run 1: $.outcome lacks dealt_with"))
        common.selfcheck("t2_strict_form", lambda r, record_verdict: judge(r, record_verdict), wrong,
                         rights=[common.Right([run_of(legal), run_of(legal)], name="two_legal_runs")])
        return
    if "--rejudge" in sys.argv:
        # the calls already made, judged again by the judging as it is now
        judge([json.loads((common.RESULTS / GROUP / ("run%d.json" % i)).read_text()) for i in range(RUNS)])
        return
    base = common.empty_dir(sys.argv[1])
    home = common.home()
    schema_file = base / "strict-form.json"
    schema_file.write_text(json.dumps(strict.to_strict(load_form())))
    work = base / "work"
    work.mkdir()
    runs = []
    for i in range(RUNS):
        runs.append(common.run(
            GROUP, "run%d" % i,
            ["exec", "--json", "-s", "read-only", "--skip-git-repo-check", "-C", str(work)] + MODEL_ARGS
            + ["--output-schema", str(schema_file), PROMPT], home_dir=home, timeout=600))
    judge(runs)


if __name__ == "__main__":
    main()
