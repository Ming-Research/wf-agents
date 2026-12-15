# Where the time of the driver tests' check after each call goes, measured on 2026-12-14

Whom it serves: whoever changes `check` of the driver tests' fixture (`crates/driver/tests/all/support/mod.rs`) or its
calls, and the item that narrows it. It is kept until that check is changed by another rule, and then replaced.

## The question and what would answer it

How much of an ordinary driver test is the fixture's check after each call, and in which of its steps? The check is
worth narrowing if it is more than a fifth of the tests' time. A step is worth narrowing if it is more than a tenth of
the check.

## What was measured

A probe (a commit on the work's branch, reverted at once) timed each step of `check` with `Instant`, and the test's
whole life, and failed each test with the sums. One run of the fast workflow (run 49479472984, commit 2f82055e30) of 16
tests of 14 files, the largest of each size. Of them, per test, ms (a step's name is its place in `check`):

| test | whole | check | load of every work | decide per work for the pause count | decisions and main dependencies | attention again | the driver's own calls |
| --- | --- | --- | --- | --- | --- | --- | --- |
| adding::items_and_their_works_are_numbered | 59.6 | 17.9 | 6.9 | 2.2 | 1.8 | 3.1 | none called |
| scheduling::no_more_rounds_of_agents_go_on | 91.6 | 28.5 | 13.8 | 4.3 | 4.7 | 5.6 | 8.2 |
| lots::the_works_that_have_wanted_the_turn | 179.1 | 90.2 | 33.2 | 9.8 | 12.5 | 9.4 | 19.3 |
| batches::pause_all_writes_one_batch | 220.2 | 115.8 | 44.5 | 13.1 | 15.0 | 12.4 | 20.0 |
| judged::a_round_is_judged_by_the_rounds | 184.6 | 91.2 | 35.2 | 10.8 | 11.5 | 12.9 | 32.8 |
| stops::the_history_with_no_stop_ends_the_same | 714.3 | 477.6 | 175.3 | 57.2 | 64.9 | 42.2 | 97.9 |

Over the 16 tests the check was 30% to 67% of a test (30% at 3 works, 50% to 53% at 12 to 15, 67% in the stops
history), and of the check the load of every work was 37% to 39%, the decide per work for the pause count 11% to 12%,
the decisions and main dependencies 13% to 14%, and the attention worked out again 9% to 17%. The reading of each work
before an event (`before`) was 2 to 8 ms of a test, and the check's reading of every work grows with the number of
works, one reading of each at every call. Each call of the store that the driver makes and the harness's setting up
are the rest.

## What was concluded

- The check is the largest part of an ordinary driver test, and its load of every work and the two passes of deciding
  every work are two thirds of it.
- The decisions for the main dependencies call `Driver::view`, which works out what holds every work at once for each
  work: one such work-out for each work, where the check works it out once for the others.

## What will be measured after the change, stated before it is made

Question: does narrowing the fixture's check take the tests' work down by a fifth? Comparison: the measurement
`test-instructions` (instructions retired in user space, as the fast check runs each test) of the same 14 files' 16
tests, once on the base commit f0413a278d and once on the change; the sum of the 16 is compared. The instructions are
used because the tests run on files in memory, so their time is almost all processor work, and a count is steady where
the time of one test swings between runs. The tests (named as `run_tests` names them):

- driver::adding::items_and_their_works_are_numbered_from_one_in_the_order_they_are_added
- driver::scheduling::no_more_rounds_of_agents_go_on_than_there_are_slots_and_the_others_wait_for_one
- driver::scheduling::a_work_is_added_paused_and_begins_once_the_owner_lets_it_on
- driver::happened::a_work_that_reaches_a_limit_tells_the_architect_once
- driver::lots::the_works_that_have_wanted_the_turn_longest_take_it_as_one_lot
- driver::lots::a_work_paused_as_its_check_passed_stops_the_lots_merge_and_the_others_are_checked_again_without_it
- driver::dependencies::an_item_waits_before_its_first_cell_until_the_one_it_depends_on_merges_and_starts_in_that_very_call
- driver::roots::a_cancelled_root_still_makes_a_second_root_refused
- driver::outage::the_first_round_that_meets_the_outside_down_holds_every_works_next_round_and_pauses_none
- driver::changing::a_cancel_asked_while_the_merge_round_is_under_way_is_refused_and_the_merge_then_counts
- driver::batches::pause_all_writes_one_batch_and_a_pause_of_each_work_going_on_and_leaves_the_others_as_they_are
- driver::judged::a_round_is_judged_by_the_rounds_that_had_ended_as_it_began_and_going_past_its_lines_stops_nothing
- driver::moving_on::with_the_switch_off_the_same_history_moves_nothing
- driver::versions::a_usage_limit_met_by_a_work_that_ended_on_an_earlier_version_still_stands
- driver::stops::the_history_with_no_stop_ends_the_same_checked_after_every_call_or_not
- driver::turn::two_works_take_the_turn_alike_whichever_call_of_the_store_stops_the_driver

Rejection criterion: the change is not kept as a speed-up if the sum of the 16 is not at least 20% lower. The tests'
JUnit times in the same runs are reported beside it and decide nothing.

## After the change

The measurement `test-instructions` of the 16 tests, as a work's candidate against its base, 6 rounds on the NUC (the
fast workflow's runs 49481995763, candidate commit c25d119f03, base f4566e0a1f). Every one of the 16 is lower, and the
twin of the base (the same commit again) is within 0.03% of the base in every test. Medians, in millions of
instructions:

| test | base | candidate | change |
| --- | --- | --- | --- |
| adding::items_and_their_works_are_numbered_from_one_in_the_order_they_are_added | 157.4 | 153.0 | -2.8% |
| scheduling::no_more_rounds_of_agents_go_on_than_there_are_slots_and_the_others_wait_for_one | 203.5 | 180.6 | -11.2% |
| scheduling::a_work_is_added_paused_and_begins_once_the_owner_lets_it_on | 153.2 | 145.8 | -4.8% |
| happened::a_work_that_reaches_a_limit_tells_the_architect_once | 158.6 | 148.6 | -6.3% |
| lots::the_works_that_have_wanted_the_turn_longest_take_it_as_one_lot | 338.8 | 268.5 | -20.7% |
| lots::a_work_paused_as_its_check_passed_stops_the_lots_merge_and_the_others_are_checked_again_without_it | 289.2 | 234.7 | -18.9% |
| dependencies::an_item_waits_before_its_first_cell_until_the_one_it_depends_on_merges_and_starts_in_that_very_call | 205.0 | 183.0 | -10.7% |
| roots::a_cancelled_root_still_makes_a_second_root_refused | 150.1 | 148.8 | -0.9% |
| outage::the_first_round_that_meets_the_outside_down_holds_every_works_next_round_and_pauses_none | 874.2 | 761.0 | -12.9% |
| changing::a_cancel_asked_while_the_merge_round_is_under_way_is_refused_and_the_merge_then_counts | 240.0 | 225.1 | -6.2% |
| batches::pause_all_writes_one_batch_and_a_pause_of_each_work_going_on_and_leaves_the_others_as_they_are | 429.0 | 336.4 | -21.6% |
| judged::a_round_is_judged_by_the_rounds_that_had_ended_as_it_began_and_going_past_its_lines_stops_nothing | 343.9 | 268.2 | -22.0% |
| moving_on::with_the_switch_off_the_same_history_moves_nothing | 241.6 | 198.1 | -18.0% |
| versions::a_usage_limit_met_by_a_work_that_ended_on_an_earlier_version_still_stands | 287.3 | 248.3 | -13.5% |
| stops::the_history_with_no_stop_ends_the_same_checked_after_every_call_or_not | 2897.6 | 1931.4 | -33.3% |
| turn::two_works_take_the_turn_alike_whichever_call_of_the_store_stops_the_driver | 3012.3 | 2875.7 | -4.5% |
| sum | 9981.7 | 8307.3 | -16.8% |

The criterion written above, a sum at least 20% lower, is not met: 16.8%. Two things hold in the numbers. Every test pays
a part no check reaches (the test program's start, the harness set up, one item added): the least test (`roots`) takes
150.1 million, an upper bound of that part. With that count taken out of every test in both sums, an upper bound of what
is taken out, the change is 22.1% lower; the figure of the reachable part lies between 16.8% and 22.1%. And the sum is
two tests that are 59% of it, whose own changes are 33.3% and 4.5%: the turn test checks no call of the plays that cut
the store (`h.checking` is off in them), and its time is the driver's own opening and the harness's reading of each work
at each reopen, which the change does not touch.

## What the criterion decided, and what was kept

The criterion written before the measurement, a sum of the 16 at least 20% lower, was not met: 16.8% for the whole
change. Which part gave what was measured with the same measurement on a commit with the revision map and the
end-of-test check left out (everything else as it is; the fast workflow's run 49484007853, base 2254284a05, 6 rounds,
all 16 lower, the twins within 0.02%): the sum is 9986.6 -> 9031.5 million instructions, 9.6% lower. So the steps that
keep every protection (each decision worked out once, the pause count taken from the records only of a work with a batch
pause, the work read before an event only where the store may stop it) gave 955 of the 1674 million fewer instructions,
and the revision map with the end-of-test check the other 719 million, 43% of the fall. Its price is that a wrong row
written to another work shows when the test ends, not at the call that wrote it.

The criterion was not changed after the numbers were known. What of the change stays was put to the owner as a choice
(keep both parts, keep only the part that loses nothing, or go on to 20% by checking less of the cached state); the
work went on by the recommendation, to keep both parts.
