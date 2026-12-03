# A lower crate split out of carry: the question, and how it is to be judged

Written on 3 December 2026, before anything was measured, for #658. That item measures the split with the measurement
`rust-build` (`measure/rust-build`, `ci/measure_rust_build.py`) and decides by the criterion below. This note holds
only what was known and decided before the measurement. #658 adds what it measured below the criterion, and changes
nothing above it.

## The question

A request of a fast check that names a test of `carry` compiles carry's test program again: about 63,000 lines of code
and tests. On 1 December 2026 a request that changed one test file of carry and named four of its tests cost 4.2 to 4.6
single-thread seconds, 3.6 to 4.0 of them compiling carry (`docs/fast-checks.md`, principle 1). The question is whether
taking the modules of carry that use no other module of it into a crate beneath it makes such a request cheaper,
without making the whole rebuild, or a request that changes the lower modules, dearer.

## What can be split, as read in the sources at b8c7bb80

Only 5 of carry's 32 top-level modules use no other module in their code. The largest set of modules whose code uses
nothing outside the set is 10 modules: `settings`, `cli`, `account`, `cost`, `keychain`, `programs`, `guard`, `session`,
`commit_lines` and `permissions`. Together they hold 2,931 lines of code and 4,023 lines of tests, of carry's 66,339
lines in all. The count was made by a script over the paths `crate::…`, with test files and `#[cfg(test)] mod tests`
blocks counted apart.

Some of their tests cannot go down with them, because they use modules above:

- the tests of `commit_lines` use `acts`, `git` and `host`;
- the tests of `permissions` use `acts`;
- some tests of `cli` use `acts` and `failure`;
- the tests of `agents` use `settings::tests::Uncached`, a test-only item that no other crate can see.

About 10 items of the set that are restricted to the crate are used above it and would have to become public.

## Numbers before, and numbers expected

| | Measured on 1 December 2026 | Expected after the split (worked out, not measured) |
|---|---|---|
| (i) A request changing an upper test file of carry | 4.2 to 4.6 s | about 0.4 s less, about 9 in a hundred: carry's test program loses about 7,000 of its lines |
| The whole rebuild after a change of the lowest crate | 16.9 s | the same, or 0.1 to 0.4 s more: the same lines are compiled, by one more crate and one more test program |
| (iii) A request changing the code of a lower module, naming upper tests | not measured | about the same: the lower crate and carry's test program are both compiled again |
| (iv) A request changing a lower test file, naming lower tests | not measured | much less: only the lower crate's test program is compiled |

Every request puts its one line on top of the file it changes. On top, the line moves every line below it, the most a
one-line change can cost. In (iii) that changes the lower crate's metadata, as a real change of its code does.

## The scenarios

Each is the text `rust-build` takes as its `arguments`. `ci/measure_rust_build_test.py` reads this block and checks that
the measurement reads each line as a request.

```arguments
(i): file=crates/carry/src/host/github/tests/fast.rs tests=host::github::tests::fast::the_stop_the_engine_gives_is_an_input_of_the_run_in_whole_seconds_rounded_up,host::github::tests::fast::a_stop_is_given_only_where_the_history_says_one_and_the_workflow_takes_one,host::github::tests::fast::the_tests_named_run_by_the_fast_workflow_and_each_is_said_with_its_result_and_time,host::github::tests::fast::a_failed_test_that_is_red_on_main_is_said_to_have_failed_there_too_and_no_other_is
(iii): file=crates/carry/src/settings.rs tests=host::github::tests::fast::the_stop_the_engine_gives_is_an_input_of_the_run_in_whole_seconds_rounded_up,host::github::tests::fast::a_stop_is_given_only_where_the_history_says_one_and_the_workflow_takes_one,host::github::tests::fast::the_tests_named_run_by_the_fast_workflow_and_each_is_said_with_its_result_and_time,host::github::tests::fast::a_failed_test_that_is_red_on_main_is_said_to_have_failed_there_too_and_no_other_is
(iv): file=crates/carry/src/programs/tests.rs tests=programs::tests::a_program_is_found_in_the_first_directory_that_holds_it_as_a_file_that_may_be_run,programs::tests::a_program_on_the_engines_path_is_started_by_its_path_and_said_by_its_name,programs::tests::a_child_is_given_of_the_engines_environment_only_what_is_kept
```

In (iii) and (iv) the file moves with the split. #658 adds `candidate_file=` with the file's path in the new crate. Each
request also measures the whole rebuild, so (ii) needs no scenario of its own.

## First, that the measurement can see a difference

