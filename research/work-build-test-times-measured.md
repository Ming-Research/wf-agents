# Where the five slow tests before every merge spend their time

Item #645. For whoever shortens `workflows::work_build` of the carry crate and the backup test below, and their reviewers.
Kept: until those tests are under 200 ms or in a group of `.config/nightly.toml`; deleted then, git keeping it.
Written: 2026-12-02. Measured in the fast workflow (the owner's build machine, 32 processors, tests run side by side) on
the commit that is the parent of this work's change, with each test instrumented by a commit that was then removed.
These are exploratory: no result was written down beforehand that would reject a proposal.

## What was found

Times of the tests alone in one run (measured; run 47022775485):

| Test | Time |
|---|---|
| `workflows::work_build::a_new_work_starts_as_a_copy_of_mains_whole_build` | 0.233 s |
| `workflows::work_build::a_shared_file_written_into_after_mains_build_stops_the_next_copy_and_mains_build` | 0.410 s |
| `workflows::work_build::a_lint_job_is_given_the_commit_of_mains_its_change_is_measured_against` | 0.449 s |
| `workflows::work_build::a_work_caught_up_with_main_is_made_again_from_mains_build` | 0.379 s |
| `tests::a_step_stopped_at_each_write_and_a_call_failing_anywhere_come_to_one_whole_copy_uploaded_once` (backup) | 0.288 s |

The other six `work_build` tests take 0.014 to 0.091 s.

- Every start of a local `rsync` 3.5.2 takes 44 to 46 ms, whatever it copies (a tiny tree, one file, an empty directory,
  with or without `LD_LIBRARY_PATH`), against 2 to 3 ms for `rsync --version`, 1.5 ms for `cp -a` of the same tree and
  1.4 ms for `git --version` (measured; run 47023476309). `strace -f` of one start shows two sleeps of 20 ms each,
  `clock_nanosleep` of 19.96 ms and 19.40 ms, by the process that waits with `wait4(..., WNOHANG)` for its child; the
  other 4 ms is the start. The time is the sleep, not processor time.
- `copy_build` of `.github/work-build.sh` starts `rsync` once for the tree and once for each of `deps` and
  `incremental` of each profile, three times for the test's one profile. In `a_new_work_starts_as_a_copy_of_mains_whole_build`
  the one `take` of the work is 163 ms, of which the three `rsync` take 45, 43 and 45 ms (measured; run 47023032796).
  A copy of a directory with no `target/` starts one `rsync` (read from the script's loop, which then has no profile) and the slowest takes of the other tests take 59 to 106 ms (measured).
- The other `take` calls of a test take 20 to 36 ms each, of git's fetch (8 ms), the lock's process (3 ms) and the
  commands between them; a `release` takes 1 to 7 ms. (Their number of programs started was not counted.)
- Time of each test in calls of the script (measured, same run): `a_shared_file_...` 392 ms in all, of which the two
  copies 118 and 124 ms, the other eight calls 150 ms; `a_lint_job_...` 451 ms, of which three takes of 85, 59 and 106 ms;
  `a_work_caught_up_...` 373 ms, of which two copies 73 and 101 ms and four other takes 32 to 36 ms.
- The backup test makes 20 passes of a store with fifty items (four settings of the failing call, each stopped at every
  write until a step ends; the pass count is the instrumented run's): 367 ms in the instrumented run, of which a new store 70 ms (3.5 ms a pass), the stopped step
  115 ms (5.7 ms), the three steps that follow 122 ms (6 ms) and the checks of the copies 53 ms. No one part is large;
  the cost is the 20 passes; how many each setting of the failing call makes was not counted.

## What was not measured

- The owner's line is measured on one core, a test at a time. These runs put four tests side by side on 32 processors:
  the 20 ms sleeps do not change with the cores, the programs started do.
- The sixth test of the item's background, `a_run_of_a_program_starts_the_programs_counted_and_no_more`, is not on main:
  it is in `crates/carry/src/process.rs` of the branch of #639 and was not run.
