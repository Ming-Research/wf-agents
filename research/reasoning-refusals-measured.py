"""Recount the figures of reasoning-refusals-measured.md from the engine's data directory.

Run: python3 -I research/reasoning-refusals-measured.py <data directory>

It reads `store.sqlite` read-only and the saved streams `rounds/<work>/<run>-<round>.stream.jsonl`, and prints the
figures of findings 1 to 6 under the same numbers, with the stopped messages that are a round's first turn and the
stopped messages of W1069 and W1229 listed one by one (turn, what it answers, session context, thinking tokens). The data directory grows, so figures counted later are larger; the
note's figures are those counted on 2026-12-15.
"""
import collections
import datetime
import json
import os
import re
import sqlite3
import subprocess
import sys

root = sys.argv[1]
db = sqlite3.connect(f"file:{root}/store.sqlite?mode=ro", uri=True)


def stream_time(path):
    return datetime.datetime.fromtimestamp(os.path.getmtime(path), datetime.timezone.utc)


# A stream line is one JSON value. A message of the model starts at a `message_start` event and ends at a
# `message_delta` event, whose `stop_reason` is `refusal` where the service stopped it. The thinking estimate of the
# message is the last `estimated_tokens` of a `thinking_tokens` line seen since the message began (it may come after
# the message's `message_delta`, so it is set on the latest message).
def read_stream(path):
    messages = []
    cur = None
    before = "first turn"  # what the model's next message answers
    for line in open(path):
        if '"type":"user"' in line and '"stream_event"' not in line:
            before = "tool result" if '"tool_result"' in line else ("the program's own sentence" if '"isSynthetic":true' in line else "text")
        if "estimated_tokens" in line:
            if cur is not None:
                try:
                    cur["think"] = json.loads(line)["estimated_tokens"]
                except ValueError:
                    pass
        elif '"message_start"' in line:
            cur = {"think": 0, "before": before, "refused": False, "blocks": collections.Counter(), "context": 0}
            try:
                u = json.loads(line)["event"]["message"]["usage"]
                cur["context"] = u.get("input_tokens", 0) + u.get("cache_read_input_tokens", 0) + u.get("cache_creation_input_tokens", 0)
            except (ValueError, KeyError):
                pass
            messages.append(cur)
        elif '"content_block_start"' in line and cur is not None:
            try:
                cur["blocks"][json.loads(line)["event"]["content_block"]["type"]] += 1
            except (ValueError, KeyError):
                pass
        elif '"message_delta"' in line and '"refusal"' in line and cur is not None:
            cur["refused"] = True
    return messages


streams = {}
for work in os.listdir(f"{root}/rounds"):
    if not work.isdigit():
        continue
    for name in os.listdir(f"{root}/rounds/{work}"):
        m = re.fullmatch(r"(\d+)-(\d+)\.stream\.jsonl", name)  # forks' files have another name and are left out
        if m:
            streams[(int(work), int(m.group(1)), int(m.group(2)))] = f"{root}/rounds/{work}/{name}"

refused_round = {}
listed = []  # the stopped messages told one by one
refusals = collections.Counter()  # shape of each stopped message
answers = collections.Counter()  # what each stopped message answers
# `rg` finds the streams that hold a refusal in seconds; reading all of them here takes minutes (13 GB on 2026-12-15).
found = subprocess.run(
    ["rg", "-l", "--glob", "*.stream.jsonl", r'"stop_reason":\s*"refusal"', f"{root}/rounds"],
    capture_output=True, text=True,
).stdout.split()
for path in found:
    m = re.fullmatch(r".*/rounds/(\d+)/(\d+)-(\d+)\.stream\.jsonl", path)
    if not m:
        continue  # a fork's stream
    key = tuple(map(int, m.groups()))
    for turn, m in enumerate(read_stream(path), 1):
        if m["refused"]:
            if m["before"] == "first turn" or key in ((1069, 8, 1), (1229, 12, 1)):
                listed.append((key, turn, m["before"], m["context"], m["think"]))
            refused_round[key] = refused_round.get(key, 0) + 1
            refusals[tuple(sorted(m["blocks"].items()))] += 1
            answers[m["before"]] += 1
print("1. stopped messages:", sum(refusals.values()), "in", len(refused_round), "rounds; shapes:", dict(refusals))

