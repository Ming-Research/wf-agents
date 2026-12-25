"""Replay of when a lot's early run starts (research/early-run-after-build.md).

Usage: python3 -I early-run-after-build.py TURNS LOTS RUNS
The three files are the results of the queries in the .md, as the engine's `query` writes them.
"""
import json
import sys

R = 143  # seconds of proof.yml on the exact kept build (item #1985)
DISPATCH = 30  # seconds from the turn to the early run's start
FOUR_FROM = 1798117428593  # Whitefoot's lot_most went from 2 to 4 (declaration_readings)


def parts(path):
    return [p for row in json.load(open(path))["rows"] for p in row["v"].split(";")]


turns = {int(w): json.loads(t) for w, t in (p.split("=", 1) for p in parts(sys.argv[1]))}
runs = {p.split(",")[0]: [int(x) for x in p.split(",")[1:]] for p in parts(sys.argv[3])}

lots = {}
for p in parts(sys.argv[2]):
    work, works, outcome, judged, time = p.split(",")
    lot = lots.setdefault((works, outcome, judged), {"works": [int(x) for x in works.split()],
                                                     "passed": outcome == "passed", "j": judged, "end": int(time)})
    held = [s["from"] for s in turns.get(int(work), []) if s["stand"] == "Holds" and s["from"] <= int(time)]
    if held:
        lot["turn"] = max(lot.get("turn", 0), max(held))
lots = sorted((l for l in lots.values() if "turn" in l), key=lambda l: l["turn"])


def wanting(at, but):
    """The works waiting for the turn at `at`, the longest first, as the engine's `following` orders them."""
    found = []
    for work, spans in turns.items():
        for s in spans:
            if work not in but and s["stand"] != "Holds" and s["from"] <= at < s["until"] \
                    and not s["stand"]["Wants"]["passed_over"]:
                found.append((s["stand"]["Wants"]["since"], work))
    return [w for _, w in sorted(found)]


def most(lot):
    return 4 if lot["turn"] >= FOUR_FROM else 2


applies = [False] * len(lots)
for i in range(1, len(lots)):
    before, lot = lots[i - 1], lots[i]
    asked = wanting(before["turn"] + 1, before["works"])[:most(before)]
    applies[i] = before["passed"] and bool(asked) and lot["works"][:len(asked)] == asked


def times(lot):
    """Seconds from the turn to the end of proof.yml and of the other workflows, or none where not read."""
    run = runs.get(lot["j"])
    if not run or not run[1]:
        return None
    _, proof_end, lean, others_end = run
    turn = lot["turn"] / 1000
    return proof_end / 1000 - turn, others_end / 1000 - turn, lean / 1000


def replay(rule, additive, applies):
    saved, early, counted, waited, started = 0.0, [None] * len(lots), 0, 0.0, 0
    for i, lot in enumerate(lots):
        now = times(lot)
        if now is None:
            continue
        counted += 1
        if not applies[i]:
            continue
        before, prior = lots[i - 1], times(lots[i - 1])
        if prior is None:
            continue
        proof, others, lean = now
        if lean <= 1.5 * R:
            continue  # nothing of the model to build: an early run changes nothing
        t0, t1 = before["turn"] / 1000, lot["turn"] / 1000
        own = early[i - 1]  # when the lot before's own early run ended
        # when the lot before's build is saved: by its early run, else by its own check
        kept = own if own is not None else t0 + prior[0]
        if rule == "now":
            start = t0 + DISPATCH
        elif rule == "always":
            start = max(t0 + DISPATCH, kept)
        else:  # "own": wait only for the lot before's own early run
            start = max(t0 + DISPATCH, own or 0)
        if start >= t1:
            continue  # the lot has the turn before the run would start
        takes = proof
        if start < kept and prior[2] > 1.5 * R:  # builds the lot before's changes too
            takes = proof + prior[0] - R if additive else max(proof, prior[0])
        end = start + takes
        early[i] = end
        new = max(0.0, end - t1) + R
        gain = max(others, proof) - max(others, new)
        saved += gain
        waited += max(0.0, end - t1)
        started += 1
    return saved, counted, started, waited


def report(applies):
    both = sum(applies[i] and applies[i - 1] for i in range(1, len(lots)))
    total = [max(t[0], t[1]) for t in map(times, lots) if t]
    print(f"lots {len(lots)}, early run would be of the next lot {sum(applies)}, of two lots running {both}, "
          f"mean check {sum(total) / len(total):.0f} s over {len(total)}")
    for rule in ("now", "always", "own"):
        for additive in (False, True):
            saved, counted, started, waited = replay(rule, additive, applies)
            print(f"{rule:6} {'additive' if additive else 'overlap '}: saves {saved / counted:5.1f} s a lot "
                  f"({100 * saved / sum(total):4.1f}%), runs {started}, "
                  f"the check waits for them {waited / counted:5.1f} s a lot")


report(applies)
partial = [i for i in range(1, len(lots)) if applies[i]
           and len(wanting(lots[i - 1]["turn"] + 1, lots[i - 1]["works"])[:most(lots[i - 1])]) < len(lots[i]["works"])]
print(f"\nwithout the {len(partial)} lots whose early run is of their first works only:")
report([a and i not in partial for i, a in enumerate(applies)])
