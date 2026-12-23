#!/usr/bin/env -S python3 -I
"""The computations of `research/measurement-rounds-by-data.md`, for #710: the rank of the distribution-free interval
of a median against a published table, and what the stop rule of a measurement does on simulated rounds. The note
says each question, what is compared and what rejects each proposal; this file only computes.

    measurement-rounds-by-data.py ranks      question 1: the ranks against the published tables
    measurement-rounds-by-data.py looks      question 2: looks after every slice, and the two rules for the twin
    measurement-rounds-by-data.py levels     question 3: each comparison at 95 in a hundred against one level for 72
    measurement-rounds-by-data.py estimate   question 4: the two estimates of the rounds still needed
    measurement-rounds-by-data.py rows FILE JOB_SECONDS
                                             questions 5, 6 and 8: what a run of `rust-build` as main had it on
                                             5 December 2026 says, from the CSV file its result gave, kept beside this
                                             file, and the seconds its job took
    measurement-rounds-by-data.py vectors    seeded sequences of ratios, with what the rule taken gives each, which the
                                             engine's rule (`crates/carry_base/src/comparing.rs`) is tested against:
                                             its output is `crates/carry/tests/fixtures/comparing/vectors.csv`
    measurement-rounds-by-data.py order      the rules by which pieces end for time: whether one ends a piece that
                                             would run on and be reached beside the pieces that run the next slice

Everything but `vectors` and `order` is in logarithms of the ratios: no change is 0, and the resolution `r` is 1, so a
spread is in units of the resolution. `vectors` writes ratios and judges them as the engine does, a resolution being a
part of the reference's value. `order` is in rounds and seconds, and computes every case of a grid with no chance in
it. It needs only the standard library, and each command ends within a minute on one processor.
"""

import bisect
import csv
import itertools
import math
import random
import statistics
import sys
from fractions import Fraction

LEVEL = Fraction(95, 100)
FIRST = 6
LIMIT = 96
TRIALS = 4000

# Table A-7, "Critical Values for the Sign Test", of M. F. Triola, Elementary Statistics, 9th edition (Pearson 2004),
# the column of 0.05 in two tails, for n of 1 to 25: the largest count of the less frequent sign that rejects, None
# where the table prints `*` (no count rejects).
TRIOLA = [None, None, None, None, None, 0, 0, 0, 1, 1, 1, 2, 2, 2, 3, 3, 4, 4, 4, 5, 5, 5, 6, 6, 7]
# J. Hanley, "The sign test" (McGill, 2001), the table of the cumulative binomial at one half: for each n, the largest
# count whose entry is at most 0.025, read from the rows of 30, 40 and 50.
HANLEY = {30: 9, 40: 13, 50: 17}


def rank(n: int, level: Fraction = LEVEL):
    """The rank `k` of the interval of `n` values at `level`: the largest for which the two tails below it hold at
    most what the level leaves; None where no rank does."""
    left = (1 - level) * 2**n
    k, tail = 0, 0
    while 2 * (tail + math.comb(n, k)) <= left:
        tail += math.comb(n, k)
        k += 1
    return k or None


def ranks() -> int:
    wrong = 0
    for n, count in enumerate(TRIOLA, 1):
        want = None if count is None else count + 1
        got = rank(n)
        wrong += got != want
        print(f"n {n:>2}: rank {got}, the table's {want}{'' if got == want else '  DIFFERS'}")
    for n, count in HANLEY.items():
        got = rank(n)
        wrong += got != count + 1
        print(f"n {n:>2}: rank {got}, the table's {count + 1}{'' if got == count + 1 else '  DIFFERS'}")
    print(f"{wrong} differ")
    return 1 if wrong else 0


RANKS = {}


def ends(ordered: list, level: Fraction = LEVEL):
    """The interval of the values, given in order; None where there are too few."""
    n = len(ordered)
    if (n, level) not in RANKS:
        RANKS[n, level] = rank(n, level)
    k = RANKS[n, level]
    return None if k is None else (ordered[k - 1], ordered[n - k])


