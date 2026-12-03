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
