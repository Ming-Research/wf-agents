"""Simulates one project's merge queue under several rules for the checks of waiting works before their turn.

Used by research/checked-works-first-replayed.md, which says where the numbers below were read. It reads nothing: run it
as `python3 research/checked-works-first-replayed.py`, with the numbers of the cases to run where not all are wanted.
Times are minutes. Each rule meets the same drawn works (`seed`).
"""

import hashlib
import random
import statistics
import sys

MOST = 6  # works in a lot
PLACES = 8  # checks of waiting works at once
HOURS = 100
# today: the works that waited longest. gate: only works whose check passed, where any has. keep: a check goes on
# though a work beneath did not land. red waits, red last: a work whose check failed on works that did not all land
# waits for its check on main alone, or comes last in the lot. green first: works whose check passed come first in the
# lot. main alone: every check is made on main without the lot being checked, and goes on whatever lands.
# alone after: a work whose unfinished check was dropped with a lot that failed is checked next on main alone.
RULES = ["today", "gate", "keep", "gate+keep", "red waits", "green first", "red last", "main alone", "alone after"]


DRAWN = {}


def rnd(*key):
    """The same number between 0 and 1 for the same key, whatever the rule that asks."""
    if key not in DRAWN:
        DRAWN[key] = int.from_bytes(hashlib.blake2b(repr(key).encode(), digest_size=6).digest(), "big") / 2**48
    return DRAWN[key]


class World:
    """What a stay of a work in the queue is: whether it fails by itself, with whom it fails or conflicts, its times."""

    def __init__(self, seed, conflict, bad, pair, check, lot, late, saturated, arrivals):
        self.__dict__.update(locals())

    def length(self, kind, *key):
        among = getattr(self, kind)
        return among[int(rnd(self.seed, kind, *key) * len(among))]

    def is_bad(self, s):
        return rnd(self.seed, "bad", s) < self.bad

    # Of the works that fail by themselves, those that fail only once a work landed after they began to wait.
    def is_late(self, s):
        return rnd(self.seed, "late", s) < self.late

    def clash(self, a, b, what, p):
        return rnd(self.seed, what, *sorted([a, b])) < p


class Stay:
    def __init__(self, work, turn, at):
        self.id, self.work, self.at = (work, turn), work, at
        self.came = 0  # works landed as it began to wait
        self.run = None  # (begun, ends, the works beneath, whether it shows a failure of the work's own)
        self.verdict = None  # "green", "red" (on works that did not all land), "own" (failed, waits for `beneath`)
        self.beneath = []
        self.spoiled = False  # its unfinished check was dropped with a lot that failed


def simulate(w, rule):
    now, landed, lots, reds, waited, spent, lost = 0.0, [], 0, 0, [], 0.0, 0
    queue, pending, serial, first = [], [], 0, {}
    lot, ends = None, None

    def new(at):
        nonlocal serial
        serial += 1
        first[serial] = at
        pending.append((at, serial, 0))

    if w.saturated:
        for _ in range(w.saturated):
            new(0.0)
    else:
        t, r = 0.0, random.Random(repr((w.seed, "arrive")))
        while t < HOURS * 60:
            t += r.expovariate(w.arrivals / 60)
            new(t)

    def leaves(s, why):
        among = w.gaps[why]
        gap = among[int(rnd(w.seed, "gap", s.id) * len(among))]
        pending.append((now + gap, s.work, s.id[1] + 1))
        queue.remove(s)

    def with_one_of(s, others):
        return any(w.clash(s.id, b.id, "pair", w.pair) for b in others)

    # A check begun now: on the lot being checked, or on main alone.
    def begin(s, alone=False):
        base = [] if alone or lot is None else list(lot)
        if any(w.clash(s.id, b.id, "conflict", w.conflict) for b in base):
            return
        shows = bool(base) or not w.is_late(s.id) or len(landed) > s.came
        s.run = (now, now + w.length("check", s.id, len(landed)), base, w.is_bad(s.id) and shows)

    # After a lot lands or is listed anew: what the checks of the waiting works, and their failures, stand on now.
    def restand():
        down = {x.id for x in landed}
        ahead = down | {x.id for x in lot or []}
        for s in list(queue):
            if s.run and s.run[2]:
                if all(b.id in down for b in s.run[2]):
                    # All it stands on has landed: the run is as one on main alone from here on.
                    s.run = (s.run[0], s.run[1], [], s.run[3] or with_one_of(s, s.run[2]))
                elif not all(b.id in ahead for b in s.run[2]) and rule not in ("keep", "gate+keep"):
                    s.run = None
                    s.spoiled = True
            elif s.verdict == "own":
                if all(b.id in down for b in s.beneath):
                    leaves(s, "red")
                elif not all(b.id in ahead for b in s.beneath):
                    s.verdict = "red"

    def ask():
        for s in queue:
            if sum(q.run is not None for q in queue) + sum(q.run is not None for q in lot or []) >= PLACES:
                return
            if s.run is None and s.verdict is None and lot is not None:
                begin(s, alone=rule == "main alone" or (rule == "alone after" and s.spoiled))
            elif s.run is None and s.verdict == "red":
                begin(s, alone=True)

    def form():
        nonlocal lot, ends, lots, verdict
        if not queue:
            return
        order = sorted(queue, key=lambda s: s.at)
        green = [s for s in order if s.verdict == "green"]
        red = [s for s in order if s.verdict == "red"]
        if rule in ("gate", "gate+keep") and green:
            order = green
        elif rule == "red waits":
            order = [s for s in order if s not in red] or order
        elif rule == "green first":
            order = green + [s for s in order if s not in green]
        elif rule == "red last":
            order = [s for s in order if s not in red] + red
        lot = []
        for s in order:
            if len(lot) < MOST and not any(w.clash(s.id, b.id, "conflict", w.conflict) for b in lot):
                lot.append(s)
        for s in lot:
            queue.remove(s)
            # Today's rule: a run goes on where all it stands on has landed, else it ends with the turn.
            if s.run and s.run[2]:
                s.run = None
        lots += 1
        bad = next((i for i, s in enumerate(lot) if w.is_bad(s.id) or with_one_of(s, lot[:i])), None)
        verdict = bad
        ends = now + w.length("lot", lots) + (w.search if bad is not None else 0)

    verdict = None
    while now < HOURS * 60:
        ask()
        if lot is None:
            form()
            ask()
        times = [p[0] for p in pending] + [s.run[1] for s in queue + (lot or []) if s.run]
        if lot is not None:
            times.append(ends)
        now = max(now, min(times))
        for p in [p for p in pending if p[0] <= now]:
            pending.remove(p)
            queue.append(Stay(p[1], p[2], p[0]))
            queue[-1].came = len(landed)
        for s in [s for s in queue + (lot or []) if s.run and s.run[1] <= now]:
            begun, _, base, own = s.run
            s.run = None
            spent += now - begun
            under = any(w.is_bad(b.id) or with_one_of(b, base[:i]) for i, b in enumerate(base))
            own = own or with_one_of(s, base)
            if lot is not None and s in lot:
                if own and not under:  # the followed run sends it back; the others are checked again
                    rest = [x for x in lot if x is not s]
                    queue.extend(lot)
                    lot, ends = None, None
                    leaves(s, "red")
                    if rest:
                        form()
                    restand()
                continue
            if not (own or under):
                s.verdict = "green"
            elif not base:
                leaves(s, "red")
            elif under:
                s.verdict = "red"
                lost += 1
            else:
                s.verdict, s.beneath = "own", base  # sent back once what it stands on has landed
        if lot is not None and ends is not None and ends <= now:
            done, lot = lot, None
            good = done if verdict is None else done[:verdict]
            queue.extend(done[len(good):])
            for s in good:
                landed.append(s)
                waited.append(now - first[s.work])
                if w.saturated:
                    new(now)
            if verdict is not None:
                reds += 1
                leaves(done[verdict], "red")
            for s in list(queue):
                if any(w.clash(s.id, g.id, "conflict", w.conflict) for g in good):
                    leaves(s, "conflict")
            restand()
            ends = None
    return dict(
        merges=len(landed) / HOURS, lots=lots / HOURS, reds=reds / max(lots, 1), wait=statistics.median(waited),
        worst=max([now - first[s.work] for s in queue] + waited), jobs=spent / 60 / HOURS, lost=lost / HOURS)