class Noise:
    """What one run of a side adds to its logarithm: `spread` is that of a ratio of two runs."""

    def __init__(self, kind: str, spread: float, rng: random.Random):
        self.kind, self.side, self.rng, self.wander = kind, spread / math.sqrt(2), rng, 0.0

    def run(self) -> float:
        scale = 5 if self.kind == "disturbed" and self.rng.random() < 0.1 else 1
        return self.rng.gauss(0, self.side * scale)

    def round(self, change: float, bias: float):
        """One round's logarithms of twin over base and candidate over base."""
        base = self.run()
        twin, candidate = bias + self.run() - base, change + self.run() - base
        if self.kind == "wandering":
            # A part of the ratio that stays from round to round: each round keeps 0.7 of the last one's.
            self.wander = 0.7 * self.wander + self.rng.gauss(0, self.side)
            candidate += self.wander
        return twin, candidate


def walk(noise: Noise, change: float, bias: float, looks: list, twin_rule: str, level: Fraction = LEVEL):
    """One comparison taken to its stop: how it stopped (`changed`, `same`, `biased` or `unresolved`) and after how
    many rounds."""
    twins, candidates, doubted = [], [], False
    for look in looks:
        while len(twins) < look:
            twin, candidate = noise.round(change, bias)
            bisect.insort(twins, twin)
            bisect.insort(candidates, candidate)
        low, high = ends(candidates, level)
        twin_low, twin_high = ends(twins, level)
        if twin_rule != "none" and (twin_low > 0 or twin_high < 0):
            if twin_rule == "T0" or doubted:
                return "biased", look
            doubted = True
            continue
        doubted = False
        if low > 0 or high < 0:
            return "changed", look
        if -1 <= low and high <= 1:
            return "same", look
    return "unresolved", looks[-1]


def every(first: int, step: int, limit: int) -> list:
    return list(range(first, limit + 1, step))


def doubling(first: int, limit: int) -> list:
    looks = [first]
    while looks[-1] * 2 <= limit:
        looks.append(looks[-1] * 2)
    return looks


def shares(kind, spread, change, bias, looks, twin_rule, level=LEVEL, seed=1):
    rng = random.Random(seed)
    counts, rounds = {}, 0
    for _ in range(TRIALS):
        how, after = walk(Noise(kind, spread, rng), change, bias, looks, twin_rule, level)
        counts[how] = counts.get(how, 0) + 1
        rounds += after
    return {how: 100 * count / TRIALS for how, count in counts.items()}, rounds / TRIALS


SPREADS = (0.1, 0.25, 0.5, 1, 2)


def looks_command() -> int:
    six, twice = every(FIRST, FIRST, LIMIT), doubling(FIRST, LIMIT)
    print(f"{TRIALS} comparisons each; shares in a hundred; a spread is of one round's ratio, in resolutions.")
    print("\nNo change, no twin rule: the share that stops as changed, and the mean rounds to the stop.")
    print(f"{'noise':<10} {'spread':>6} | {'every 6':>8} {'rounds':>6} | {'6,12,24..':>9} {'rounds':>6}")
    for kind in ("normal", "disturbed", "wandering"):
        for spread in SPREADS:
            a, a_rounds = shares(kind, spread, 0, 0, six, "none")
            b, b_rounds = shares(kind, spread, 0, 0, twice, "none")
            print(f"{kind:<10} {spread:>6} | {a.get('changed', 0):>8.1f} {a_rounds:>6.1f} | "
                  f"{b.get('changed', 0):>9.1f} {b_rounds:>6.1f}")
    print("\nA change of twice the resolution, no twin rule, normal noise: the share that stops as changed, and the "
          "rounds.")
    for spread in SPREADS:
        a, a_rounds = shares("normal", spread, 2, 0, six, "none")
        b, b_rounds = shares("normal", spread, 2, 0, twice, "none")
        print(f"{'normal':<10} {spread:>6} | {a.get('changed', 0):>8.1f} {a_rounds:>6.1f} | "
              f"{b.get('changed', 0):>9.1f} {b_rounds:>6.1f}")
    for looks, name in ((six, "every 6"), (twice, "6,12,24..")):
        print(f"\nThe twin's rules, looks {name}, normal noise, no change: the share that stops with no conclusion "
              "(no bias; a bias of 0.2; a bias of 2), and the rounds with no bias.")
        print(f"{'spread':>6} | {'T0 none':>8} {'0.2':>6} {'2':>6} {'rounds':>6} | {'T2 none':>8} {'0.2':>6} {'2':>6} "
              f"{'rounds':>6}")
        for spread in SPREADS:
            row = []
            for rule in ("T0", "T2"):
                none, none_rounds = shares("normal", spread, 0, 0, looks, rule)
                small, _ = shares("normal", spread, 0, 0.2, looks, rule)
                large, _ = shares("normal", spread, 0, 2, looks, rule)
                row.append(f"{none.get('biased', 0):>8.1f} {small.get('biased', 0):>6.1f} "
                           f"{large.get('biased', 0):>6.1f} {none_rounds:>6.1f}")
            print(f"{spread:>6} | {' | '.join(row)}")
    return 0


