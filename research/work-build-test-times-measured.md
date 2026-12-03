# Why the build script copies with one rsync, and why three tests of it and one of the backup are in groups

Item #645. For whoever reads or changes `copy_build` of `.github/work-build.sh`, the groups `work-build` and
`backup-stops` of `.config/nightly.toml`, and the pace of the counting test in `crates/carry/src/process.rs`.
Kept: until `copy_build` no longer starts `rsync` once, or the two groups are gone; deleted then, git keeping it.
Written: 2026-12-02. Measured in the fast workflow (the owner's build machine, 32 processors; tests of one request run
side by side), with a test instrumented by a commit that was then removed. These are exploratory: no result was written
down beforehand that would reject a proposal.

## What was found

- Every start of a local `rsync` 3.5.2 takes 44 to 46 ms, whatever it copies (a tiny tree, one file, an empty directory,
  with or without `LD_LIBRARY_PATH`), against 2 to 3 ms for `rsync --version`, 1.5 ms for `cp -a` of the same tree and
  1.4 ms for `git --version` (measured; run 47023476309). `strace -f` of one start shows two sleeps of 20 ms each,
  `clock_nanosleep` of 19.96 ms and 19.40 ms, by the process that waits with `wait4(..., WNOHANG)` for its child; the
  rest is the start. The time is sleep, not processor time.
- `copy_build` started `rsync` once for the tree and once for each of `deps` and `incremental` of each profile, three
  times for the build the tests make (the take of a new work was 163 ms, of which the three `rsync` took 45, 43 and
  45 ms; run 47023032796). It now starts it once, after the links are made; the same take, and the test that checks
  every file's link, copy and time (`a_new_work_starts_as_a_copy_of_mains_whole_build`), went from 0.233 s to 0.148 s
  and 0.151 s (runs 47022775485, 47025398450 and 47025844154). With the rules of the one `rsync` in the wrong order (the
  two `--exclude` of `deps` and `incremental` before `--include='*/'`) that test fails: `target/ci/deps/libdependency-1.d`
  is a link of main's file and not the work's own (run 47025972463).
- The three tests that chain several calls of the script stay over 0.2 s after that: `a_shared_file_written_into_...`
  0.335 s (its main has `deps` only, so a copy starts two `rsync`), `a_lint_job_is_given_...` 0.461 s and
  `a_work_caught_up_...` 0.387 s (their main has no `target/`, so a copy started one `rsync` before and starts one now)
  (run 47025398450). The other `take` calls of a test take 20 to 36 ms and a `release` 1 to 7 ms; there is no one part
  to take out. They are in the group `work-build`.
- The backup test `a_step_stopped_at_each_write_...` makes 20 passes of a new store with fifty items, a stopped step,
  three steps and a check of the copy: 0.291 s run alone (run 47025539347), of which `Store::open` was 34.9 ms and the
  fifty inserts 10.4 ms over the 20 passes. A template store copied for each pass would save at most the first, and the
  test would still be 0.25 s, so `env()` is left as it is, and the test is in the group `backup-stops`.
- The counting test `a_run_of_a_program_starts_the_programs_counted_and_no_more` took 0.273 s (run 47025398450), most of
  it the case that leaves a process, which waits the pace's whole `ending` out, 200 ms in the test, against 5 ms for
  every run the engine makes (a group whose last members ended with the program was gone within 0.4 ms at the most in
  699 ends). With the test's `ending` at 50 ms it took 0.105 s (run 47025844154).

## What was not measured

- The owner's line is measured on one core, a test at a time. These runs put several tests side by side on 32
  processors; the sleeps of `rsync` and of the `ending` do not change with the cores, the programs started do. The
  numbers of the tests stay in the history of the work's runs, not here.
- Whether a test of the groups is under 0.2 s on its own, run alone: they were not run alone.
