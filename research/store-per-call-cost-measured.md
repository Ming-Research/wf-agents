# What a call of the store costs apart from SQLite, and what building each query's text once changes

Whom it serves: whoever next changes what `crates/store/src/tables.rs` does at each `load`, `part` and `save`, and
whoever considers skipping the tables that hold no rows of a work (section "What the numbers say of skipping the empty
tables").
Kept until: the store no longer reads one query for each of its tables at each call (a change that skips tables or reads
them another way makes the numbers below stale); then deleted, git keeping it.

## The question and what would answer it

Before PR 699 (319d1f80e) a call of the store did not build query text; since it, each `load`, `part` and `save` builds
the text of the query of each of the 61 tables it reads (`Part::of`, 61 sites in `read`, counted with
`grep -c 'part.of(' crates/store/src/tables.rs` on 15edfaedf^). Item #948 gives the store's reads 19% and its writes 42%
dearer since PR 699, with the extra in Rust and none in SQLite (a claim of that item, not measured here).

Question 1: does building the text of each query once, at its first use and not at each call, lower the cost of a
call of `load` and of `save`?

- Comparison: the same tests on the commit the work began from (main at 1c2b41e88, whose `read` has 63 query sites,
  two more than the 61 above: PR 757 added the reads of `waited` and `lot_checks`) and on the last commit of the work,
  measured with the same measure on the same machine.
- Rejecting result: the cost of a call is not lower beyond the spread of the readings of each side. Then the cause is
  taken to be wrong: the change is taken back and the cost is measured again to find where it goes.

Question 2: what share of a call of `save` and of `load` of a small work (rows in about a fifth of the 61 tables) goes
to the queries of the tables that have no rows?

- Comparison: the last commit of the work against a commit never merged that does not run the queries of the tables
  with no rows, on a work that holds no row in a table that commit skips.
- Rule written before measuring: under 10% of the cost of a call, the pre-query that skips empty tables is not built,
  and the numbers are kept here. At 10% or more it is built on a commit never merged and measured on a work with few
  rows and on one with a row in every table (the fixtures of `crates/store/tests/all/store/everything.rs`); it is merged
  only if the first falls by at least 10% against the change and the second does not rise beyond the spread of the
  readings.

## The measure

The measure is the one the owner chose for this work (question `measure`, option 1): the user-space instructions of each
test, counted. The 14900K gives no counter (run 48911271639 below), so the measurement `test-instructions` that main has
since declared (PR 767, `research/test-instructions-measured.md`) is used: it counts on the NUC the instructions, in
millions, that each named test retires with the programs it starts, one piece for each test, in rounds, for the
candidate, the base (the commit the work began from) and the base's twin, and says for each piece the interval of the
candidate's ratio to the base. Its resolution is 1 in a hundred of the base's count. Each run below is 6 rounds.

The tests named, each of which makes no random choice and calls the store, are these ten, run as `run_tests` names them:
`store::round_trip::a_work_saved_after_each_thing_that_happens_loads_back_as_it_was_with_an_entry_of_every_kind`,
`store::incremental::a_work_saved_after_each_thing_that_happens_is_kept_as_one_saved_once_at_the_end`,
`store::incremental::two_works_are_kept_apart`, `store::round_trip::a_new_work_loads_with_nothing_kept_of_it`,
`store::parts::the_parts_of_a_work_read_by_places_make_up_the_work_read_whole`,
`store::diverged::a_work_lacking_the_entry_a_table_ends_with_is_refused_for_every_table`,
`tests::saving_the_next_call_reads_as_much_of_a_work_of_ten_thousand_entries_as_of_one_of_ten`,
`driver::stops::the_history_with_no_stop_ends_the_same_checked_after_every_call_or_not`,
`driver::going::what_a_round_has_come_to_is_let_go_of_once_the_round_has_ended` and
`driver::following::a_follow_a_clear_and_an_unfollow_are_the_same_after_the_driver_opens_again`.

How each question is read: for question 1, a test's count is lower where the interval of its candidate-to-base ratio
lies below 1 and outside the twin's interval; the change is rejected if no test of the ten is lower, and a test whose
count is higher is reported, as what could get slower. For question 2, the base of a measurement is always the commit
the work began from, so the commits that skip or run the queries of the empty tables are measured as candidates too,
and the share of a call is the difference of the two probes' counts over the change's count, in the tests that call the
store most.

## What is known on 2026-12-11

- A test that fails before the change and passes after it: `tests::the_text_of_a_tables_query_is_built_once_and_not_at_each_call`
  counts the texts built (a `cfg(test)` counter) over five more rounds of `load`, `part` and `save`. On 15edfaedf, which
  holds the test and the building at each call, it found 915 builds (run 48911171507); on 71b83df24 it found none (run
  48911168194). 915 is 5 rounds of 183, which is 61 tables for each of the three parts.
- The probe of #948 does not count on the 14900K: on a never-merged commit that is 71b83df24 with the probe patch on
  it (48977a531), one test printed `probe instructions 0 refused=true` with `kinds [0, -1]` (run 48911271639), as in the
  records of #948.
- Three commits were measured on the NUC against the base 1c2b41e88, each as the candidate of one run of
  `test-instructions`:
  - the change, 091bb69f2 (the code of the change; run 48939644723);
  - 8fdef5ada, never merged: one statement asks which tables hold a row of the work, and only their queries run (run
    48942336681; its fast run 48940931153 passed the ten tests);
  - c664c9376, never merged: the same statement runs, and every table's query runs all the same (run 48943212212; its
    fast run 48940933481).

  The twin of every piece held 1 in each run (its interval within -0.02 to +0.05 parts in a hundred of 1, at its widest in
  the test of ten thousand entries).