Before the split is measured, #658 measures two commits that need no split:

- A commit that adds about 5,000 lines of code that nothing calls to carry's tests, measured with (i). Its candidate's
  `request-total` must rise by more than the twin's difference from the base.
- The base itself as the candidate, measured with (i). Its candidate's difference from the base must stay within the
  twin's.

## The criterion

Every number is read from the rows that `rust-build` writes first: the medians over 5 pairs (`pair` is `median`). The
noise is the twin's difference from the base (`twin-base`), and the change is the candidate's (`candidate-base`). The
split is kept only if all three hold:

1. In (i), `request-total` falls by at least 5 in a hundred of the base's median, and by more than the noise.
2. In each scenario, `whole-total` rises by at most 2 in a hundred of the base's median.
3. In (iii), `request-total` rises by no more than the noise, or 2 in a hundred of the base's median, whichever is
   more.

(iv) is reported and judges nothing. The split must also leave the tests as they were. `ci/fast_rust_tests.py --list`,
which reads the sources and builds nothing, must give the same test names on the base and on the split, with the moved
tests under the new crate's program. A trial split on a commit that is not merged is measured first. Where it holds, the
product-grade split is made and measured again, and the criterion must hold again.

## What #658 found and measured

Everything from here on was added by #658. Each number is a measurement of 3 December 2026 by `rust-build` on the build
machine, in single-thread seconds from the median rows, unless it is said to be worked out.

### The measurement can see a difference

Both runs measured scenario (i) against main at f306d670.

| Candidate | `request-total` of the base, the twin and the candidate | The noise (`twin-base`) | The change (`candidate-base`) |
|---|---|---|---|
| 5,003 lines in a module of carry's tests: 250 functions that nothing calls and 250 tests that the request does not name | 3.960, 3.967, 4.185 | 0.007 | 0.225 more |
| The base's own tree | 3.958, 3.968, 3.953 | 0.010 | 0.005 less |

Both conditions hold. The added lines show as 33 times the noise, 5.7 in a hundred of the base, all of it in
`request-compiling` (0.212) and `request-linking` (0.008). The base measured against itself stays within the noise. One
run took 795 and 810 seconds of its job.

### What the measurement's whole rebuild is

`whole-total` of the base was 10.64 and 10.65, not the 16.9 written above. `ci/whole_rebuild.py --lowest` changes the
member that the most members use, and counts a member whose tests alone use it. Worked out from the manifests by that
rule, the member is `third-party`: the tests of all 18 other crates use it and no library does, where 15 crates use
`decide`. So the whole rebuild that `rust-build` measures compiles and links every test program again and compiles no
library (`whole-library` 0.008, `whole-test` 7.41, `whole-links` 3.06). The 16.9 above is the whole rebuild after a
change of `decide`, which compiles the libraries too. Criterion 2 is judged on `whole-total` as it is written. What the
split costs the libraries, which `whole-total` cannot show, is worked out apart from the other rows.

### What is split

Read at acca0be1, which holds main at ba8124b5. Twelve of carry's 31 modules use no other module of carry in their
code, not ten: the ten named above, and `failure` and `returns`, which name modules above them only in their
documentation. Seven of the twelve use none at all, not five.

`commit_lines` is not moved. Every one of its tests needs the test repository of `git`, and some need `git::start` and
the host's `neutral`; they cannot go down, and a module is not parted from its tests for 179 lines.

The trial moves the other eleven into a crate `round` beneath carry, which carry uses and names again as its own
modules, so that no path in carry or in the binary changes: `account`, `cli`, `cost`, `failure`, `guard`, `keychain`,
`permissions`, `programs`, `returns`, `session` and `settings`. They are 3,938 lines of code and 6,126 lines of tests,
10,064 of the 71,983 lines of carry's sources, 14 in a hundred. `round` uses `decide`, `driver`, `engine`, `flow`,
`program`, `service`, `store` and `work`.

What the move needed:

- Nine items restricted to the crate became public: `cli::HOME`, `cli::GITHUB_LOGIN`, `cli::usage`, and the six
  functions of `programs`. The modules `cost` and `programs`, private in carry, are public modules of `round`.
- No test stayed behind: all 195 tests of the eleven modules moved with them. The tests of `cli` and `permissions` read
  the words beside the repository's flows through a helper of `acts`; `round` has the same helper of its own.
- Four tests of carry used what only the tests of moved modules hold. Two read the words beside the flows through
  `returns::tests::words`; they read them through the helper of `acts` now. One used the stand-in program
  `settings::tests::Uncached`; it uses Codex's program instead, which reports no cost either. One made its stream by a
  `Default` that the tests of `cli` give `cli::Stream`; it makes it of Claude's program itself.