pauses = db.execute(
    "select work, at from pauses where pauser='Engine' and why like '%Details: `[reasoning_extraction]`%'"
).fetchall()
print("   what a stopped message answers:", dict(answers))
for key, turn, before, context, think in sorted(listed):
    print("     W%d run %d round %d: turn %d answers %s, session context %d, thinking tokens %d" % (*key, turn, before, context, think))
print("   pauses by this cause:", len(pauses), "over", len({w for w, _ in pauses}), "works")
for w, at in pauses:
    cell = db.execute("select cell from started where work=? and at<? order by at desc limit 1", (w, at)).fetchone()
    print("     W%d at %d: %s" % (w, at, cell[0] if cell else None))

print("2. sessions of the two works of 12-15 (the same id as the earlier runs, no row in `sessions`):")
for w in (1069, 1229):
    ids = [r[0] for r in db.execute("select distinct id from said_sessions where work=? order by run", (w,))]
    n = db.execute("select count(*) from sessions where work=?", (w,)).fetchone()[0]
    print("     W%d: session ids %s, rows in sessions %d" % (w, ids, n))

TRIES = """select r.work, r.run, r.round, s.cell, r.effort, r.model, i.project
           from ran r join started s on s.work=r.work and s.run=r.run
           join works w on w.number=r.work join items i on i.number=w.item"""

print("3. Whitefoot, I1, claude-opus-5-5, xhigh, messages of 12-08, 12-10 and 12-15 by thinking tokens:")
buckets = [0, 1, 1000, 3000, 6000, 10000, 20000, 40000, 10**12]
count = collections.Counter()
stopped = collections.Counter()
high_count = collections.Counter()
high_stopped = collections.Counter()
for w, run, rd, cell, effort, model, project in db.execute(TRIES):
    path = streams.get((w, run, rd))
    if not path or project != "Whitefoot" or model != "claude-opus-5-5":
        continue
    if stream_time(path).strftime("%m-%d") not in ("12-08", "12-10", "12-15"):
        continue
    if cell == "I1" and effort == "xhigh":
        target = (count, stopped)
    elif effort == "high":
        target = (high_count, high_stopped)
    else:
        continue
    for m in read_stream(path):
        b = max(i for i, lo in enumerate(buckets) if m["think"] >= lo)
        target[0][b] += 1
        if target[1] is not None and m["refused"]:
            target[1][b] += 1
for b in range(len(buckets) - 1):
    print("     %d to %d: %d messages, %d stopped" % (buckets[b], buckets[b + 1] - 1, count[b], stopped[b]))
print("   effort high, same project, model and days: messages over 5999 thinking tokens, and stopped among them:",
      sum(v for b, v in high_count.items() if buckets[b] >= 6000),
      sum(v for b, v in high_stopped.items() if buckets[b] >= 6000))
print("   effort high, same days: messages under 6000 thinking tokens, and stopped among them:",
      sum(v for b, v in high_count.items() if buckets[b] < 6000),
      sum(v for b, v in high_stopped.items() if buckets[b] < 6000))

print("4. tries and tries stopped at least once, by project, cell, effort and model:")
tot = collections.Counter()
bad = collections.Counter()
for w, run, rd, cell, effort, model, project in db.execute(TRIES):
    key = (project, cell if cell in ("I1", "R1", "R2", "D1") else "other cells", effort, model)
    tot[key] += 1
    if (w, run, rd) in refused_round:
        bad[key] += 1
for key in sorted(tot, key=lambda k: (-bad[k], -tot[k])):
    if bad[key] or tot[key] > 500:
        print("    ", key, tot[key], bad[key])

print("5. Whitefoot, I1, claude-opus-5-5, xhigh: tries and tries stopped by day of the stream file (UTC):")
by_day = collections.Counter()
by_day_bad = collections.Counter()
for w, run, rd, cell, effort, model, project in db.execute(TRIES):
    path = streams.get((w, run, rd))
    if not path or (project, cell, effort, model) != ("Whitefoot", "I1", "xhigh", "claude-opus-5-5"):
        continue
    t = stream_time(path)
    d = t.strftime("%m-%d")
    if d == "12-15":
        d += " from 18:01" if (t.hour, t.minute) >= (18, 1) else " before 18:01"
    by_day[d] += 1
    if (w, run, rd) in refused_round:
        by_day_bad[d] += 1
for d in sorted(by_day):
    print("     %s: %d tries, %d stopped" % (d, by_day[d], by_day_bad[d]))

print("6. stopped rounds:", len(refused_round), "; pauses by this cause:", len(pauses))
