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
    good, lengths = 0, []
    for r in runs:
        text = r.get("last_message")
        try:
            value = json.loads(text)
        except (TypeError, ValueError):
            continue
        back = strict.from_strict(value, form)
        lengths.append(len(text))
        if not strict.validate(back, form) and r["turn_completed"]:
            good += 1
    say(GROUP, "t2.whole", "YES" if runs and good == len(runs) else "NO",
               "whole and valid after the inverse: %d of %d; message lengths %s" % (good, len(runs), lengths))
    return say.out


def main():
    if "--selfcheck" in sys.argv:
        wrong = [{"error_messages": ["Invalid schema for response_format 'codex_output_schema'"], "usage": None,
                  "turn_completed": False, "last_message": '{"outcome": {"outputs": {"code": "x"}}}'}]
        common.selfcheck("t2_strict_form", lambda r, record_verdict: judge(r, record_verdict), [wrong])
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
