"""Prints, from results/ alone, the tables the report holds: the verdicts of each group, what each call took, the
subscription windows after each call in the order the calls were made, and the cache fractions of t3.

Whom it serves: the readers of report.md, which holds this output unchanged. It goes with the other scripts of this
directory. Run as `python3 -I summarize.py`.
"""

import glob
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
RESULTS = HERE / "results"
SKIP = ("verdicts", "facts", "summary", "hook-events")
# The standard tier of gpt-6.2-sol on the API pricing page (https://developers.openai.com/api/docs/pricing), read on
# 2026-11-29, in dollars for a million tokens: input, cached input, output; the long-context rates apply to a model call
# whose input is more than 272,000 tokens.
SHORT = (2.00, 0.10, 10.00)
LONG = (4.00, 0.20, 15.00)


def price(usages):
    total = 0.0
    for u in usages:
        rates = LONG if (u.get("input_tokens") or 0) > 272000 else SHORT
        cached = u.get("cached_input_tokens") or 0
        total += ((u.get("input_tokens") or 0) - cached) * rates[0] + cached * rates[1] + (u.get("output_tokens") or 0) * rates[2]
    return total / 1e6


def load(path):
    return json.loads(Path(path).read_text())


def calls_of(record):
    session = record.get("session") or {}
    return session["new_calls"] if "new_calls" in session else session.get("calls") or []


def records():
    out = []
    for path in sorted(glob.glob(str(RESULTS / "*" / "*.json"))):
        group, name = Path(path).parent.name, Path(path).stem
        if group in ("selfcheck", "inputs") or name in SKIP or name.startswith("fact-"):
            continue
        data = load(path)
        if "events" in data or "usage" in data:
            out.append((data.get("at", ""), group, name, data))
    return sorted(out, key=lambda r: (r[0], r[1], r[2]))


def main():
    print("## Verdicts\n")
    print("| group | name | verdict | evidence |\n|---|---|---|---|")
    for path in sorted(glob.glob(str(RESULTS / "*" / "verdicts.json"))):
        group = Path(path).parent.name
        for name, v in sorted(load(path).items()):
            print("| %s | %s | %s | %s |" % (group, name, v["verdict"], v["evidence"].replace("|", "/").replace("\n", " ")[:300]))
    print("\n## Calls, in the order they were made\n")
    print("| at (UTC) | call | seconds | exit | model calls | input | cached | output | windows after (5 h / weekly, percent) |")
    print("|---|---|---|---|---|---|---|---|---|")
    totals = {"input": 0, "cached": 0, "output": 0, "dollars": 0.0}
    per_group = {}
    for at, group, name, r in records():
        calls = calls_of(r)
        usage = [c["usage"] or {} for c in calls]
        i = sum(u.get("input_tokens", 0) for u in usage)
        c = sum(u.get("cached_input_tokens", 0) for u in usage)
        o = sum(u.get("output_tokens", 0) for u in usage)
        totals["dollars"] += price(usage)
        per_group.setdefault(group, [0, 0, 0, 0.0])
        for k, v in enumerate((i, c, o, price(usage))):
            per_group[group][k] += v
        totals["input"] += i
        totals["cached"] += c
        totals["output"] += o
        s = r.get("session") or {}
        windows = "%s / %s" % (s.get("primary_used_percent"), s.get("secondary_used_percent")) if s else "-"
        print("| %s | %s/%s | %s | %s | %d | %d | %d | %d | %s |" % (at, group, name, r.get("seconds"), r.get("exit"),
                                                                    len(calls), i, c, o, windows))
    print("\nTokens of the model calls the calls above made: input %d, cached %d, output %d; at the API prices of the day "
          "they would cost about $%.2f.\n" % (totals["input"], totals["cached"], totals["output"], totals["dollars"]))
    print("| group | input | cached | output | API price of the day ($) |\n|---|---|---|---|---|")
    for group, (i, c, o, d) in sorted(per_group.items()):
        print("| %s | %d | %d | %d | %.3f |" % (group, i, c, o, d))
    print()
    print("## t3 cache fractions (first model call of the call over the previous call's input of the session)\n")
    print("| call | gap since the session's last model call (minutes) | previous input | read | fraction |\n|---|---|---|---|---|")
    for path in sorted(glob.glob(str(RESULTS / "t3" / "fact-*.json"))):
        f = load(path)
        print("| %s %d | %s | %s | %s | %s |" % (f["mode"], f["n"], f["gap"], f["previous"], f["read"], f["fraction"]))
    summary = RESULTS / "t8" / "summary.json"
    if summary.exists():
        s = load(summary)
        print("\n## t8 the real-size round\n")
        for key in ("model", "effort", "turn_usage", "model_calls", "calls", "seconds", "system_prompt_chars",
                    "message_chars", "form_chars", "windows_before", "windows_after", "primary_points", "secondary_points",
                    "cap_exceeded"):
            print("- %s: %s" % (key, s.get(key)))


if __name__ == "__main__":
    sys.exit(main())
