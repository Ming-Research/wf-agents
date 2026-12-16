"""Draws the lines of the replay of whole rows of calls (item 1309) and counts what each way would stop. The report is
research/calls-rows-counted-whole-replayed.md; the rows are research/calls-rows-counted-whole-replayed/rows.txt, what
research/calls-rows-counted-whole-replayed.sql gave on 2026-12-15, one line for each work: `<work> <flow> <rows>`, the
rows as the query gives them.

For each cell of each flow, a line is drawn as decision `a-line-comes-from-the-history-of-its-kind` draws it, and as
`judged_sorted` and `line_of_sorted` in crates/driver/src/history.rs do: from the cell's own rows where at least 19 of
them have a median above nothing, else from every row of its flow where at least 19; past the largest value left once
the top one in twenty is set aside, by as much as that is past the median. The line is drawn once from every row of the
store, not as each return recorded it.

- (b) the length of a row: the limit allows the whole number the line reaches, at least one, and the cell waits before
  the run after the first run past it, as `Walk::at_limit` does;
- (d) the spend of a row: the cell waits before the run after the first that takes the row's spend past the line.

Run: python3 -I research/calls-rows-counted-whole-replayed.py
"""

import math
import pathlib
import statistics
from collections import defaultdict

HISTORY_SAMPLES = 19
SET_ASIDE = 20
WEEK = 7 * 86400
ROWS = pathlib.Path(__file__).with_suffix("") / "rows.txt"


def line(values):
    """The line of a history, as `line_of_sorted` draws it."""
    s = sorted(values)
    n = len(s)
    place = max(0, n - (math.ceil(n / SET_ASIDE) + 1))
    return 2 * s[place] - statistics.median(s)


def judged(own, every):
    """The line of the cell's own values, or of every value of its flow, as `judged_sorted` gives it; none."""
    if len(own) >= HISTORY_SAMPLES and statistics.median(own) > 0:
        return line(own), "cell"
    if len(every) >= HISTORY_SAMPLES:
        value = line(every)
        if value > 0:
            return value, "flow"
    return None, None


def read():
    rows = []
    for text in ROWS.read_text().splitlines():
        work, flow, told = text.split(" ", 2)
        for row in told.split(";"):
            cell, runs, handed, began, *cents = row.split(" ")
            rows.append(
                {
                    "work": int(work),
                    "flow": flow,
                    "cell": cell,
                    "runs": int(runs),
                    "handed": handed,
                    "began": int(began),
                    "cents": [int(c) for c in cents],
                }
            )
    return rows


def main():
    rows = read()
    by_cell = defaultdict(list)
    by_flow = defaultdict(list)
    for r in rows:
        by_cell[(r["flow"], r["cell"])].append(r)
        by_flow[r["flow"]].append(r)
    first = min(r["began"] for r in rows)
    last = max(r["began"] for r in rows)
    weeks = (last - first) / WEEK
    print(f"rows {len(rows)}, works {len({r['work'] for r in rows})}, over {weeks:.1f} weeks")
    print(f"runs {sum(r['runs'] for r in rows)}, spend ${sum(sum(r['cents']) for r in rows) / 100:.2f}")
    stops = {"b": [], "d": []}
    print()
    print("flow cell rows | (b) line allowed stops held$ | (d) line$ stops held$")
    for (flow, cell), own in sorted(by_cell.items()):
        every = by_flow[flow]
        lb, scope_b = judged([r["runs"] for r in own], [r["runs"] for r in every])
        ld, scope_d = judged([sum(r["cents"]) for r in own], [sum(r["cents"]) for r in every])
        out_b = out_d = (0, 0)
        if lb is not None:
            allowed = max(1, math.floor(lb))
            hit = [r for r in own if r["runs"] > allowed]
            held = sum(sum(r["cents"][allowed + 1 :]) for r in hit)
            stops["b"] += [(r, allowed + 1) for r in hit]
            out_b = (len(hit), held)
        if ld is not None:
            hit = []
            held = 0
            for r in own:
                spent = 0
                for k, c in enumerate(r["cents"]):
                    spent += c
                    if spent > ld:
                        hit.append((r, k + 1))
                        held += sum(r["cents"][k + 1 :])
                        break
            stops["d"] += hit
            out_d = (len(hit), held)
        b = f"{lb:.1f}/{scope_b} {max(1, math.floor(lb))}" if lb is not None else "none"
        d = f"{ld / 100:.2f}/{scope_d}" if ld is not None else "none"
        print(
            f"{flow} {cell} {len(own)} | {b} {out_b[0]} {out_b[1] / 100:.2f}"
            f" | {d} {out_d[0]} {out_d[1] / 100:.2f}"
        )
    recent = last - 3 * WEEK
    for way, hit in stops.items():
        ended = defaultdict(int)
        for r, _ in hit:
            ended[r["handed"]] += 1
        late = [r for r, _ in hit if r["began"] >= recent]
        held = sum(sum(r["cents"][at:]) for r, at in hit)
        print()
        print(
            f"({way}) stops {len(hit)}, {len(hit) / weeks:.1f} a week; in the last three weeks {len(late)},"
            f" {len(late) / 3:.1f} a week; held ${held / 100:.2f}; ended by a hand-in {ended['1']},"
            f" by a run that dealt with nothing {ended['0']}, not ended {ended['-']}"
        )
        for r, at in hit:
            if r["flow"] == "architect":
                print(
                    f"  {r['work']} {r['cell']} runs {r['runs']} began {r['began']} stop before run {at + 1}"
                    f" held ${sum(r['cents'][at:]) / 100:.2f}"
                )


if __name__ == "__main__":
    main()
