"""Does a fork's first prompt tell whether it began as its round ended, where its cache share does not? Run as

    python3 -I fork-first-prompt.py <the engine's rounds directory>

It reads every fork's stream kept beside the rounds (`<work>/<run>-<round>.fork.<n>.stream.jsonl`) and the round's own
streams, and prints, for each fork, the whole prompt and the cache read of its first call against the whole prompt of
the round's last call, then how they spread (see fork-before-compaction.md, section 6).

Whom it serves: whoever sets or checks the bound by which a fork is said not to have begun as its round ended. It is
kept with its report.
"""

import glob
import json
import os
import re
import sys

ROOT = sys.argv[1]


def calls(path):
    """The agent's own calls of a stream, once each: the whole prompt and what it read from the cache."""
    out = []
    for line in open(path, errors="replace"):
        try:
            value = json.loads(line)
        except ValueError:
            continue
        if value.get("type") != "assistant" or value.get("parent_tool_use_id") is not None:
            continue
        message = value.get("message") or {}
        usage = message.get("usage") or {}
        whole = sum(usage.get(k, 0) for k in ("input_tokens", "cache_read_input_tokens", "cache_creation_input_tokens"))
        if out and out[-1][0] == message.get("id"):
            continue
        out.append((message.get("id"), whole, usage.get("cache_read_input_tokens", 0)))
    return out


rows = []
for path in sorted(glob.glob(os.path.join(ROOT, "*", "*.fork.*.stream.jsonl"))):
    named = re.match(r"(\d+)-(\d+)\.fork\.(\d+)\.stream\.jsonl$", os.path.basename(path))
    if not named:
        continue
    work = os.path.basename(os.path.dirname(path))
    run, number, n = named.groups()
    first = calls(path)
    held = None
    for tried in sorted(glob.glob(os.path.join(ROOT, work, f"{run}-{number}.stream*.jsonl"))):
        own = calls(tried)
        if own:
            held = own[-1][1]
    whole, read = (first[0][1], first[0][2]) if first else (0, 0)
    compacted = any('"subtype":"compact_boundary"' in line for line in open(path, errors="replace"))
    rows.append((work, run, number, n, held, whole, read, compacted))
    print(f"W{work} {run}-{number} fork {n}: round's last prompt {held}, fork's first prompt {whole}, read {read}"
          f"{', the fork compacted' if compacted else ''}")

both = [r for r in rows if r[4] and r[5]]
ratios = sorted((r[5] / r[4], r) for r in both)
print(f"{len(rows)} forks; {len(both)} with both numbers; first prompt over the round's last, lowest "
      f"{ratios[0][0]:.2f} ({ratios[0][1][:4]}), next {ratios[1][0]:.2f}, highest {ratios[-1][0]:.2f}")
print("without both numbers:", [r[:6] for r in rows if not (r[4] and r[5])])
low_read = [r for r in both if r[6] * 2 < r[4]]
print(f"first call read under half of the round's last prompt from the cache: {len(low_read)}; of them with a first "
      f"prompt under half of it: {sum(1 for r in low_read if r[5] * 2 < r[4])}")
