"""Reads the JUnit of each fast run of the measurement of part 3 of arch-test-times and prints what the plan asks.

Usage: analyse.py <times.tsv, or a directory of the runs' JUnit, one directory a run named <commit>-r<round>>
       named.txt new.txt control.txt [<tsv to write>]

For each run (commit, round) a test's time is divided by the run's load gauge, the sum of the four control tests'
times. A comparison X/Y in a round is the geometric mean, over the named tests, of each test's normalised time in X
divided by its normalised time in Y in the same round; over the rounds, its median is given, and each round's value.
The noise is H' (a second run of H's commit in each round) against H: the range its five values take. X equals Y by the
plan's rule where, in at least four of five rounds, X/Y lies within that range.
"""
import sys, pathlib, statistics, math, re, xml.etree.ElementTree as ET

out = pathlib.Path(sys.argv[1])
names = [l.strip() for l in open(sys.argv[2]) if l.strip()]
new = [l.strip() for l in open(sys.argv[3]) if l.strip()]
control = [l.strip() for l in open(sys.argv[4]) if l.strip()]
tsv = sys.argv[5] if len(sys.argv) > 5 else None
COMMITS = ["B0", "H", "Ht", "H1", "HD", "HDC", "P3"]
T = {}
if out.suffix == ".tsv":
    for line in open(out).read().splitlines()[1:]:
        c, r, n, x, failed = line.split("\t")
        T.setdefault((c, int(r)), {})[n] = (float(x), failed == "1")
for d in sorted(out.iterdir()) if out.is_dir() else []:
    if not d.is_dir() or "-r" not in d.name:
        continue
    c, r = d.name.split("-r")
    got = {}
    for p in d.rglob("*.xml"):
        for case in ET.parse(p).iter("testcase"):
            failed = case.find("failure") is not None or case.find("error") is not None
            got[case.get("name")] = (float(case.get("time") or 0), failed)
    if got:
        T[(c, int(r))] = got
ROUNDS = sorted({r for (_, r) in T})
print("runs read:", len(T), "rounds:", ROUNDS)
print("failed:", sorted((c, r, n) for (c, r), g in T.items() for n, (x, f) in g.items() if f) or "none")
missing = [(c, r, n) for (c, r) in T for n in names + control if n not in T[(c, r)]]
print("named or control tests with no result:", missing or "none")

def t(c, r, n):
    v = T.get((c, r), {}).get(n)
    return None if v is None else v[0]

def load(c, r):
    v = [t(c, r, n) for n in control]
    return sum(v) if all(x is not None for x in v) else None

def gmean(vs):
    vs = [v for v in vs if v]
    return math.exp(sum(map(math.log, vs)) / len(vs)) if vs else None

def round_ratio(x, y, r, tests, norm=True):
    per = []
    for n in tests:
        a, b = t(x, r, n), t(y, r, n)
        if not a or not b:
            continue
        if norm:
            la, lb = load(x, r), load(y, r)
            if not la or not lb:
                continue
            per.append((a / la) / (b / lb))
        else:
            per.append(a / b)
    return gmean(per)

print("\nload gauge (sum of the four control tests, s), by round:")
for c in COMMITS:
    print(f"  {c:4s}", " ".join(f"r{r}={load(c, r):.3f}" if load(c, r) else f"r{r}=-" for r in ROUNDS))

twin = [v for r in ROUNDS if (v := round_ratio("Ht", "H", r, names))]
twin_raw = [v for r in ROUNDS if (v := round_ratio("Ht", "H", r, names, norm=False))]
print("twin raw by round:", [round(v, 3) for v in twin_raw])
lo, hi = min(twin), max(twin)
slo, shi = min(min(v, 1 / v) for v in twin), max(max(v, 1 / v) for v in twin)
print(f"\nnoise: H'/H by round {[round(v, 3) for v in twin]}, range {lo:.3f}..{hi:.3f}; symmetric {slo:.3f}..{shi:.3f}")

COMPARE = [("H", "B0"), ("Ht", "B0"), ("H1", "H"), ("P3", "H"), ("P3", "H1"), ("HD", "B0"), ("HDC", "HD"),
           ("HDC", "B0"), ("HD", "H1"), ("P3", "B0"), ("H1", "B0"), ("P3", "HD")]
groups = [("driver", r"driver::"), ("engine", r"engineer::(merging|sent_back)"), ("service", r"works::"),
          ("context", r"engineer::(each|the_impl)"), ("web", r"routes::"), ("all", r".")]
print("\nX/Y over the 16 named tests, normalised by the load gauge: each round, median, and the plan's rule")
for x, y in COMPARE:
    vs = [v for r in ROUNDS if (v := round_ratio(x, y, r, names))]
    inside = sum(1 for v in vs if v and lo <= v <= hi)
    sinside = sum(1 for v in vs if v and slo <= v <= shi)
    med = statistics.median([v for v in vs if v])
    raw = statistics.median([v for r in ROUNDS if (v := round_ratio(x, y, r, names, norm=False))])
    print(f"  {x:3s}/{y:3s} rounds {' '.join(f'{v:.3f}' for v in vs)} | median {med:.3f} (raw {raw:.3f})"
          f" | within the twin's range in {inside}/{len(vs)} (symmetric {sinside}/{len(vs)})")
print("\nby group, normalised, median over rounds of the group's geometric mean")
for x, y in COMPARE:
    row = []
    for g, pat in groups[:-1]:
        sel = [n for n in names if re.match(pat, n)]
        vs = [v for r in ROUNDS if (v := round_ratio(x, y, r, sel))]
        row.append(f"{g}={statistics.median(vs):.2f}")
    print(f"  {x:3s}/{y:3s} " + " ".join(row))
print("\nper test: median over rounds of raw times (s)")
print(f"{'':60s} " + " ".join(f"{c:>6s}" for c in COMMITS))
for n in names + new + control:
    meds = []
    for c in COMMITS:
        v = [x for r in ROUNDS if (x := t(c, r, n)) is not None]
        meds.append(f"{statistics.median(v):6.3f}" if v else "     -")
    print(f"{n[:60]:60s} " + " ".join(meds))
if tsv:
    with open(tsv, "w") as f:
        f.write("commit\tround\ttest\tseconds\tfailed\n")
        for (c, r), g in sorted(T.items()):
            for n, (x, failed) in sorted(g.items()):
                f.write(f"{c}\t{r}\t{n}\t{x:.3f}\t{int(failed)}\n")
