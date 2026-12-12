# Where PR 699 made the tests that were there before it slower

For: the work of item #948, which finds and fixes the parts of PR 699 (319d1f80e) that made the tests already on main
retire more instructions, the works of the three items split from it (the flows the test harnesses compile, the store's
cost per call, the scans of the sources), and their reviewers.
Kept: until the fixes of #948 and of the three items split from it are merged and measured; deleted then, git keeping
it.
Written: 2026-12-11.

## The data

`tests-slower-since-pr699/grown.tsv` is the project architect's measurement of 2026-12-08: each test of the 5,186 that
main before PR 699 (8c1fbef11) and the merged head (394b39c29) both have, and whose count grew. Columns: the growth,
the instructions on main, a second reading of main, the instructions at the head, and the test's name (test program,
then the name nextest gives it). It holds 3,231 tests; the growth sums to 74.6 G, from 358.2 G to 433.3 G. Over all
5,186 tests the item gives 580.6 G before and 634.6 G after: the tests not listed got faster by about 20.6 G in all.
The two readings of main differ by 0.95 G over the listed tests (0.27%), and only one test by more than 5% and 20 M:
`carry host::github::app::tests::no_call_is_made_without_the_installations_token_and_why_is_said` (345 M and 457 M).
That test makes a 2048-bit RSA key with `openssl genrsa` in each run (`crates/carry/src/host/github/app/tests/
stand_in.rs`), and the search for primes is random; PR 699 changed nothing on its path (`git diff --stat 319d1f80e^
319d1f80e -- crates/carry/src/host/github/app crates/carry/src/host/github/app.rs` is empty). Its +203% is not PR 699's.

## How the data was counted, and how the fixes are measured

`tests-slower-since-pr699/probe.patch` is the probe the data was counted with (commit 2381798be, never merged), made
here to report through `run_tests`. It sets a global allocator in `decide`, so every test program that links `decide`
opens, at its first allocation, a counter of the instructions its threads and the programs it starts retire in user
space, one counter for each kind of core of the 14900K. At exit it prints the sum, why a counter could not be opened,
and what `getrusage` says; a test's run (one with `--exact`) then exits with 1, so that the result of `run_tests` holds
what it printed.

It counts nothing on the 14900K now. Three fast runs on 2026-12-11 printed `probe instructions 0 refused=true` for every
test: runs 48906465708 (22 tests on main at 3233db431), 48906469642 (10 tests, with the change in the last section) and
48906953963 (one test, the probe saying why). The last printed:

```
probe errno [2, 0] kinds [0, -1] paranoid Ok("-1\n") uid_map Ok("      1001       1001          1\n")
```

So `/sys/bus/event_source/devices/cpu_core` and `cpu_atom` did not exist, and the generic hardware event of
instructions was refused with ENOENT, while `perf_event_paranoid` allowed everything. The owner's account is that the
14900K is a Hyper-V virtual machine, which cannot open the processor's counters (`test-instructions-measured.md`).

The fixes are measured by the declared measurement `test-instructions` (`wf-agents.toml`,
`ci/measure_test_instructions.py`): on the NUC, a processor with one kind of core, it counts each named test's
user-space instructions, with the programs the test starts, from the `exec` of the test's program, for the base, a twin
of the base and the candidate. Its counts are not the probe's: another processor, another start of the count. So the
fixes' savings are measured on the NUC, base against candidate, and are compared with the data above only as
proportions.

## Where the growth is

By test program (`awk` over `grown.tsv`; growth and its median for one test):

| Program | Tests that grew | Growth | Median growth of a test |
|---|---|---|---|
| driver::all | 464 | 21.5 G | 36.9 M |
| carry (lib) | 646 | 8.8 G | 10.9 M |
| repo_rules (lib) | 6 | 7.3 G | |
| flow::all | 256 | 7.2 G | 1.7 M |
| web::all | 229 | 6.7 G | 24.0 M |
| carry::all | 108 | 6.1 G | 51.1 M |
| store::all | 186 | 4.1 G | 11.3 M |
| wf-agents::bin/wf-agents | 35 | 3.7 G | 10.8 M |
| wf-agents::all | 68 | 1.8 G | 17.1 M |
| carry_base (lib) | 92 | 1.6 G | 11.8 M |
| service::all | 97 | 1.4 G | 15.5 M |
| backup (lib) | 22 | 1.4 G | 37.8 M |
| context::all | 75 | 1.2 G | 11.4 M |
| the rest | 947 | 1.9 G | |