- A test of the crate `flow` reads `settings.rs` by its path, and reads it in `round` now.
- The fixtures and the sample settings stay where they are, and the tests of `round` read them in carry's directory.

`ci/fast_rust_tests.py --list` gives the same 4,283 names at acca0be1 and on the trial; 195 of them are under `round`
where they were under `carry`.

### Expected of the trial, written before it was measured

Worked out from the calibration, where 1,000 lines cost a request 0.045, and from the base, where carry's 72,000 lines
cost 3.33 of compiling, 0.046 for each 1,000:

| | Expected |
|---|---|
| (i) `request-total` | 0.40 to 0.47 less, 10 to 12 in a hundred of 3.96 |
| `whole-total` | 0.1 to 0.3 more of 10.64: one more test program is started and linked, and the lines compiled are the same |
| (iii) `request-total` | within 0.1 of the base: `round`'s library is compiled besides, and carry's test program is 10,000 lines shorter |
| (iv) `request-total` | under 1, where the base compiles all of carry's test program |

### Measured on the trial

The trial is the commit 30fd556a, measured against main at 38fbdae3. One run measured each scenario; each took 761 to
768 seconds of its job.

| | Base | Candidate | The change (`candidate-base`) | The noise (`twin-base`) |
|---|---|---|---|---|
| (i) `request-total` | 3.975 | 3.593 | 0.382 less, 9.6 in a hundred | 0.004 |
| (i) `whole-total` | 10.772 | 10.940 | 0.168 more, 1.6 in a hundred | 0.023 |
| (iii) `request-total` | 3.791 | 3.351 | 0.440 less, 11.6 in a hundred | 0.020 |
| (iii) `whole-total` | 10.736 | 10.921 | 0.185 more, 1.7 in a hundred | 0.015 |
| (iv) `request-total` | 2.670 | 0.762 | 1.908 less, 71 in a hundred | 0.008 |
| (iv) `whole-total` | 10.765 | 10.957 | 0.192 more, 1.8 in a hundred | 0.019 |

All three conditions hold on the trial:

1. In (i), `request-total` falls by 9.6 in a hundred, where 5 are asked, and by 0.382, where the noise is 0.004. The
   fall is in `request-compiling` (3.344 to 2.968).
2. `whole-total` rises by 1.6, 1.7 and 1.8 in a hundred, where at most 2 are allowed. The rise is the link of one more
   test program (`whole-links` 0.140 to 0.159 more); the test code compiled costs 0.023 to 0.045 more.
3. In (iii), `request-total` does not rise: it falls by 0.440. A change of a lower module's code compiles `round`'s
   library and carry's test program, whose own sources did not change.

A request that changes a lower test file and names lower tests, (iv), compiles `round`'s test program alone: 0.352 of
compiling where the base's is 2.124.

Against what was expected: (i) fell a little less than the 0.40 to 0.47 worked out; `whole-total` rose within the 0.1
to 0.3 worked out, and stands 0.02 to 0.05 under the limit of condition 2; (iii) fell where about the same was
expected; (iv) is under 1.

What the split costs the libraries, which `whole-total` does not hold, is worked out and not measured. After a change
of `decide` the whole rebuild compiles `round`'s library besides, 3,938 lines, and carry's library is shorter by the
same lines. `round`'s whole test program, 10,064 lines, compiles in 0.352, so its library costs less than that, and at
the 0.03 for each 1,000 lines that `docs/fast-checks.md` gives a library, about 0.12, which carry's library saves
again. The whole rebuild after a change of `decide`, 16.9 when it was last measured, then rises by 0.2 to 0.3, under
2 in a hundred of it.

### Measured on the split as merged

The split as it is merged names the crate `carry_base`, not `round`, for its rule: each module of the carriers that,
with its tests, uses nothing of the carriers outside it. Beside the trial it makes the test modules of `settings` and
`returns` private again, removes `returns::tests::words`, keeps `cost` a private module as it was in carry, and writes
the six links of its documentation that named items of carry as plain names.

Each scenario was measured once on each of four commits, each run 695 to 761 seconds of its job. 5a68a0e8 was measured
against main at 6030a869. Main's #643 then added a test of the keychain that needs `rustix`, which `carry_base`'s tests
did not have, and the commit that gave it to them changed a manifest: d0e6abd9 was measured against main at 5c2ebcf9.
A review then had `cost` made private again, a change of code: b14e699f was measured against main at 5c2ebcf9. The
check before the merge then found that a test of carry's acts copies the design tree with `research` alone, where the
new entry names a document as its data; the test copies `docs` too now, a change of a test's code: b71e21a5 was
measured against main at 5c2ebcf9, and it is the commit the merge rests on.

