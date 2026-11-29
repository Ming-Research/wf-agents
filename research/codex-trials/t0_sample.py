"""t0: the cost of a minimal call, and how finely the quota is reported (criteria.md, t0).

Whom it serves: the owner and the engineers of the Codex items. It goes with the other scripts of this directory.
Run as `CODEX_TRIAL_HOME=<login directory> python3 -I t0_sample.py <empty directory>`, or with `--selfcheck`.
"""

import statistics
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import common  # noqa: E402

GROUP = "t0"


def judge(records, record_verdict=True):
    say = common.verdict if record_verdict else (lambda g, n, v, e: v)
    inputs = [r["usage"]["input_tokens"] for r in records if r.get("usage")]
    median = statistics.median(inputs) if inputs else 0
    spread = (max(inputs) - min(inputs)) / median if median else None
    say(GROUP, "t0.stable", "YES" if spread is not None and spread <= 0.10 else "NO",
        "input_tokens %s, spread %s of the median" % (inputs, None if spread is None else round(spread, 3)))
    moves = []
    for r in records:
        s = r.get("session") or {}
        moves.append((s.get("primary_used_percent"), s.get("secondary_used_percent"),
                      s.get("credits_used_since_series_start")))
    changed = len(set(moves)) > 1
    resolution = say(GROUP, "t0.window_resolution", "YES" if changed else "NO",
                     "(primary percent, secondary percent, credits used since the series began) after each call: %s" % moves)
    sums_ok = True
    for r in records:
        s = r.get("session") or {}
        calls = s.get("calls") or []
        total = s.get("total") or {}
        if not calls or sum((c["usage"] or {}).get("input_tokens", 0) for c in calls) != total.get("input_tokens"):
            sums_ok = False
    say(GROUP, "t0.usage_per_call", "YES" if sums_ok else "NO",
        "calls per session %s" % [len((r.get("session") or {}).get("calls") or []) for r in records])
    return resolution


def main():
    if "--selfcheck" in sys.argv:
        wrong = [{"usage": {"input_tokens": 100}, "session": {"calls": [], "total": {"input_tokens": 100}}},
                 {"usage": {"input_tokens": 900}, "session": {"calls": [], "total": {"input_tokens": 900}}}]
        common.selfcheck("t0_sample", lambda recs, record_verdict: judge(recs, record_verdict), wrong)
        return
    base = common.empty_dir(sys.argv[1])
    home = common.home()
    records = []
    for i in range(3):
        work = base / ("call%d" % i)
        work.mkdir()
        records.append(common.run(
            GROUP, "call%d" % i,
            ["exec", "--json", "-s", "read-only", "--skip-git-repo-check", "-C", str(work), common.one_word_prompt()],
            home_dir=home, timeout=180))
    judge(records)


if __name__ == "__main__":
    main()