def levels_command() -> int:
    many = 1 - Fraction(5, 100) / 72
    first = next(n for n in range(1, 100) if rank(n, many))
    print(f"One level for 72 comparisons is {float(many):.5f}; its first interval needs {first} rounds.")
    print("No change, normal noise, no twin rule: the share that stops as changed and the mean rounds, at 95 in a "
          "hundred (looks every 6 from 6) and at that level (looks every 6 from its first).")
    print(f"{'spread':>6} | {'95':>6} {'rounds':>6} | {'for 72':>6} {'rounds':>6}")
    total = [0.0, 0.0]
    for spread in SPREADS:
        a, a_rounds = shares("normal", spread, 0, 0, every(FIRST, FIRST, LIMIT), "none")
        b, b_rounds = shares("normal", spread, 0, 0, every(first, FIRST, LIMIT), "none", many)
        total[0] += a_rounds
        total[1] += b_rounds
        print(f"{spread:>6} | {a.get('changed', 0):>6.1f} {a_rounds:>6.1f} | {b.get('changed', 0):>6.2f} "
              f"{b_rounds:>6.1f}")
    print(f"The rounds summed over the spreads: {total[0]:.1f} and {total[1]:.1f}, {total[1] / total[0]:.2f} times.")
    return 0


def target(low: float, high: float, resolution: float = 1.0) -> float:
    """The half-width at which a comparison with this interval would stop, its centre staying where it is: the larger of
    the centre's distance from 0 and the resolution, in the same logarithms, less that distance."""
    centre = abs((low + high) / 2)
    return max(centre, resolution - centre)


def e1(values: list) -> float:
    low, high = ends(values)
    return len(values) * ((high - low) / 2 / target(low, high)) ** 2


def e2(values: list, cap: int, resolution: float = 1.0, quantile=statistics.NormalDist().inv_cdf) -> float:
    low, high = ends(values)
    middle = statistics.median(values)
    spread = 1.4826 * statistics.median(abs(value - middle) for value in values)
    for n in range(len(values), cap + 1, FIRST):
        k = rank(n)
        if spread * quantile((n - k + 1 - 0.375) / (n + 0.25)) <= target(low, high, resolution):
            return n
    return cap


def stopped(values: list) -> bool:
    low, high = ends(values)
    return low > 0 or high < 0 or (-1 <= low and high <= 1)


def off(at: int, looks: list, spread: float, change: float, trials: int, cap: int):
    """The true rounds over each estimate, for comparisons not stopped by the look `at`, where the estimate is made;
    None where too few of the comparisons tried were still going."""
    rng = random.Random(7)
    ratios = {"E1": [], "E2": []}
    for _ in range(100 * trials):
        if len(ratios["E1"]) == trials:
            return ratios
        noise = Noise("normal", spread, rng)
        values, held, true = [], None, None
        for look in looks:
            while len(values) < look:
                bisect.insort(values, noise.round(change, 0)[1])
            if stopped(values):
                true = look if look > at else None
                break
            if look == at:
                held = list(values)
        if held is None:
            continue
        true = true or cap
        ratios["E1"].append(true / max(e1(held), at))
        ratios["E2"].append(true / e2(held, cap))
    return None