Many tests grew by one fixed amount or twice it: 9.8 to 10.9 M. Of the 3,231 tests, 623 grew by 9.5 to 12.5 M and 181
by 19 to 24 M, most of them in carry, carry_base, context, service and web. The claude tests that read the files beside
the flows twice grew by 19.7 M from 19.0 M, and the codex tests that read them once by 9.8 M.

## The causes, read from the code against these counts

Each is "read" where the code and the counts show it, and "inferred" where only the code does; no cause below is yet
confirmed by removing it and measuring again, which the works that fix them do with `test-instructions`.

1. **One read of the files beside the flows doubled, from about 9.5 M to about 19.4 M** (read: the claude tests above).
   `flow::agents::read` reads and shapes every TOML file of `flow/agents/`. PR 699 added `tools/look.toml` and
   `tools/act.toml`: the keys of the files it reads went from 687 to 1,221, counted with Python's `tomllib`. The shaping is
   generic code compiled into `flow`, which CI builds unoptimised (`Cargo.toml`, `[profile.ci]`), so its cost follows
   the keys (inferred). Beside it, the check of a tool's texts against `TOOL_TEXTS` scans a list for each text
   (`crates/flow/src/agents.rs`, in `agents_of`): 267 texts of `look` against 267 names, about 35,000 comparisons a
   read where there were about 110 (read). A test that reads the files once per process pays the doubling once:
   `beside()` in `carry/src/acts.rs`, `carry_base/src/lib.rs`, `context/tests/all/support/mod.rs`, and others. Most of
   carry's tests that read it use only the words for pull requests (`host/github/tests.rs`, `words()`).
2. **`every_table::an_unknown_key_in_any_table_beside_the_flows_is_named_once`, 1.51 G to 4.93 G** (read). It reads the
   whole directory once for each table it plants a key in: 152 reads before, 242 after, each read twice as dear. Its
   cost grows with the square of what is beside the flows.
3. **`every_table::an_unknown_key_in_any_table_of_the_flows_files_is_named_once`, 2.50 G to 3.19 G** (read). One compile
   of the engineer's flow for each table: 166 before, 182 after, each compile 15.1 M before and 17.5 M after.
4. **`agents::a_file_of_the_engines_words_that_lacks_a_text_or_holds_an_empty_one_is_refused_naming_its_file_and_key`,
   0.51 G to 1.05 G** (read). 55 whole reads, each twice as dear.
5. **The driver's tests compile the repository's deliver flow twice where they compiled it once** (read:
   `driver/tests/all/support/mod.rs`, `with_homes` compiles `deliver()` and `home_flow()`, both from `flow/deliver`;
   `319d1f80e^` had `deliver()` alone). Each harness built, each `install`, and each scenario a test replays pays it
   again. web, service and carry's real tests compile both since later changes (inferred from the same reading).
6. **The engine reads the files beside the flows once for each flow it starts with** (read: `has` in
   `wf-agents/src/main.rs` reads them whole only for the reserved names of the system prompt). The program carries 5
   flows at 3233db431, 3 before PR 699. The tests of `wf-agents::all` start the engine as a program, whose instructions
   count into the test.
7. **A save of a work builds the text of each table's query anew** (read: `Part::of` and `End::condition` in
   `store/src/tables.rs` make three strings a table, about 61 tables, at each save; a whole read copies each query's
   text). Load and save now run a query for each of the 61 tables of a work whether it has rows there or not, and the
   five maps kept by key insert each row three times (`work/src/keyed.rs`) (read). The item gives the store's reads 19%
   dearer and its writes 42% dearer, with the extra in Rust; which of these parts makes how much is not measured.
8. **The scans of the sources grow with the sources** (read: the Rust the two names guards and the silent guard read grew
   by 27% in bytes, and each test grew by 26 to 29%). Their cost a byte is high: the names guard's scanner asks for each
   character whether a comment or `#[cfg(test)]` starts there, building an iterator over the pattern each time
   (`repo_rules/src/names.rs`, `code`), about 1,060 instructions a byte.

## Single readings of time, exploratory only

The runs above give each test's user time as `getrusage` says it, one reading each. With the check of a tool's texts
made by a set (run 48906469642 against 48906465708), the test of the emptied texts took 87.4 ms against 102.9 ms, and
`every_table` beside the flows 443 ms against 461 ms. One reading of time per side tells nothing apart: the other tests
moved by up to 40% both ways. They are kept only as what was seen.