| Commit, scenario | Base | Candidate | The change (`candidate-base`) | The noise (`twin-base`) |
|---|---|---|---|---|
| 5a68a0e8, (i) `request-total` | 3.988 | 3.607 | 0.381 less, 9.5 in a hundred | 0.006 |
| 5a68a0e8, (i) `whole-total` | 10.793 | 10.927 | 0.134 more, 1.2 in a hundred | 0.012 |
| 5a68a0e8, (iii) `request-total` | 3.802 | 3.344 | 0.458 less, 12.1 in a hundred | 0.011 |
| 5a68a0e8, (iii) `whole-total` | 10.751 | 10.872 | 0.122 more, 1.1 in a hundred | 0.004 |
| 5a68a0e8, (iv) `request-total` | 2.673 | 0.764 | 1.909 less, 71 in a hundred | 0.019 |
| 5a68a0e8, (iv) `whole-total` | 10.765 | 10.920 | 0.155 more, 1.4 in a hundred | 0.022 |
| d0e6abd9, (i) `request-total` | 3.971 | 3.609 | 0.362 less, 9.1 in a hundred | 0.001 |
| d0e6abd9, (i) `whole-total` | 10.812 | 10.952 | 0.139 more, 1.3 in a hundred | 0.020 |
| d0e6abd9, (iii) `request-total` | 3.815 | 3.346 | 0.469 less, 12.3 in a hundred | 0.012 |
| d0e6abd9, (iii) `whole-total` | 10.783 | 10.903 | 0.120 more, 1.1 in a hundred | 0.041 |
| d0e6abd9, (iv) `request-total` | 2.659 | 0.763 | 1.896 less, 71 in a hundred | 0.014 |
| d0e6abd9, (iv) `whole-total` | 10.792 | 10.950 | 0.158 more, 1.5 in a hundred | 0.015 |
| b14e699f, (i) `request-total` | 3.977 | 3.600 | 0.376 less, 9.5 in a hundred | 0.020 |
| b14e699f, (i) `whole-total` | 10.797 | 10.937 | 0.140 more, 1.3 in a hundred | 0.059 |
| b14e699f, (iii) `request-total` | 3.804 | 3.363 | 0.441 less, 11.6 in a hundred | 0.002 |
| b14e699f, (iii) `whole-total` | 10.808 | 10.916 | 0.108 more, 1.0 in a hundred | 0.069 |
| b14e699f, (iv) `request-total` | 2.659 | 0.764 | 1.895 less, 71 in a hundred | 0.003 |
| b14e699f, (iv) `whole-total` | 10.808 | 10.907 | 0.099 more, 0.9 in a hundred | 0.013 |
| b71e21a5, (i) `request-total` | 3.975 | 3.610 | 0.365 less, 9.2 in a hundred | 0.003 |
| b71e21a5, (i) `whole-total` | 10.812 | 10.956 | 0.144 more, 1.3 in a hundred | 0.034 |
| b71e21a5, (iii) `request-total` | 3.811 | 3.351 | 0.460 less, 12.1 in a hundred | 0.001 |
| b71e21a5, (iii) `whole-total` | 10.784 | 10.902 | 0.119 more, 1.1 in a hundred | 0.034 |
| b71e21a5, (iv) `request-total` | 2.674 | 0.767 | 1.907 less, 71 in a hundred | 0.003 |
| b71e21a5, (iv) `whole-total` | 10.848 | 10.962 | 0.115 more, 1.1 in a hundred | 0.042 |

All three conditions hold at each of the four commits. At b71e21a5:

1. In (i), `request-total` falls by 9.2 in a hundred, where 5 are asked, and by 0.365, where the noise is 0.003. The
   fall is in `request-compiling` (3.347 to 2.987).
2. `whole-total` rises by 1.1 to 1.3 in a hundred, where at most 2 are allowed. The rise is again the link of one more
   test program (`whole-links` 0.110 to 0.115 more). Over the four commits it rose 0.9 to 1.5 in a hundred, less
   than the trial's 1.6 to 1.8; what made it less was not looked for.
3. In (iii), `request-total` does not rise: it falls by 0.460.

The two tests that draw 400 returns each, named alone by the fast workflow at the first three commits, read 0.089 to 0.102
and 0.070 to 0.081 in seven readings each, under the 200 ms limit of a test new to the project.