def estimate_command() -> int:
    trials = 1500
    print(f"{trials} comparisons each that had not stopped at the look where the estimate is made; the true rounds "
          "over the estimate: the median, the 5th and the 95th value in a hundred, and the share whose true rounds are "
          "under half the estimate.")
    head = (f"{'at':>3} {'spread':>6} {'change':>6} | {'E1 median':>9} {'5th':>6} {'95th':>6} {'under half':>10} | "
            f"{'E2 median':>9} {'5th':>6} {'95th':>6} {'under half':>10}")
    # Question 4 as written: the estimate after the first slice, looks every 6 rounds to 600. Then, added after its
    # result: the estimate at each look of the looks taken in question 2 (6, 12, 24, ...), to 768.
    for title, looks, made, cap in (("Looks every 6 rounds:", every(FIRST, FIRST, 600), (FIRST,), 600),
                                    ("Looks at 6, 12, 24, ...:", doubling(FIRST, 768), (6, 12, 24), 768)):
        print(f"\n{title}\n{head}")
        for at in made:
            for spread in (0.5, 1, 2):
                for change in (0, 0.5):
                    ratios = off(at, looks, spread, change, trials, cap)
                    if ratios is None:
                        print(f"{at:>3} {spread:>6} {change:>6} | too few had not stopped")
                        continue
                    row = []
                    for name in ("E1", "E2"):
                        got = sorted(ratios[name])
                        under = 100 * sum(ratio < 0.5 for ratio in got) / trials
                        row.append(f"{statistics.median(got):>9.2f} {got[trials // 20]:>6.2f} "
                                   f"{got[trials * 19 // 20]:>6.2f} {under:>10.1f}")
                    print(f"{at:>3} {spread:>6} {change:>6} | {' | '.join(row)}")
    return 0


def rows_command(file: str, job_seconds: str) -> int:
    with open(file, newline="", encoding="utf-8") as held:
        rows = list(csv.DictReader(held))
    runs, medians = {}, {}
    for row in rows:
        key, seconds = (row["side"], row["piece"]), float(row["seconds"])
        if row["pair"] == "median":
            medians[key] = seconds
        else:
            runs.setdefault(key, {})[int(row["pair"])] = seconds
    # The file's own median rows against the medians of its runs: a row copied wrong shows here.
    wrong = [key for key, of in runs.items() if abs(statistics.median(of.values()) - medians[key]) > 5e-7]
    print(f"{len(rows)} rows; {len(wrong)} medians of the file differ from the medians of its runs{wrong or ''}")
    pairs = sorted(runs["base", "wall"])
    timing = sum(sum(runs[side, "wall"].values()) for side in ("base", "twin", "candidate"))
    job = float(job_seconds)
    a_round = timing / len(pairs)
    print(f"The job took {job:.0f} s; its {3 * len(pairs)} timed runs took {timing:.1f} s, {a_round:.1f} s a round; "
          f"the rest, its fixed part, is {job - timing:.1f} s. Six rounds take {6 * a_round:.1f} s, and half of that "
          f"is {3 * a_round:.1f} s.")
    for piece in ("whole-total", "request-total"):
        base = runs["base", piece]
        for side in ("twin", "candidate"):
            ratios = [runs[side, piece][pair] / base[pair] for pair in pairs]
            parts = ", ".join(f"{100 * (ratio - 1):+.2f}" for ratio in ratios)
            above = sum(ratio > 1 for ratio in ratios)
            print(f"{piece}, {side} over base, in a hundred, pairs {pairs[0]} to {pairs[-1]}: {parts}; the least "
                  f"{100 * (min(ratios) - 1):+.2f}, the greatest {100 * (max(ratios) - 1):+.2f}, the median "
                  f"{100 * (statistics.median(ratios) - 1):+.2f}; {above} of {len(ratios)} above 1")
    return 0


