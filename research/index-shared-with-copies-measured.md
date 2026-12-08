# What bringing up the index of a work's records costs while a copy of the work is held, before and after the index is kept in shared structures

For: the plan of W2-6b7 ("an index that a copy shares and a change copies only in part") and its reviews, who judge
whether keeping the index in structures a copy shares whole costs a work's history nothing while a copy is held, and
what it costs where the index is built anew.
Kept: until the index or the structures it is kept in change, git keeping it.

## Questions

1. Each round, ping, call or fork handed out holds a copy of the work, which shares the index kept with its records.
   How long does catching the work's tally up by one round take while such a copy is held, at 1,000, 10,000 and
   100,000 rounds, before and after the index is kept in shared structures? And with no copy held?
2. How long does building the index anew take at those sizes, before and after, and in which phase of the build does
   the time go? The plan expected at most 1.5 times as long after.
3. Of what catching up by one round costs while a copy is held, after the change, what is the index and what the
   rest?

## How it was read

The code that read the numbers is in `index-shared-with-copies-measured/`: `timing-before.patch` applies to
6f6ee0740 (before the change), `timing.patch` to 205fd23b9 (after it), `timing-split.patch` to 4352b7b09 (after it,
with the reading split for question 3) and `built-in-turn.patch` to b694b949f (both builds in one process). Each was run on a branch of its own, deleted after; none of it is in the code
that is kept.

- **The work measured** is built round by round as `research/work-copies-measured.md` builds it, in the proportions of
  the largest work of the owner's store: 6.5 entries of the records a round, a run of its own each round.
- **The build.** The patches build the crates `decide`, `driver` and `work` as the release profile does, optimised at
  level 3 with no debug assertions, in the fast CI's profile.
- **One more round.** The test catches the tally up with the work as the driver does at each change, after one more
  round: 7 rounds with no copy held, and 7 rounds each with a copy of the work made before it and held until after;
  each time is the median of the 7.
- **The index built anew** is timed on copies of the records that keep no index, 3 times at each size, with the time of
  each phase of the build added up across the 3 (`timing.patch` and `timing-before.patch` only).
- **The split.** With a copy held, the records' index alone is brought up first and timed, with the entries it copied,
  then the tally on the index brought up. The same is done with the copy made and let go before the round, so that
  nothing is shared.

## What was read, on 2026-12-07

### Question 1: one more round

Before, run 47937191983 of `ci.yml` on 6f6ee0740 with `timing-before.patch`'s first form, and run 47949181417; after,
run 47943820372 on 4352b7b09 and run 47949186290 on 205fd23b9. Medians in milliseconds.

| rounds (entries) | copy held, before | copy held, after | no copy, before | no copy, after |
|---|---|---|---|---|
| 1,000 (6,597) | 0.276, 0.341 | 0.115, 0.126 | 0.014 | 0.014 |
| 10,000 (65,097) | 3.925, 4.609 | 0.132, 0.141 | 0.015 | 0.018 |
| 100,000 (650,097) | 10.321, 29.575 | 0.105, 0.112 | 0.009 | 0.010 |

Before, the time with a copy held grows with the work, as each hand-out cloned the whole index; after, it does not.

### Question 2: the index built anew

The same commit read in different runs differs by up to 2.2 times, so each is given for three runs, and compared by
the median of the three. Before: runs 47937191983, 47948519484 and 47949181417. After: runs 47943820372, 47948562112
and 47949186290. Medians of 3 builds in milliseconds.

| entries | before, three runs | after, three runs | median before | median after | after over before |
|---|---|---|---|---|---|
| 6,597 | 0.810, 0.902, 1.121 | 1.024, 1.120, 0.990 | 0.902 | 1.024 | 1.14 |
| 65,097 | 10.904, 23.797, 17.416 | 24.833, 25.552, 26.143 | 17.416 | 25.552 | 1.47 |
| 650,097 | 62.076, 134.116, 161.518 | 88.728, 98.877, 91.391 | 134.116 | 91.391 | 0.68 |

The phases of a build at 65,097 entries, in milliseconds, of the last two runs of each:

| phase | before | after |
|---|---|---|
| the runs, and the latest place of every entry | 19.681, 11.482 | 19.742, 15.833 |
| the halts, and what each run asked and was given | 4.442, 4.307 | 2.829, 3.132 |
| the blocks' versions | 3.327, 1.453 | 4.165, 2.973 |
| what each cell keeps of its runs that finished | 13.377, 6.785 | 12.474, 12.455 |
| whether the records are in order | 2.271, 2.292 | 1.443, 1.682 |
| lettings go, questions and pauses | under 0.01 | under 0.01 |

The 2.3 times first read at 65,097 entries (10.9 against 24.8 milliseconds) was the fastest reading before against an
ordinary one after: the same code before read 23.8 and 17.4 milliseconds in two later runs. Readings from different runs
cannot tell a factor of 1.5, so the two builds were then read in turn in one process (below).

Building the shared lists by moving their entries, with a vector of no more than one chunk kept as the last chunk
(run 47949190380 on ae13fb4dd), read 1.207, 26.770 and 96.444 milliseconds: no change beyond the spread.

The test `the_kept_index_reads_as_one_built_anew_at_every_place_of_a_work`, which builds the index anew at every
place of a work with debug assertions and no optimisation, took 2.6 to 2.9 seconds before and 4.98 seconds after.

### Question 2 again: the two builds in turn, in one process

`built-in-turn.patch`, which applies to b694b949f, copies the build of the index as it was at 6f6ee0740 into the crate
`decide` beside the build kept in shared structures, and a test builds the index of the same records with each in turn,
9 times each, at each size, with each phase of each build, and, as the phase of the cells does, looks up the run and
what it did of each run that finished, in each index. Run 47955503305 of `ci.yml`. Milliseconds, the median and the
least of 9.

| entries | before | after | after over before, medians | after over before, least |
|---|---|---|---|---|
| 6,501 | 0.962 (0.827) | 1.409 (1.111) | 1.46 | 1.34 |
| 65,001 | 18.983 (6.697) | 23.382 (8.370) | 1.23 | 1.25 |
| 650,001 | 86.472 (85.070) | 110.054 (107.144) | 1.27 | 1.26 |

So the build after takes 1.23 to 1.46 times as long as before, within the 1.5 the plan expected. The phases at 650,001
entries, the median of 9 (before, after): the runs and the latest place 32.5, 39.6; the halts and what each run did
9.9, 13.8; the blocks 7.8, 8.7; what each cell keeps of its runs that finished 27.3, 32.0; whether the records are in
order 3.3, 3.0. Each phase takes a little longer; none takes most of the difference. The lookups of the cell phase are
not its cause: looking up the run and what it did of every run that finished takes 8.0 milliseconds before and 6.4 after
at 650,001 entries, and 0.95 and 0.85 at 65,001.

### Question 3: the split

Run 47943820372, after. Medians in milliseconds.

| rounds | copy held: index alone (entries copied) | copy held: tally after it | copy made and let go: index | copy made and let go: tally |
|---|---|---|---|---|
| 1,000 | 0.063 (174 to 291) | 0.049 | 0.029 | 0.048 |
| 10,000 | 0.026 (58 to 346) | 0.037 | 0.020 | 0.037 |
| 100,000 | 0.054 (158 to 335) | 0.054 | 0.026 | 0.056 |

With no copy held the two together take 0.010 to 0.018 milliseconds. Of the 0.10 to 0.13 milliseconds with a copy
held, the index's copies take 0.006 to 0.034, and about 0.06 to 0.08 is there as well where the copy is made and let go
before the round, with nothing shared. What in making the copy costs that is not found.
