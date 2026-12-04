# Why five tests of the build script and one of the backup are in groups

Item #645, kept to date by item #705. For whoever reads or changes the groups `work-build` and `backup-stops` of
`.config/nightly.toml`, and the pace of the counting test in `crates/carry/src/process.rs`.
Kept: until the two groups are gone; deleted then, git keeping it.
Written: 2026-12-02; the first finding below, 2026-12-04. Measured in the fast workflow (the owner's build machine, 32
processors; tests of one request run side by side), with a test instrumented by a commit that was then removed. These are
exploratory: no result was written down beforehand that would reject a proposal.

## What was found

- The five tests of the build script that chain several calls of it take 0.30 to 0.45 s each (run 47449273311), with
  the copy of main's build now one `cp` that clones: the take of a new work and the tests that check what it keeps took
  0.08 to 0.10 s. Before, a copy started `rsync` 3.5.2, which takes 44 to 46 ms a start whatever it copies, two sleeps of
  20 ms each by the process that waits for its child (measured 2 December 2026, run 47023476309; `strace -f` of one
  start), against 1.5 ms for `cp -a` of the same tree. The other `take` calls of a test take 20 to 36 ms and a `release`
  1 to 7 ms; there is no one part to take out. They are in the group `work-build`.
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
  processors; the sleep of the `ending` does not change with the cores, the programs started do. The
  numbers of the tests stay in the history of the work's runs, not here.
- Whether a test of the groups is under 0.2 s on its own, run alone: they were not run alone.
