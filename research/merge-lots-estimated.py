"""The simulation of merging in lots that #789's conclusion (section 5) estimated, rebuilt from its method.

Whom it serves: the measurement after launch of the lots of #845, which runs it again with the rates it measured. It
reads nothing and writes nothing: it prints, for lots of at most 1 to 16 works, how many works a project merges an hour
and how many runs of the full workflows each merge takes, while works always wait for the turn.

The method, as the conclusion states it: a round of the check takes the mean of the passing rounds of 12-07 (513 s,
the merge included); each work new to a check fails by its own change with probability q; each run of the full
workflows fails for a reason no work made with probability r, and the lot is checked again as it is; a lot that fails
by a work's change finds that work in ceil(log2 n) steps of 3 minutes each, the work leaves, and the works that stay
fail no more and are checked again with others filling the lot. A work sent back comes again as new, so that it fails
with q again. With works always waiting, the 42 minutes a work takes to come back do not change either number, and the
throughput depends on the rounds' times only through their mean, which is why the mean is used.

`--full-steps` makes each step of the search a whole round of the full workflows, as the first part of #845 does,
instead of the 3 minutes of running only what was red, which the conclusion assumed (the second part).
`--round-seconds` and `--step-seconds` set the round's and a step's seconds in place of the 513 and the 180 above, as
#907 measured them for each project (research/lot-search-steps-measured.md).

Run: python3 research/merge-lots-estimated.py [--lots 20000] [--seed 1] [--full-steps] [--round-seconds 513]
[--step-seconds 180]
"""

import argparse
import math
import random

ROUND_S = 513.0
STEP_S = 180.0
RATES = [("12-06 and 12-07", 0.073, 0.122), ("lowered", 0.05, 0.02), ("q 3%, r 2%", 0.03, 0.02), ("q 10%, r 2%", 0.10, 0.02)]
SIZES = [1, 2, 3, 4, 6, 8, 12, 16]


def simulate(most, q, r, lots, rng, full_steps, round_s=ROUND_S, step_s=STEP_S):
    """Works merged an hour, and runs of the full workflows a merge, over this many lots checked."""
    seconds, runs, merged = 0.0, 0, 0
    kept = 0  # works that stay from a lot that failed, which fail no more
    for _ in range(lots):
        fresh = most - kept
        reds = sum(1 for _ in range(fresh) if rng.random() < q)
        while True:
            seconds += round_s
            runs += 1
            if rng.random() >= r:
                break
        if reds == 0:
            merged += most
            kept = 0
            continue
        steps = math.ceil(math.log2(most)) if most > 1 else 0
        for _ in range(reds):
            if full_steps:
                seconds += steps * round_s
                runs += steps
            else:
                seconds += steps * step_s
        kept = most - reds
    return merged * 3600.0 / seconds, runs / merged


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--lots", type=int, default=20000)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--full-steps", action="store_true")
    parser.add_argument("--round-seconds", type=float, default=ROUND_S)
    parser.add_argument("--step-seconds", type=float, default=STEP_S)
    args = parser.parse_args()
    rng = random.Random(args.seed)
    print("| at most | " + " | ".join(name for name, _, _ in RATES) + " |")
    print("|---|" + "---|" * len(RATES))
    for most in SIZES:
        cells = []
        for _, q, r in RATES:
            per_hour, per_merge = simulate(
                most, q, r, args.lots, rng, args.full_steps, args.round_seconds, args.step_seconds
            )
            cells.append(f"{per_hour:.1f} / {per_merge:.2f}")
        print(f"| {most} | " + " | ".join(cells) + " |")


if __name__ == "__main__":
    main()