SLOW = dict(check=[38, 40, 44, 44, 47, 47, 48, 49, 50, 50, 52, 55, 56, 57, 57, 57, 59, 66, 72],
            lot=[31, 32, 34, 34, 41, 42, 42, 45])
FAST = dict(check=[22, 24, 27, 29, 29, 32, 32, 32, 33, 33, 36, 36, 36, 39, 40, 46],
            lot=[7, 9, 17, 20, 20, 21, 22, 22, 23, 24, 26, 27, 28, 29, 31])
World.gaps = dict(red=[32, 37, 38, 42, 43, 47, 50, 64, 75, 86, 88, 107],
                  conflict=[20, 26, 28, 30, 35, 41, 45, 60, 104, 163])


def table(title, seeds=60, **k):
    k = dict(conflict=0.15, bad=0.25, pair=0.05, late=0.5, saturated=0, arrivals=2.0, search=8) | k
    search = k.pop("search")
    print(f"\n{title}\nrule          merges/h  against today (sd of mean)  lots/h  red lots  median min to merge  worst h"
          "  checks at once")
    base = None
    for rule in RULES:
        got = []
        for seed in range(seeds):
            DRAWN.clear()
            w = World(seed, **k)
            w.search = search
            got.append(simulate(w, rule))
        m = [g["merges"] for g in got]
        base = base or m
        d = [a - b for a, b in zip(m, base)]
        mean = lambda key: statistics.mean(g[key] for g in got)
        print(f"{rule:12} {statistics.mean(m):8.2f}  {statistics.mean(d):+8.2f} ({statistics.stdev(d) / seeds ** 0.5:.2f})"
              f"{'':12}{mean('lots'):8.2f} {mean('reds'):8.0%} {mean('wait'):15.0f} {mean('worst') / 60:12.1f} {mean('jobs'):10.1f}")


HELD = dict(saturated=10, **SLOW)
CASES = [
    ("0. 28 December before #2099, 10 works in the project's hands", dict(HELD, search=45)),
    ("1. the same with #2099", dict(HELD)),
    ("2. as 1, 20 works", dict(HELD, saturated=20)),
    ("3. as 1, more failures", dict(HELD, bad=0.35, pair=0.07)),
    ("4. as 1, fewer failures", dict(HELD, bad=0.15, pair=0.03)),
    ("5. as 1, fewer conflicts", dict(HELD, conflict=0.05)),
    ("6. as 1, every failure caused by what landed before the work came", dict(HELD, late=0.0)),
    ("7. as 1, every failure caused by what landed after", dict(HELD, late=1.0)),
    ("8. as 1, 2 new works an hour instead of 10 in hand", dict(HELD, saturated=0)),
    ("9. 26 and 27 December, 10 works", dict(FAST, saturated=10, bad=0.1, pair=0.02, conflict=0.3)),
]

if __name__ == "__main__":
    # The numbers of the cases to run, all where none is given.
    for n in [int(n) for n in sys.argv[1:]] or range(len(CASES)):
        table(CASES[n][0], **CASES[n][1])
