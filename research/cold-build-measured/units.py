#!/usr/bin/env -S python3 -I
"""Reads a table of the measurement `cold-build` and prints, for each unit, the median over the rounds of its
processor seconds and its seconds by the clock on each of two sides, largest growth first; then the sums by kind of
unit. `research/cold-build-measured.md` holds what it printed. The build's seconds by the clock are `clock`, and its
processor seconds `compiling` and `linking` together; in the three tables kept from before the measurement was declared
the clock is `total` and `linking` is 0, as the record says, and it reads them so.

    units.py TABLE [REFERENCE SIDE]

REFERENCE and SIDE are sides of the table, `base` and `candidate` where left out.
"""

import csv
import statistics
import sys

KINDS = ("lib", "libtest", "tests", "bin")


def medians(path: str) -> dict:
    """For each side, the median of each column over the side's rows."""
    sides = {}
    with open(path, encoding="utf-8", newline="") as table:
        for row in csv.DictReader(table):
            sides.setdefault(row["side"], []).append(row)
    for rows in sides.values():
        for row in rows:
            row["processor"] = float(row["compiling"]) + float(row["linking"])
            row.setdefault("clock", row["total"])
    return {side: {name: statistics.median(float(row[name]) for row in rows)
                   for name in rows[0] if name not in ("side", "round", "piece")}
            for side, rows in sides.items()}


def main(argv) -> int:
    if len(argv) not in (2, 4):
        print(__doc__, file=sys.stderr)
        return 2
    reference, side = (argv[2], argv[3]) if len(argv) == 4 else ("base", "candidate")
    of = medians(argv[1])
    old, new = of[reference], of[side]
    print(f"{'':24s} {reference:>10s} {side:>10s}")
    for name in ("clock", "processor", "units"):
        print(f"{name:24s} {old[name]:10.2f} {new[name]:10.2f} {(new[name] / old[name] - 1) * 100:+6.1f}%")
    units = sorted({name[2:] for name in old if name.startswith("c_")},
                   key=lambda unit: old["c_" + unit] - new["c_" + unit])
    print(f"\n{'unit':24s} {'cpu ' + reference:>10s} {'cpu ' + side:>10s} {'more':>7s} {'clock ' + reference:>11s} "
          f"{'clock ' + side:>11s} {'start':>6s} {'ready':>6s}")
    sums = {kind: [0.0, 0.0] for kind in KINDS}
    for unit in units:
        before, after = old["c_" + unit], new["c_" + unit]
        if before == 0 and after == 0:
            continue
        kind = unit.split("_", 1)[0]
        sums[kind][0] += before
        sums[kind][1] += after
        ready = new.get("m_" + unit)
        print(f"{unit:24s} {before:10.2f} {after:10.2f} {after - before:+7.2f} {old['w_' + unit]:11.2f} "
              f"{new['w_' + unit]:11.2f} {new['s_' + unit]:6.1f} {'' if ready is None else format(ready, '6.1f'):>6s}")
    print()
    for kind, (before, after) in sums.items():
        print(f"{'all ' + kind:24s} {before:10.2f} {after:10.2f} {after - before:+7.2f}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
