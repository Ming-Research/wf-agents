# What closing a work's records did to the tests' time, and what is left

For: whoever builds the rest of the work on the branch's test times (arch-test-times: the driver piece, part 2 and
part 4), and its reviewers.
Kept: while the debug-only checks of `decide` and `work` stand as measured here; deleted when they change, git keeping
it.
Written: 2026-12-08. These are measurements of that day, made to judge part 3 of arch-test-times (a work's records
closed to changes in place, so that the debug check of the kept index runs after a catch-up only) by the rule its plan
wrote down before the runs, and to take the first steps of finding what else makes the tests slower than at the merge
base.

## How it was measured

Seven commits, each run by the fast workflow (`fast.yml`) on the 14900K runner, which builds only the test programs
that hold the tests named and runs only those, in the CI profile (`decide` and the other crates of the workspace with
debug assertions, dependencies optimised):

| Name | Commit | What it is |
|---|---|---|
| B0 | d7dae1e31 | the merge base of `architect-in-the-flow` and main |
| H | 80a324650 | `architect-in-the-flow` just before part 3b merged (part 3a in it changes no behaviour) |
| H' | 80a324650 | H again, run a second time in each round: the noise |
| H1 | 57bf868f9 (branch `tt3c-h1`) | H with the debug check of the kept index (`brought_up`) off |
| HD | 236fb9b56 (branch `tt3c-hd`) | H1 with every other debug-only check the branch added off |
| HDC | c900c6f4d (branch `tt3c-hdc`) | HD with the counting of every list read (`counted`, `decide/src/list.rs`) doing nothing |
| P3 | 1e170f1ed | `architect-in-the-flow` with part 3 merged: H and part 3b, and nothing else |

The measurement commits are on branches of their own and are never merged. HD turns off, beside `brought_up`'s, 19
checks: 11 debug blocks, in `decide/src/questions.rs` (1), `decide/src/view.rs` (6, with the function only they use),
`decide/src/walk.rs` (3) and `work/src/lib.rs` (`tick`), and 8 `debug_assert!`s, in `decide/src/index.rs` (4),
`driver/src/history.rs`, `driver/src/outage.rs`, `store/src/tables.rs` and `work/src/keyed.rs`. The one the merge base
has too (`driver/src/judged.rs`) stays. P3 keeps all 19, and `brought_up`'s check after a catch-up.

Each run named the same 16 tests that main has and the branch did not change (`records-closed-test-time-measured/named.txt`:
driver, engine, service, context and web tests), the 4 tests of `test_support` that read no records as the load gauge
(`control.txt`), and, on every commit but B0, which lacks them, 2 driver tests the branch added (`new.txt`). Five
rounds, each running the seven commits one after another in another order (`measure.sh`), 35 runs from 03:55 to 04:53
UTC, every test passing in every run: runs 47982477503 to 47989636540 of `fast.yml`, each with its commit and round in
`runs.txt`. The runner was shared with the engine's own CI throughout.

What is read (`analyse.py`, from `times.tsv`, which holds every test's time in every run): a test's time is divided by
its run's load gauge; the comparison X/Y in a round is the geometric mean over the 16 tests of each test's ratio, and
over the rounds its median is given. The noise is H'/H in each round (H' is named `Ht` in the files). **The rule** (the plan's, written before the
runs): X equals Y where X/Y lies within the range H'/H takes over the five rounds in at least four of them.
`analysis.txt` is the whole output.

## What was found

The noise is wide: H'/H was 1.447, 0.988, 0.646, 1.030 and 1.415, so the rule's range is 0.646 to 1.447 (read
symmetrically, 0.646 to 1.548). A difference under about 45 % cannot be told from the noise in five rounds.

