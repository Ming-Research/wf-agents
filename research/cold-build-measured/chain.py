#!/usr/bin/env -S python3 -I
"""Works out, from a table of the measurement `cold-build` and the manifests of a checkout, how long the build would
take were there a processor for every unit that can start: each unit starts when what it waits for is done, and the
longest chain of units is the build's time. `research/cold-build-measured.md` holds what it printed.

    chain.py TABLE CHECKOUT [SIDE] [UNIT=FACTOR ...] [-PACKAGE:DEPENDENCY ...]

A library starts once the metadata of every library it uses is ready, and its own metadata is ready `m - s` seconds
later, as the table gives them. A unit that is linked (a library with its tests, a test program, the program) starts
once every library it uses, directly or through others, is built whole; a test program and the program's tests also
wait for their own package's library. Each unit takes the median of its seconds by the clock over the side's rounds.
Those seconds were measured with eight threads busy, so the chain is longer than on a machine with processors to
spare; two chains worked out from two sides of one table are compared, not read as seconds of another machine.

`UNIT=FACTOR` multiplies a unit's seconds (`libtest_carry=0.5`), and `-PACKAGE:DEPENDENCY` takes a dependency away, to
ask what a change would give. The manifests are read as written: the lines `name = { path = ... }` under `[dependencies]` and
`[dev-dependencies]`.
"""

import csv
import statistics
import sys
import re
from pathlib import Path

LINKED = ("libtest", "tests", "bin")


def medians(path: str, side: str) -> dict:
    with open(path, encoding="utf-8", newline="") as table:
        rows = [row for row in csv.DictReader(table) if row["side"] == side]
    if not rows:
        raise SystemExit(f"chain.py: the table has no side {side}")
    # The build's seconds by the clock are `clock`; the tables kept from before the measurement hold them in `total`.
    for row in rows:
        row.setdefault("clock", row["total"])
    return {name: statistics.median(float(row[name]) for row in rows) for name in rows[0]
            if name not in ("side", "round", "piece")}


def manifests(checkout: Path) -> dict:
    """For each package of `checkout/crates`, the packages of the workspace it uses, as (normal, for its tests): the
    lines `name = { path = ... }` of its manifest's `[dependencies]` and `[dev-dependencies]`."""
    found = {}
    for manifest in sorted((checkout / "crates").glob("*/Cargo.toml")):
        name, tables, table = None, {"dependencies": set(), "dev-dependencies": set()}, None
        for line in manifest.read_text(encoding="utf-8").splitlines():
            header = re.fullmatch(r"\[([^\]]+)\]\s*", line)
            if header:
                table = header.group(1)
            elif table == "package" and re.match(r"name\s*=", line):
                name = line.split('"')[1]
            elif table in tables and re.match(r"[A-Za-z0-9_-]+\s*=\s*\{[^}]*\bpath\s*=", line):
                tables[table].add(line.split("=")[0].strip())
        found[name] = (tables["dependencies"], tables["dev-dependencies"])
    return found


def main(argv) -> int:
    if len(argv) < 3:
        print(__doc__, file=sys.stderr)
        return 2
    table, checkout = argv[1], Path(argv[2])
    rest = argv[3:]
    side = rest.pop(0) if rest and "=" not in rest[0] and not rest[0].startswith("-") else "candidate"
    of = medians(table, side)
    uses = manifests(checkout)
    for word in rest:
        if word.startswith("-"):
            package, dependency = word[1:].split(":")
            uses[package][0].discard(dependency)
        else:
            unit, factor = word.split("=")
            of["w_" + unit] *= float(factor)
            if "m_" + unit in of:
                of["m_" + unit] = of["s_" + unit] + (of["m_" + unit] - of["s_" + unit]) * float(factor)

    ready, done, before = {}, {}, {}

    def library(package):
        """When the metadata of the package's library is ready and when it is built whole."""
        if package not in ready:
            start, last = 0.0, None
            for used in sorted(uses[package][0]):
                library(used)
                if ready[used] > start:
                    start, last = ready[used], "lib_" + used
            front = of.get(f"m_lib_{package}", 0.0) - of.get(f"s_lib_{package}", 0.0)
            ready[package] = start + max(front, 0.0)
            done[package] = start + of.get(f"w_lib_{package}", 0.0)
            before["lib_" + package] = last
        return ready[package], done[package]

    def reached(package, tests):
        """Every package the unit links: what the package uses, and what those use."""
        seen, left = set(), list(uses[package][0] | (uses[package][1] if tests else set()))
        while left:
            name = left.pop()
            if name not in seen and name in uses:
                seen.add(name)
                left.extend(uses[name][0])
        return seen

    ends = {}
    for package in uses:
        library(package)
    for package in uses:
        for kind in LINKED:
            seconds = of.get(f"w_{kind}_{package}", 0.0)
            if seconds == 0.0:
                continue
            waits = reached(package, kind != "bin")
            # A test program links its own package's library; a library with its tests compiles that library's
            # sources itself, and waits only for what they use.
            if kind == "tests" and of.get(f"w_lib_{package}", 0.0):
                waits = waits | {package}
            start, last = 0.0, None
            for used in sorted(waits):
                if done[used] > start:
                    start, last = done[used], "lib_" + used
            ends[f"{kind}_{package}"] = (start, start + seconds)
            before[f"{kind}_{package}"] = last
    for package in uses:
        ends[f"lib_{package}"] = (done[package] - of.get(f"w_lib_{package}", 0.0), done[package])
    print(f"{side}: the build by the clock took {of['clock']:.1f} s; with a processor for every unit it ends at "
          f"{max(end for _, end in ends.values()):.1f} s")
    print("the units that end last:")
    for unit, (start, end) in sorted(ends.items(), key=lambda item: -item[1][1])[:6]:
        chain, at = [], unit
        while at:
            chain.append(at)
            at = before.get(at)
        print(f"  {unit:22s} {start:6.1f} .. {end:6.1f}   after " + " <- ".join(chain[1:]))
    print("when each library's metadata is ready on the chain of the last unit:")
    last = max(ends.items(), key=lambda item: item[1][1])[0]
    at = before.get(last)
    while at:
        package = at[len("lib_"):]
        print(f"  {at:22s} ready {ready[package]:6.1f}  built {done[package]:6.1f}")
        at = before.get(at)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