def quantile(p: float) -> float:
    """The quantile of the standard normal distribution at `p`: algorithm AS 241 (PPND16) of M. J. Wichura, "The
    Percentage Points of the Normal Distribution", Applied Statistics 37 (1988), as `statistics.NormalDist.inv_cdf`
    computes it, written here so that each sum and product is rounded on its own as Rust's are: that function is C in
    this Python, which the compiler may fuse a product and a sum in. The two differ by up to 7 units in the last place,
    8.3e-16 of the value, at p from 0.00001 to 0.99999 in steps of 0.00001 (measured on 5 December 2026)."""
    q = p - 0.5
    if abs(q) <= 0.425:
        r = 0.180625 - q * q
        num = (((((((2.5090809287301226727e+3 * r + 3.3430575583588128105e+4) * r + 6.7265770927008700853e+4) * r
                   + 4.5921953931549871457e+4) * r + 1.3731693765509461125e+4) * r + 1.9715909503065514427e+3) * r
                + 1.3314166789178437745e+2) * r + 3.3871328727963666080e+0) * q
        den = (((((((5.2264952788528545610e+3 * r + 2.8729085735721942674e+4) * r + 3.9307895800092710610e+4) * r
                   + 2.1213794301586595867e+4) * r + 5.3941960214247511077e+3) * r + 6.8718700749205790830e+2) * r
                + 4.2313330701600911252e+1) * r + 1.0)
        return num / den
    r = p if q <= 0.0 else 1.0 - p
    r = math.sqrt(-math.log(r))
    if r <= 5.0:
        r = r - 1.6
        num = (((((((7.74545014278341407640e-4 * r + 2.27238449892691845833e-2) * r + 2.41780725177450611770e-1) * r
                   + 1.27045825245236838258e+0) * r + 3.64784832476320460504e+0) * r + 5.76949722146069140550e+0) * r
                + 4.63033784615654529590e+0) * r + 1.42343711074968357734e+0)
        den = (((((((1.05075007164441684324e-9 * r + 5.47593808499534494600e-4) * r + 1.51986665636164571966e-2) * r
                   + 1.48103976427480074590e-1) * r + 6.89767334985100004550e-1) * r + 1.67638483018380384940e+0) * r
                + 2.05319162663775882187e+0) * r + 1.0)
    else:
        r = r - 5.0
        num = (((((((2.01033439929228813265e-7 * r + 2.71155556874348757815e-5) * r + 1.24266094738807843860e-3) * r
                   + 2.65321895265761230930e-2) * r + 2.96560571828504891230e-1) * r + 1.78482653991729133580e+0) * r
                + 5.46378491116411436990e+0) * r + 6.65790464350110377720e+0)
        den = (((((((2.04426310338993978564e-15 * r + 1.42151175831644588870e-7) * r + 1.84631831751005468180e-5) * r
                   + 7.86869131145613259100e-4) * r + 1.48753612908506148525e-2) * r + 1.36929880922735805310e-1) * r
                + 5.99832206555887937690e-1) * r + 1.0)
    x = num / den
    return -x if q < 0.0 else x


# The most rounds the engine's estimate counts to (`CAP` of `comparing.rs`): an estimate that reaches none under it is
# that many.
CAP = 6000


def ratio_walk(twins: list, candidates: list, resolution: float, looks: list):
    """One comparison of ratios taken to its stop as the engine's rule judges it, at the looks question 2 took: a twin
    whose interval holds no 1 makes the distance of its farther end from 1 the margin of every verdict, and where that
    interval also reaches beyond `1 - resolution` to `1 + resolution` there is no verdict, as by rule T2. Gives how
    it ended (`higher`, `lower`, `within`, `biased`, or `going` at the last look), the rounds of the look it ended at,
    and at each look where it went on, the rounds `e2` estimates, with the target of that resolution."""
    doubted, estimates = False, []
    for look in looks:
        twin, candidate = sorted(twins[:look]), sorted(candidates[:look])
        twin_low, twin_high = ends(twin)
        low, high = ends(candidate)
        shifted = twin_low > 1 or twin_high < 1
        bias = max(abs(twin_low - 1), abs(twin_high - 1)) if shifted else 0.0
        if shifted and (twin_low < 1 - resolution or twin_high > 1 + resolution):
            if doubted:
                return "biased", look, estimates
            doubted = True
            bias = 0.0
        else:
            doubted = False
            if low > 1 + bias:
                return "higher", look, estimates
            if high < 1 - bias:
                return "lower", look, estimates
            if 1 - resolution + bias <= low and high <= 1 + resolution - bias:
                return "within", look, estimates
        logs = sorted(math.log(ratio) for ratio in candidate)
        estimates.append((look, e2(logs, CAP, math.log(1 + resolution), quantile)))
    return "going", looks[-1], estimates


# Twins shifted from 1, against candidates that meet each side of the margin of a resolution of 0.01: a large change past
# a tiny bias, a small one past it, one on the far side of a bias near the resolution, and one straddling the margin; then
# twins under 1, one within the resolution whose far end alone makes a margin that holds a candidate above 1, and one
# beyond the resolution. Each is six rounds of twin and of candidate ratios, repeated to the last look; no ratio lies
# near a bar.
TINY = [1.0001, 1.0002, 1.00015, 1.00012, 1.00018, 1.00016]
SHIFTED = [
    (TINY, [0.71, 0.712, 0.708, 0.709, 0.711, 0.7105]),
    (TINY, [1.004, 1.005, 1.006, 1.0045, 1.0055, 1.0052]),
    ([1.0088, 1.009, 1.0092, 1.0089, 1.0091, 1.00905], [0.9948, 0.995, 0.9952, 0.9949, 0.9951, 0.99505]),
    ([1.0018, 1.002, 1.0022, 1.0019, 1.0021, 1.00205], [1.001, 1.007, 1.003, 1.0095, 1.005, 1.009]),
    ([0.991, 0.999, 0.993, 0.997, 0.994, 0.996], [1.004, 1.005, 1.006, 1.0045, 1.0055, 1.0052]),
    ([0.969, 0.971, 0.9695, 0.9705, 0.9692, 0.9708], [1.048, 1.052, 1.049, 1.051, 1.0495, 1.0505]),
]


