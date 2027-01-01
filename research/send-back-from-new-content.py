# Replays the recorded works of the engineer flow under two counts of the send-backs that stop a work for the owner, to
# answer the question in `send-back-from-new-content.md`.
#
#   python3 -I research/send-back-from-new-content.py STORE
#
# STORE is the engine's database, opened read-only. A send is a finished run that wrote a version, mattering and not
# empty, of a block that runs the receiver; a run that dealt with nothing, or that waits for an answer and sent nothing,
# is passed over; any other run of the sender is a pass and ends its row. Under both counts a row also ends where the
# owner let the receiver go on and where a run of the receiver started with a reason from before it. The new count ends
# it as well where a run of the receiver wrote a version of `head`. Each send at which a row is at least 3 is a stop.
import collections, json, sqlite3, sys

LIMIT, DAY = 3, 86_400_000
POINTS = {"review", "test_review", "design_review", "testing", "check", "mergeable_found", "reach_failed"}
PLAN = {"plan_review", "tree_review", "better_found", "plan_doubts"}
RECEIVERS = {"I1": POINTS | {"plan_doubts"}, "R1": PLAN, "D1": PLAN}
BEFORE = {"I1": {"R1", "D1", "P1", "P2", "Q1", "Q2", "R2", "D2"}, "R1": {"D1"}, "D1": {"R1"}}

db = sqlite3.connect(f"file:{sys.argv[1]}?mode=ro", uri=True)
engineer = {n for (n,) in db.execute("select number from works where flow = 'engineer'")}
runs = {}
for work, run, cell, at, because in db.execute("select work, run, cell, at, because from started"):
    if work in engineer:
        causes = json.loads(because)
        forward = any(
            c == "NoRecord" or isinstance(c, dict) and "Changed" in c and not c["Changed"].get("behind") for c in causes
        )
        runs[work, run] = dict(cell=cell, start=at, forward=forward, writes=set())
for work, run, at, dealt, waits in db.execute("select work, run, at, dealt_with, waits_for_questions from finished"):
    if (work, run) in runs:
        runs[work, run].update(end=at, idle=dealt == "[]", waits=bool(waits and waits != "[]"))
for work, run, block in db.execute("select work, run, block from writes where matters and not empty"):
    if (work, run) in runs:
        runs[work, run]["writes"].add(block)
let_go = collections.defaultdict(list)
for work, at, cell in db.execute("select work, at, cell from let_go"):
    let_go[work].append((at, cell))
now = db.execute("select max(time) from moments").fetchone()[0]


def when(work, at):
    q = "select time from moments where work = ? and place <= ? order by place desc limit 1"
    return (db.execute(q, (work, at)).fetchone() or [0])[0]


works = collections.defaultdict(list)
for (work, _), r in runs.items():
    if "end" in r:
        works[work].append(r)
stops, longest, alone = [], collections.Counter(), collections.Counter()
for work, rs in works.items():
    rs.sort(key=lambda r: r["end"])
    for receiver, blocks in RECEIVERS.items():
        for i, r in enumerate(rs):
            if r["cell"] == receiver or r["cell"] in BEFORE[receiver] or r["idle"] or not blocks & r["writes"]:
                continue
            mine = [x for x in rs[:i] if x["cell"] == receiver]
            cut = max([x["start"] for x in mine if x["forward"]] + [0]
                      + [a for a, cell in let_go[work] if cell == receiver and a < r["end"]])
            content = max([x["end"] for x in mine if "head" in x["writes"]] + [0])

            def row(since):
                n = 0
                for x in reversed(rs[: i + 1]):
                    if x["end"] <= since:
                        break
                    if x["cell"] != r["cell"] or x["idle"] or x["waits"] and not blocks & x["writes"]:
                        continue
                    if not blocks & x["writes"]:
                        break
                    n += 1
                return n

            old, new = row(cut), row(max(cut, content))
            whole = row(max([x["start"] for x in mine if x["forward"]] + [0]))
            alone[work, receiver, r["cell"]] = max(alone[work, receiver, r["cell"]], whole)
            if old >= LIMIT:
                after = [a for a, cell in let_go[work] if cell == receiver and a > r["end"]]
                again = [x["start"] for x in rs if x["cell"] == receiver and x["start"] > r["end"]]
                first = bool(after) and (not again or min(after) <= min(again))
                stops.append((when(work, r["end"]), work, receiver, r["cell"], old, new, first))
                longest[work, receiver, r["cell"]] = max(longest[work, receiver, r["cell"]], old)
print("days receiver | stops now, works | stops new, works | of those that go away, let go next")
for days in (1, 3, 7, 30):
    for receiver, kind in (("I1", "judges"), ("I1", "complete check"), ("R1", "plan"), ("D1", "plan")):
        s = [x for x in stops if x[0] > now - days * DAY and x[2] == receiver
             and (receiver != "I1" or (x[3][0] == "M") == (kind == "complete check"))]
        n = [x for x in s if x[5] >= LIMIT]
        gone = [x for x in s if x[5] < LIMIT]
        print(days, receiver, kind, "|", len(s), len({x[1] for x in s}), "|", len(n), len({x[1] for x in n}), "|",
              sum(x[6] for x in gone), "of", len(gone))
print("longest rows", longest.most_common(3))
print("longest rows, letting go not read", alone.most_common(4))
for work in (143, 293, 70, 214, 401):
    s = [x for x in stops if x[1] == work]
    print("work", work, "stops now", len(s), "new", sum(x[5] >= LIMIT for x in s))
