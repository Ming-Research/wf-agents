"""t8: one round of the size the engine sends, run through `codex exec` (criteria.md, t8). Its session is the one t3 and
t7 go on in.

Whom it serves: the owner and the engineers of the Codex items. It goes with the other scripts of this directory.
Run as `CODEX_TRIAL_HOME=<login directory> python3 -I t8_real_round.py <empty directory>`, or with `--selfcheck`.
The system prompt, the message and the form are in results/inputs/i1-situation.md (the output of `wf-agents flow
situations`); what the file leaves open as `{name}` is filled with the fixed texts of FILL.
"""

import glob
import json
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import common  # noqa: E402
import strict  # noqa: E402

GROUP = "t8"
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


def windows(home_dir):
    """The windows and the credits spent since the series began, from the newest session file's last token_count."""
    files = glob.glob(str(Path(home_dir) / "sessions" / "**" / "rollout-*.jsonl"), recursive=True)
    for path in sorted(files, key=os.path.getmtime, reverse=True):
        thread = re.search(r"-([0-9a-f-]{36})\.jsonl$", path).group(1)
        facts = common.session_facts(home_dir, thread) or {}
        if facts.get("primary_used_percent") is not None:
            return {k: facts.get(k) for k in ("primary_used_percent", "secondary_used_percent",
                                              "credits_used_since_series_start")}
    return None


def judge(facts, record_verdict=True):
    say = common.verdict if record_verdict else (lambda g, n, v, e: v)
    form = parts()[2] if "form" not in facts else facts["form"]
    ok = False
    try:
        value = json.loads(facts["message"])
        ok = not strict.validate(strict.from_strict(value, form), form)
    except (TypeError, ValueError):
        pass
    return say(GROUP, "t8.finished", "YES" if facts["turn_completed"] and ok else "NO",
               "turn.completed %s, exit %s, %s s, message parses against the form %s" % (
                   facts["turn_completed"], facts["exit"], facts["seconds"], ok))


def main():
    if "--selfcheck" in sys.argv:
        common.selfcheck("t8_real_round", lambda f, record_verdict: judge(f, record_verdict),
                         {"turn_completed": False, "exit": -9, "seconds": 480, "message": None,
                          "form": {"type": "object"}})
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
    before = windows(home)
    record = common.run(
        GROUP, "round",
        ["exec", "--json", "-s", "read-only", "--skip-git-repo-check", "-C", str(clone), "--output-schema", str(schema),
         "-c", "developer_instructions=" + json.dumps(system), "-c", "project_doc_max_bytes=0", "-"],
        stdin_text=message, home_dir=home, timeout=LIMIT_SECONDS)
    after = windows(home)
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
    points = None
    if before and after and before.get("secondary_used_percent") is not None and after.get("secondary_used_percent") is not None:
        points = round(after["secondary_used_percent"] - before["secondary_used_percent"], 2)
    summary["secondary_points"] = points
    summary["cap_exceeded"] = bool(record["timed_out"] or (points is not None and points > LIMIT_POINTS))
    common.save(GROUP, "summary", summary)
    (Path(tempfile.gettempdir()) / "codex-trials-t8-state.json").write_text(
        json.dumps({"thread_id": record["thread_id"], "clone": str(clone)}))
    judge(facts)
    print("t8.tokens", json.dumps(summary["turn_usage"]), "model calls", summary["model_calls"], "seconds", summary["seconds"])
    print("t8.quota windows", before, "->", after, "cap exceeded", summary["cap_exceeded"])


if __name__ == "__main__":
    main()