def vector(out, resolution: float, twins: list, candidates: list, looks: list) -> None:
    """One sequence's line: what the rule gives it, and as many of its ratios as it ran."""
    end, after, estimates = ratio_walk(twins, candidates, resolution, looks)
    out.writerow([resolution, end, after, " ".join(f"{look}:{n}" for look, n in estimates),
                  " ".join(f"{ratio:.6f}" for ratio in twins[:after]),
                  " ".join(f"{ratio:.6f}" for ratio in candidates[:after])])


def vectors_command() -> int:
    """Seeded sequences that reach every end of the rule, each written with as many rounds as it ran: its resolution,
    its end, the rounds of the look it ended at, its estimates, then its twin's ratios and its candidate's."""
    looks = doubling(FIRST, LIMIT)
    out = csv.writer(sys.stdout, lineterminator="\n")
    out.writerow(["resolution", "end", "rounds", "estimates", "twin", "candidate"])
    seed = 0
    for kind in ("normal", "disturbed", "wandering"):
        for spread in (0.25, 0.5, 1, 2, 4):
            for change, bias in ((0, 0), (0.5, 0), (2, 0), (-2, 0), (0, 2), (0, 0.5)):
                seed += 1
                rng = random.Random(seed)
                resolution = (0.02, 0.05)[seed % 2]
                unit = math.log(1 + resolution)
                noise = Noise(kind, spread, rng)
                rounds = [noise.round(change, bias) for _ in range(LIMIT)]
                # Each ratio as six decimals, which both implementations read from the file as the same number.
                twins = [float(f"{math.exp(unit * twin):.6f}") for twin, _ in rounds]
                candidates = [float(f"{math.exp(unit * candidate):.6f}") for _, candidate in rounds]
                vector(out, resolution, twins, candidates, looks)
    for twins, candidates in SHIFTED:
        vector(out, 0.01, twins * (LIMIT // len(twins)), candidates * (LIMIT // len(candidates)), looks)
    return 0


# The part of its estimate a piece must need beyond the last look the time left allows for it to end early, which
# question 4 gave.
EARLY = 0.4


def last_look(pieces: list, seconds: dict, held: int, fixed: float, left: float) -> int:
    """The rounds that the slices of these pieces that fit in `left` seconds reach, one after another: each slice runs
    as many rounds as all before it, and takes `fixed` seconds and each piece's seconds a round."""
    a_round = sum(seconds[piece] for piece in pieces)
    last, spent = held, 0.0
    while last <= CAP:
        cost = fixed + last * a_round
        if spent + cost > left:
            break
        spent += cost
        last *= 2
    return last


def fits(pieces: list, seconds: dict, held: int, fixed: float, left: float) -> bool:
    """Whether the next slice of these pieces ends within `left` seconds."""
    return bool(pieces) and last_look(pieces, seconds, held, fixed, left) > held


def largest_first(needs: dict, seconds: dict, held: int, fixed: float, left: float) -> list:
    """The pieces that run the next slice by the rule first built: those over the last look of the pieces still
    measured end one at a time, the one that needs the most rounds first, the look worked out again without each; then
    the pieces left all end where their next slice does not fit."""
    going = sorted(needs)
    while True:
        last = last_look(going, seconds, held, fixed, left)
        over = [piece for piece in going if EARLY * needs[piece] > last]
        if not over:
            return going if fits(going, seconds, held, fixed, left) else []
        going.remove(max(over, key=lambda piece: (needs[piece], piece)))


def fewest_first(needs: dict, seconds: dict, held: int, fixed: float, left: float) -> list:
    """The pieces that run the next slice by two steps: each piece, the one that needs the fewest rounds first, goes on
    where it is within the last look of itself and the pieces before it that go on; then the pieces that go on all end
    where their next slice does not fit."""
    going = []
    for piece in sorted(needs, key=lambda piece: (needs[piece], piece)):
        if EARLY * needs[piece] <= last_look(going + [piece], seconds, held, fixed, left):
            going.append(piece)
    return sorted(going) if fits(going, seconds, held, fixed, left) else []


def one_rule(needs: dict, seconds: dict, held: int, fixed: float, left: float) -> list:
    """The pieces that run the next slice by one rule: each piece, the one that needs the fewest rounds first, goes on
    where a slice of itself and the pieces before it that go on fits, and it is within their last look."""
    going = []
    for piece in sorted(needs, key=lambda piece: (needs[piece], piece)):
        last = last_look(going + [piece], seconds, held, fixed, left)
        if last > held and EARLY * needs[piece] <= last:
            going.append(piece)
    return sorted(going)


RULES = (("largest first", largest_first), ("fewest first in two steps", fewest_first), ("the one rule", one_rule))


def ended_for_an_ended(run: list, needs: dict, seconds: dict, held: int, fixed: float, left: float) -> bool:
    """Whether a piece that does not run the next slice would: a slice of it and the pieces that run fits, and it is
    within their last look."""
    for piece in needs:
        if piece not in run:
            last = last_look(run + [piece], seconds, held, fixed, left)
            if last > held and EARLY * needs[piece] <= last:
                return True
    return False


def order_command() -> int:
    held, fixed, left = FIRST, 20.0, 100.0
    seconds = {"cheap": 3.0, "dear": 30.0}
    print(f"the worked cases: {held} rounds held, {fixed:g} s a slice beside its rounds, {left:g} s left; "
          + ", ".join(f"{piece} at {seconds[piece]:g} s a round" for piece in seconds))
    for pieces in (["cheap", "dear"], ["dear"], ["cheap"]):
        print(f"  the last look of {' and '.join(pieces)}: {last_look(pieces, seconds, held, fixed, left)} rounds")
    for dear in (30, 12):
        needs = {"cheap": 48, "dear": dear}
        print(f"  cheap needs {needs['cheap']} rounds and dear {dear}:")
        for name, rule in RULES:
            print(f"    {name}: {', '.join(rule(needs, seconds, held, fixed, left)) or 'no piece'} runs the next slice")
    print("the grid: needs of 12, 30, 48, 72, 120 and 600 rounds; 1, 3, 10 and 30 s a round; 50, 100, 200, 400 and "
          "800 s left")
    for count in (2, 3):
        names = ["a", "b", "c"][:count]
        cases, differ = 0, 0
        wrong = {name: 0 for name, _ in RULES}
        fewer = {name: 0 for name, _ in RULES}
        for rounds in itertools.product((12, 30, 48, 72, 120, 600), repeat=count):
            for a_round in itertools.product((1.0, 3.0, 10.0, 30.0), repeat=count):
                for left in (50.0, 100.0, 200.0, 400.0, 800.0):
                    needs, seconds = dict(zip(names, rounds)), dict(zip(names, a_round))
                    cases += 1
                    runs = {}
                    for name, rule in RULES:
                        run = runs[name] = rule(needs, seconds, held, fixed, left)
                        # The pieces that run have a slice that fits, and each is within their last look.
                        last = last_look(run, seconds, held, fixed, left)
                        assert not run or (last > held and all(EARLY * needs[piece] <= last for piece in run)), name
                        wrong[name] += ended_for_an_ended(run, needs, seconds, held, fixed, left)
                    for name, _ in RULES:
                        fewer[name] += not set(runs[name]) <= set(runs["the one rule"])
                    differ += runs["fewest first in two steps"] != runs["the one rule"]
        print(f"  {count} pieces, {cases} cases:")
        for name, _ in RULES:
            print(f"    {name}: a piece does not run that would beside the pieces that run, in {wrong[name]} cases")
        print(f"    a piece runs that the one rule ends, in {fewer['largest first']} cases largest first and "
              f"{fewer['fewest first in two steps']} fewest first in two steps")
        print(f"    the one rule and fewest first in two steps give other pieces in {differ} cases")
    return 0


COMMANDS = {"ranks": ranks, "looks": looks_command, "levels": levels_command, "estimate": estimate_command,
            "vectors": vectors_command, "order": order_command}

if __name__ == "__main__":
    if len(sys.argv) == 4 and sys.argv[1] == "rows":
        sys.exit(rows_command(sys.argv[2], sys.argv[3]))
    if len(sys.argv) != 2 or sys.argv[1] not in COMMANDS:
        print(__doc__, file=sys.stderr)
        sys.exit(2)
    sys.exit(COMMANDS[sys.argv[1]]())
