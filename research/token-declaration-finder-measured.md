# Token-level declaration finder: where the declaration check's time goes

Item #672 (work W672). Whom it serves: the owner, who chose option 3 of the question `check-time-of-the-module-test-on-the-merge`
(keep the 200 ms limit and find the test declarations on tokens), and the engineer who builds that finder. It is kept until
the finder is built and its time is measured again, and then it is deleted or rewritten with the new numbers.

Files, all in `research/`:

- `token-declaration-finder-measured.md` (this file);
- the probe `silent::probe_declaration_check_phases` in `crates/wf-agents/src/tests/silent.rs`. It is temporary: the commit
  that builds the finder removes it.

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