Counts in millions of instructions, the median of 6 rounds. "Step 1" is the change, "skip" is 8fdef5ada, "all" is
c664c9376; the last column is (all - skip) over step 1.

| test | base | step 1 | skip | all | step 1 over base | skip over step 1 | all over step 1 | queries of the empty tables |
|---|---|---|---|---|---|---|---|---|
| `driver::stops::the_history_with_no_stop_ends_the_same_checked_after_every_call_or_not` | 3107.5 | 2973.2 | 2683.5 | 3123.9 | -4.32% | -9.7% | +5.1% | 14.8% |
| `store::incremental::a_work_saved_after_each_thing_that_happens_is_kept_as_one_saved_once_at_the_end` | 980.0 | 954.7 | 913.9 | 1079.7 | -2.59% | -4.3% | +13.1% | 17.4% |
| `store::round_trip::a_work_saved_after_each_thing_that_happens_loads_back_as_it_was_with_an_entry_of_every_kind` | 904.6 | 877.7 | 842.4 | 1010.2 | -2.98% | -4.0% | +15.1% | 19.1% |
| `store::diverged::a_work_lacking_the_entry_a_table_ends_with_is_refused_for_every_table` | 679.3 | 662.8 | 660.4 | 670.0 | -2.44% | -0.4% | +1.1% | 1.4% |
| `tests::saving_the_next_call_reads_as_much_of_a_work_of_ten_thousand_entries_as_of_one_of_ten` | 552.3 | 549.0 | 531.5 | 554.6 | -0.59% | -3.2% | +1.0% | 4.2% |
| `driver::following::a_follow_a_clear_and_an_unfollow_are_the_same_after_the_driver_opens_again` | 355.0 | 347.7 | 308.8 | 367.1 | -2.05% | -11.2% | +5.6% | 16.8% |
| `driver::going::what_a_round_has_come_to_is_let_go_of_once_the_round_has_ended` | 173.4 | 167.3 | 153.7 | 176.2 | -3.48% | -8.1% | +5.3% | 13.4% |
| `store::incremental::two_works_are_kept_apart` | 131.2 | 129.7 | 122.7 | 132.8 | -1.13% | -5.4% | +2.4% | 7.8% |
| `store::parts::the_parts_of_a_work_read_by_places_make_up_the_work_read_whole` | 92.1 | 79.8 | 78.3 | 86.1 | -13.42% | -1.9% | +8.0% | 9.9% |
| `store::round_trip::a_new_work_loads_with_nothing_kept_of_it` | 43.9 | 43.4 | 34.8 | 46.1 | -1.17% | -19.8% | +6.4% | 26.2% |

## What the numbers answer

Question 1: building each query's text once lowers the cost of a call. All ten tests are lower than the base, each with
its interval of the candidate-to-base ratio below 1 and outside the twin's: from -0.59% (the test of ten thousand
entries, interval -0.61 to -0.47) to -13.42% (the parts test, interval -13.43 to -13.42). None is higher, so nothing
measured got slower. The change is kept. In the driver tests that stop at each call it takes off 134.3 million
instructions of 3107.5 in `the_history_with_no_stop_ends_the_same_checked_after_every_call_or_not` (interval -4.33 to
-4.31), 7.3 of 355.0 in the follow test and 6.0 of 173.4 in the test of a round let go of. The 8.7 G of instructions that
#948 gives for all the driver tests that stop at each call was not counted again here.

Question 2: the queries of the tables that hold no row of the work are 10% or more of the cost of the test in six of
the ten (the table's last column: 13.4% to 26.2%), under 10% in four (1.4% to 9.9%). The tests that call the store most
(`stops`, `following`, `going`, `incremental`, `round_trip`, a new work) are among the six. So by the rule above the
pre-query was built, on 8fdef5ada and c664c9376, and measured.

The merge rule was not met, so the pre-query is not merged:

- A work with few rows falls by at least 10% against step 1 in two of the ten tests (a new work, -19.8%, and
  `following`, -11.2%); in the others it falls by -0.4% to -9.7%. The tests count whole tests, so what is not the
  store's dilutes the figure.
- A work with a row in every table does not stay within the spread: with the pre-query run and nothing skipped (the
  "all" column) every one of the ten is higher than step 1, by +1.0% to +15.1%, where the twins' intervals are 0.07 parts
  in a hundred wide at most. The statement runs at each call whatever it finds, so a work that has a row in every table
  pays it and saves nothing. This was measured on the works the ten tests build, which are not full works; that a full
  work pays the same absolute cost is an inference from the statement running whatever it finds.

## What the numbers say of skipping the empty tables

Whoever reconsiders the pre-query has these figures, and the real works' fill, which the rule above did not use:

- On a work with no row at all (the test of a new work) the pre-query costs 2.76 million instructions (all - step 1) and
  skipping saves 11.36 million (all - skip): the pre-query is 24% of what it saves there, about the cost of 15 of the
  61 tables' queries. A work with rows in more than about 46 of the 61 tables (15 or fewer empty) would pay the
  pre-query more than it saves: worked out from this one test, an inference, not measured on works of other fills.
- The real works of the engine's store hold rows in 32 to 42 of the 61 tables (a count of each table's rows by work, on
  2026-12-11, of works 494, 526, 796, 845, 948, 953, 975, 976 and 1000: 36, 41, 37, 42, 36, 35, 35, 32 and 32 tables;
  `read` reads 63 tables since PR 757, and the query tool gave neither `remarks` nor `item_talk`, so the 61 are the
  other tables). That is 19 to 29
  empty tables a call, so by the inference above the pre-query would save the queries of 4 to 14 tables net on a real
  work. Not measured on those works.
