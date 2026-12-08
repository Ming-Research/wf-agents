# Token-level declaration finder: where the declaration check's time goes

Item #672 (work W672). Whom it serves: the owner, who chose option 3 of the question `check-time-of-the-module-test-on-the-merge`
(keep the 200 ms limit and find the test declarations on tokens), and the engineer who builds that finder. It is kept as the
record of the measurement the finder rests on: the question, the criterion written before the measurement, the phase
numbers and the finder's times. Its results are updated with each later measurement of the finder.

This file is the only file of the measurement. The probe that measured the phases (`silent::probe_declaration_check_phases`
and the timed probes of the finder) was in the code at 6ef7c7eaa and 449ac1402, and a9f7e4a74 removed it. The numbers below
were taken with the probe, so they describe the code of those commits; the code of the final commit is timed separately.

Each claim says how it is known: (measured) by the probe on the CI runner, (read) from the source, (counted) by a command on
the repository at the commit named.

## Question

The check is `silent::every_test_module_is_a_declared_test_path`, which calls `test_module_check` in
`crates/wf-agents/src/tests/silent.rs`. Its limit is 200 ms, given by `[ci]` in `wf-agents.toml`. The work's earlier check
runs went over 200 ms on three readings (read: the owner's question, check v1).

Two parts of the check decide whether a token-level finder can help:

- (a) what the finder still pays in any design: the three `git ls-files` calls that list the sources, reading the sources,
  the text prefilter `may_declare_test_module`, and lexing the candidate sources (the ones the prefilter passes);
- (b) what the finder removes: the syn parse and the syn visit of the candidate sources (`read_declarations`).

The question: does (a) leave room under 200 ms for a token walk, and is (b) most of the check's time?

Counted at this commit, before the probe: 653 Rust sources under `crates/`, 13.6 MB in all. A rough `grep` count gives 80
sources with the word `test` and a `mod name;`, which is what the prefilter passes. The probe gives the exact counts.

## Comparison

The probe runs the phases of `test_module_check` five times in one process (round 0 is the first, cold for the file cache).
Each phase is timed on its own with `Instant`. The phases:

1. the git listing of all crate sources (`tracked`, one `git ls-files`);
2. the rest of the listing: `declared_tests` and the two `tracked` calls that `test_module_check` makes after it;
3. reading every source (`text_of`);
4. the prefilter `may_declare_test_module` over every source;
5. lexing the candidate sources with proc-macro2 (`text.parse::<TokenStream>()`): the input a token finder must pay;
6. lexing every source: for scale only, not a design;
7. syn parsing the candidates (`parse_source`);
8. the current `read_declarations` over the candidates (syn parse and visit);
9. the whole `test_module_check`, run once per round.

The probe runs on the CI runner through `run_tests`, as two separate runs. Each run's JUnit time for the test is a second
reading of the same check.

## Rejection criterion, written before the measurement

Phases are medians over the five rounds of each run, and the two runs are shown side by side.

- Reject the token-level finder if phases 1 to 5 together come to 100 ms or more (median): a token walk and any syn fallback
  would then not fit under 200 ms with margin. Then report to the owner with the numbers, and do not build the finder.
- Reject it also if phase 7 is less than half of phase 9 (median): syn parsing would then not be most of the check, so a
  token finder that removes it would not move the number it is meant to move.
- Keep the design if neither holds. Then the token walk and the syn fallback are built, and their time is measured again
  with the same probe shape before the change is merged.

The 200 ms limit and the merge rule (decision `a-new-test-over-the-line-in-three-readings-fails-the-merge-check`) do not
change under either outcome.

## Results

Measured (measured) on 6ef7c7eaa by the probe, in two `run_tests` runs: 47505022474 and 47505025011. Each run gives five
rounds; round 0 is the first in the run. Medians over the five rounds, in milliseconds:

| phase | run 47505022474 | run 47505025011 |
|---|---|---|
| 1. git listing of all crate sources | 1.65 | 1.60 |
| 2. rest of the listing (declared paths, two `tracked` calls) | 3.93 | 3.83 |
| 3. reading the 653 sources | 7.05 | 7.16 |
| 4. text prefilter over the 653 sources | 14.34 | 14.67 |
| 5. lexing the 82 candidates (2,284,338 bytes) | 39.34 | 39.94 |
| 6. lexing all 653 sources (scale only) | 240.13 | 248.70 |
| 7. syn parse of the candidates | 138.15 | 148.90 |
| 8. `read_declarations` over the candidates | 163.21 | 181.52 |
| 9. whole `test_module_check` | 194.46 | 214.36 |

The whole check ran between 193 and 293 ms over the ten rounds, so one reading of it can sit over 200 ms.

Against the criterion above: phases 1 to 5 come to 66.3 ms and 67.2 ms, under 100 ms. Phase 7 is 0.71 and 0.69 of phase 9,
over one half. Neither rejection holds, so the token-level finder is built. Its lexing cost is the 39 to 40 ms of phase 5;
phase 6 shows what lexing every source would cost, so the finder lexes only the candidates.

The 82 candidates are the sources that pass `may_declare_test_module`. A grep count made before the probe gave 80
(counted, rough). The probe's count is the one used here.

## Finder results, after the finder was built

The finder reads each candidate from its tokens and parses only the top-level items that declare a module beside the word
`test`; `read_whole` is the old whole-file reader, kept as the reference for the tests. The module check stopped using it
as a fallback in 31dbd7cb0. The filter below is the one measured. It later became the top-level items that hold the word
`mod`, so that a `mod` in unread macro tokens is refused; the readings are of the earlier filter. The token reader is
`read_declarations` since 31dbd7cb0; the table below names it `read_by_items`, its name at the time of each run. Each run
below gives five rounds in one process. The requests of one return run at the same time on the runner, so the runs share
the runner.

Real-tree comparison (measured): on 449ac1402, run 47506221390, the 82 candidates give 0 read whole and 0 differing from
`read_whole`.

Times (measured), medians over five rounds, with the spread in brackets, in milliseconds:

| commit, run | what the commit breaks | `read_by_items` | `read_whole` | whole check |
|---|---|---|---|---|
| 449ac1402, 47506221390 | nothing | 131.5 [87.6 to 167.0] | 259.9 [181.6 to 341.8] | 151.5 [117.9 to 190.5] |
| 873904d83, 47506216497 | the word `test` is never named | 82.0 [81.6 to 84.4] | 169.8 [169.0 to 171.4] | 109.9 [107.0 to 116.8] |
| 2ed7fdd57, 47506219148 | every brace group ends a piece | 83.1 [83.1 to 84.9] | 170.0 [169.0 to 176.9] | 113.8 [112.5 to 115.5] |
| b9849fac2, 47506211454 | a test whole's inner attributes are not read | 80.4 [79.6 to 81.1] | 173.4 [169.7 to 175.7] | 116.1 [111.3 to 118.1] |

The three single-break runs agree within a few milliseconds. The unbroken run, 449ac1402, is higher and more spread out
than they are. The cause is not known (guess: the runner, since five requests ran together). It was not measured again.

The timed test `silent::every_test_module_is_a_declared_test_path`, on 1e7f9944b, took 0.130 s (run 47505864190), 0.123 s
(run 47505860574), 0.179 s in run 47506221390 and 0.124 s in run 47506216497.

Reading: the token reader costs about 80 ms and the whole-file reader about 170 ms, on the same runners. Lexing the
candidates is 39 to 40 ms of the 80 (phase 5 above). The rest is a guess, not measured: the token walks, which run in this
crate's unoptimised code (`profile.ci` keeps workspace crates at opt-level 0). The check's whole time is 110 to 115 ms on
the single-break runs.

## Final commit

The check as 63cec3c8a had it: the token reader, with the prefilter `may_declare_test_module` in front of it. Five readings of
`silent::every_test_module_is_a_declared_test_path` on 63cec3c8a, each one run on its own after the one before (not together
with another run), in milliseconds:

| run | reading |
|---|---|
| 47516467643 | 120 |
| 47516476554 | 118 |
| 47516471207 | 119 |
| 47516473764 | 136 |
| 47516478918 | 117 |

Median 119 ms, range 117 to 136 ms (measured). None is above the 200 ms limit.

The check as the final commit 08056918f has it. Since 63cec3c8a the guard's code (`crates/wf-agents/src/tests/silent.rs`)
changed in the branch's commits: 4260e4990 reads a macro's tokens for a `cfg` wider than the bound in the default check
too, and the token walk skips an attribute it does not read; the commits after it change comments and tests only. The
merge of main at 18e1783f4 changed no guard file except `wf-agents.toml`, which holds the two declared lines. Five readings
on d5e497fa4, each its own request run after the previous one had finished, in milliseconds. The guard files and the `[tests]` section of `wf-agents.toml` are the same at 08056918f (`git diff --quiet`); main's merges since changed other crates' sources and the `[ci]` lines of `wf-agents.toml`, which these readings do not cover:

| run | reading |
|---|---|
| 47574148320 | 122 |
| 47574192562 | 121 |
| 47574235559 | 123 |
| 47574288385 | 120 |
| 47574338345 | 125 |

Median 122 ms, range 120 to 125 ms (measured). None is above the 200 ms limit.

Not the same code: the merge check's readings of this test on 5453be959 (0.283 s, 0.207 s and 0.203 s) came from a commit
before the token reader (1e7f9944b), so they measure the whole-file reader, not the code above. That commit is an ancestor
of 1e7f9944b (checked by `git merge-base --is-ancestor`).

Readings on 62aed5264, the final commit of the work. Its Rust code is that of 1144874d3 (`git diff --quiet 1144874d3
HEAD -- crates` is empty; only two client comment lines changed after it). Five readings, each its own request run after
the previous one had finished, in milliseconds:

| run | reading |
|---|---|
| 47785408400 | 149 |
| 47785505660 | 147 |
| 47785605644 | 148 |
| 47785708943 | 151 |
| 47785813695 | 278 |

Median 149 ms. One reading, 278 ms, is above the 200 ms limit. The acceptance first asked that none of the five be above
200 ms, which this commit does not meet. The owner then chose the merge check's rule for this item (the owner's answer
to question time-reading-over-the-limit, option 1): a new test fails only when three readings in a row are over 200 ms.
The 278 ms reading is not followed by two more over the limit, so the rule is met. The reading of the same test in the
full run 47785206877 on 62aed5264 was 205 ms, and the reading in run 47778234503 on 1144874d3 was 156 ms. The cause of
the 278 ms reading is not known (guess: load on the runner; it was not measured again).
