"""The arithmetic of the rule that says a step of the fast check became slower (`steps_slower` in
`crates/driver/src/timed.rs`, with `history::line`), computed on made-up series of one reading per commit, as the nightly
measurement of the whole rebuild gives them. It is the record of how the numbers in
`research/step-line-on-nightly-readings-simulated.md` were computed, and is no measurement of the system.

Run: python3 -I research/step-line-on-nightly-readings.py
"""

import bisect
import math
import random
import statistics

HISTORY_SAMPLES = 19
STEP_RUN_OF = 2
SET_ASIDE = 20
READINGS = 200
TRIALS = 200


def line_of_sorted(ordered):
    """`history::line_of_sorted`: past the largest value left once the top ceil(n / 20) are set aside, by as much as that
    is past the median."""
    n = len(ordered)
    place = max(n - (math.ceil(n / SET_ASIDE) + 1), 0)
    return 2.0 * ordered[place] - statistics.median(ordered)


def lines(values):
    """The line of the values before each place, none before the first."""
    ordered, out = [], [None]
    for value in values:
        bisect.insort(ordered, value)
        out.append(line_of_sorted(ordered))
    return out


def judged(values, before):
    """`steps_slower` for one step whose groups are `values`, one reading each: the place the step is slower from, or
    none. `before[at]` is the line of `values[:at]`."""
    n = len(values)
    if n < HISTORY_SAMPLES + STEP_RUN_OF:
        return None
    least_from = [math.inf] * (n + 1)
    for at in range(n - 1, -1, -1):
        least_from[at] = min(least_from[at + 1], values[at])
    start = None
    for at in range(HISTORY_SAMPLES, n - STEP_RUN_OF + 1):
        if least_from[at] > before[at]:
            start = (at, before[at])
            break
    if start is None:
        return None
    at, past = start
    run = at
    while run > 0 and values[run - 1] > past:
        run -= 1
    if run < HISTORY_SAMPLES:
        return None
    return run


def first_said(values):
    """The number of readings after which the rule, asked after each reading, first says the step is slower, and the
    place it says it is slower from; none where it never does."""
    before = lines(values)
    # A prefix can say something only where two readings in a row before its end are past the line before the first.
    pairs = [
        at
        for at in range(HISTORY_SAMPLES, len(values) - 1)
        if values[at] > before[at] and values[at + 1] > before[at]
    ]
    if not pairs:
        return None
    for end in range(pairs[0] + STEP_RUN_OF, len(values) + 1):
        place = judged(values[:end], before)
        if place is not None:
            return end, place
    return None


def series(levels, swing, rng):
    return [level * (1.0 + rng.gauss(0.0, swing)) for level in levels]


def flat():
    return [1.0] * READINGS


def jump(size):
    return [1.0] * 100 + [1.0 + size] * (READINGS - 100)


def growth(rate, after=0):
    return [1.0] * after + [(1.0 + rate) ** k for k in range(READINGS - after)]


def share(count):
    return f"{count}/{TRIALS}"


def main():
    rng = random.Random(635)
    print("swing | series | said | readings after the change when first said (median) | place said from (median)")
    for swing in (0.01, 0.02):
        found = [first_said(series(flat(), swing, rng)) for _ in range(TRIALS)]
        said = [f for f in found if f]
        print(f"{swing} | flat | {share(len(said))} | - | -")
        for size in (0.02, 0.03, 0.05, 0.10):
            found = [first_said(series(jump(size), swing, rng)) for _ in range(TRIALS)]
            # A jump is said where the place said from is the jump's commit or one of the two after it.
            right = [f for f in found if f and 100 <= f[1] <= 102]
            soon = [f[0] - 100 for f in right]
            print(
                f"{swing} | jump {size} at 100 | {share(len(right))} at it"
                f" ({share(sum(1 for f in found if f))} said at all) |"
                f" {statistics.median(soon) if soon else '-'} | -"
            )
        for rate in (0.002, 0.006, 0.02):
            for after in (0, 100):
                found = [first_said(series(growth(rate, after), swing, rng)) for _ in range(TRIALS)]
                said = [f for f in found if f]
                late = [f[0] - after for f in said]
                places = [f[1] for f in said]
                end = (1.0 + rate) ** (READINGS - after - 1)
                print(
                    f"{swing} | growth {rate} from {after} (x{end:.2f} at the end) | {share(len(said))} |"
                    f" {statistics.median(late) if late else '-'} | {statistics.median(places) if places else '-'}"
                )


if __name__ == "__main__":
    main()