| X/Y | Rounds | Median (raw) | Within the noise | What it shows |
|---|---|---|---|---|
| H/B0 | 5.32 5.85 4.67 2.64 2.70 | 4.67 (4.01) | 0/5 | before part 3 the tests took about four times as long as at the merge base |
| H1/H | 1.10 0.28 0.36 0.32 0.31 | 0.32 (0.46) | 1/5 | the debug check of the kept index was about two thirds of H's time |
| P3/H | 0.39 0.29 0.26 0.45 0.46 | 0.39 (0.45) | 0/5 | part 3 took 54 to 74 % off; the plan expected 30 to 45 % off |
| P3/H1 | 0.35 1.05 0.73 1.39 1.46 | 1.05 (0.93) | 3/5 (symmetric 4/5) | part 3 is near the floor of turning that check off, but by the rule as written it is not shown equal |
| P3/B0 | 2.06 1.69 1.23 1.18 1.23 | 1.23 (1.30) | 3/5 | after part 3 the tests are not shown back at the merge base |
| HD/B0 | 1.14 1.08 0.72 0.99 1.08 | 1.08 (0.88) | 5/5 | with no debug-only check, the tests are not told apart from the merge base at this noise, as a net |
| P3/HD | 1.81 1.57 1.71 1.20 1.14 | 1.57 (1.56) | 2/5 | the 19 checks and `brought_up`'s after a catch-up, which part 3 left, cost about half again: above 1 in all five rounds |
| HD/H1 | 0.20 0.67 0.43 1.16 1.28 | 0.67 (0.62) | 3/5 | the same checks against H1 |
| HDC/HD | 0.89 0.64 1.05 0.87 1.45 | 0.89 (0.99) | 4/5 | the counting of every list read costs nothing that can be seen |
| HDC/B0 | 1.01 0.69 0.76 0.86 1.56 | 0.86 (0.82) | 4/5 | |

- P3/H1's two rounds outside the range: in round 1 H1's own run read 1.10 against H, where its other four rounds read
  0.28 to 0.36, and in round 5 P3/H1 is 1.456 against the range's top of 1.447.
- By group (the median over rounds of a group's geometric mean), HD/B0 is driver 1.44, engine 0.60, service 1.15,
  context 0.93 and web 1.16. The driver's four tests read 1.44, 1.15, 0.93, 1.54 and 1.71 normalised (raw median 1.11),
  three of five within the noise of all 16 tests. The noise of four tests is wider than that of sixteen, so the driver's
  remainder is neither shown nor ruled out at this resolution. Per test, the driver tests' raw medians at HD and B0 are
  0.046 and 0.038, 0.113 and 0.120, 0.108 and 0.124, 0.150 and 0.142 s.
- P3/H, by group: driver 0.30, engine 0.41, service 0.42, context 0.38, web 0.31.
- The two new driver tests took a median of 0.227 and 0.276 s at H and 0.095 and 0.128 s at P3; at HD, 0.099 and 0.100 s.
- The load gauge read 0.231 to 0.444 s a run; its largest readings (H1 rounds 4 and 5, HDC round 2) are where that
  run's normalised ratios stand apart from the raw ones.

## What follows, by the plan

- **The driver piece.** HD is within the noise of B0 in all five rounds, and HDC/HD shows no cost of the counting, so
  none of the driver's own work is shown, as a net. HD/B0 is a net figure: the merge base builds the whole index at
  every reading, which HD keeps, and the engine group reads 0.60, so work the branch added to the driver may be hidden
  by what it saved, not absent. That the checks part 3 left cost does hold: P3/HD is above 1 in all five rounds. The
  plan's next step is to look at each of the 19 checks, and at `brought_up`'s after a catch-up, as `brought_up`'s was
  looked at, and make it needless or cheap. A check that can be made neither goes to the owner with its cost before it
  is dropped or limited. Which of them costs is not measured here. Timing each alone would take about 20 commits of
  five rounds on the shared machine, most of them below the noise; the work each does can instead be counted exactly
  in one run (the whole index builds and the copies of the records each makes, for each named test), and only the few
  that dominate timed, grouped. HD/H1 by group (context 0.42, engine 0.56, driver 0.69) points to the readings through
  the index that the checks in `view.rs`, `walk.rs` and `questions.rs` hold to a copy of the records, but this is not
  measured check by check.
- **Part 2** (the tests slow by their own work) waits for the driver piece, since the remaining checks still make
  every test slower. Its tests are read again on the commit that piece ends at.
- **Part 4** (two full runs and the check of the sum of the tests main has against the machine's history) comes after
  part 2. A fast run on a quieter machine, or more rounds, would narrow the noise; a difference under 45 % is not
  resolved by these five.
