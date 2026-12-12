# Where PR 699 made the tests that were there before it slower

For: the work of item #948, which finds and fixes the parts of PR 699 (319d1f80e) that made the tests already on main
retire more instructions, the works of the three items split from it (#974 the flows the test harnesses compile, #975
the store's cost per call, #976 the scans of the sources) and of #988, which measures what #974 saved, and their
reviewers.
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

Each is "read" where the code and the counts show it, and "inferred" where only the code does. Only the check of a
tool's texts in cause 1 is yet confirmed by removing it and measuring again (the section on it, below); the works that fix
the others confirm them with `test-instructions`.

1. **One read of the files beside the flows doubled, from about 9.5 M to about 19.4 M** (read: the claude tests above).
   `flow::agents::read` reads and shapes every TOML file of `flow/agents/`. PR 699 added `tools/look.toml` and
   `tools/act.toml`: the keys of the files it reads went from 687 to 1,221, counted with Python's `tomllib`. The shaping is
   generic code compiled into `flow`, which CI builds unoptimised (`Cargo.toml`, `[profile.ci]`), so its cost follows
   the keys (inferred). Beside it, the check of a tool's texts against `TOOL_TEXTS` scans a list for each text
   (`crates/flow/src/agents.rs`, in `agents_of`): 267 texts of `look` against 267 names, about 35,000 comparisons a
   read where there were about 110 (read); measured, it costs 0.25 to 0.30 M a read, about 1.5% of one (last section).
   A test that reads the files once per process pays the doubling once:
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
   again. web, service and carry's real tests compile both since later changes (inferred from the same reading). #974
   changed this (PR 758, e5211006d): the tests take both flows from the crate `repo_flows`, compiled once a process.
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

## The check of a tool's texts by a set, measured

`test-instructions` on the NUC, run 48938706395 on 2026-12-11, six rounds: the candidate 4714361790 (never on the branch)
builds a `BTreeSet` of the names `TOOL_TEXTS` gives a tool before it looks each text up, and changes nothing else; the
base is main at 1c2b41e88. Every twin's interval held 1 within 0.01%. Medians, in millions of instructions:

| Test | Reads | Base | Candidate | Change | A read |
|---|---|---|---|---|---|
| claude `permissions::tests::the_flows_words_are_turned_into_the_programs_tools_rules_and_directories` | 2 | 38.330 | 37.781 | -0.549 | 0.27 |
| carry_base `returns::tests::adversarial::a_return_that_is_not_an_object_or_string_fails` | 1 | 31.408 | 31.131 | -0.277 | 0.28 |
| carry `host::github::tests::agents::each_call_has_a_branch_of_its_own_that_is_not_the_works` | 1 | 32.306 | 32.058 | -0.248 | 0.25 |
| flow `agents::a_file_of_the_engines_words_that_lacks_a_text_or_holds_an_empty_one_is_refused_naming_its_file_and_key` | 55 | 1026.136 | 1009.644 | -16.492 | 0.30 |
| flow `every_table::an_unknown_key_in_any_table_beside_the_flows_is_named_once` | 242 | 4944.240 | 4872.933 | -71.307 | 0.29 |
| store `store::round_trip::a_write_said_to_a_cell_loads_back_said_to_it` | 0 | 43.730 | 43.731 | +0.001 | |

The reads are those of the causes above: the claude test reads twice, as its growth of two reads' doubling says, and
the store test reads none, which makes it the control. The check by a list costs 0.25 to 0.30 M a read, about 1.5% of
a read of about 19 M: the rest of the doubling is in reading and shaping the keys (inferred, cause 1). The set is still the better check,
linear and with the same messages, but what Part 1 saves comes from reading less.

The NUC's counts of these tests are of the order of the probe's at the head of 2026-12-08, on other commits: 4,944 M
against 4,927 M, 1,026 M against 1,052 M, 38.3 M against 38.7 M, 31.4 M against 33.4 M, 32.3 M against 31.4 M and 43.7 M
against 40.9 M.

## Part 1 of #948: what is changed, and what is not yet measured

Written on 2026-12-12 on the work's branch. Part 1 is the causes 1, 2, 3, 4 and 6; the causes 5, 7 and 8 are #974, #975 and
#976. What is measured is said as measured; the rest is read from the code, or not yet known, and is said so.

### The changes

| Cause | Change | Commit |
|---|---|---|
| 1, check of a tool's texts | Each text is looked up in a set. The message is the same. Measured above: 0.25 to 0.30 M a read. | 424d695b5 |
| 1, tests that read one file | `flow::agents::pull_request`, `asks` and `cost` read one file of `agents/` and make the checks the whole read makes of it. The tests that use only that file call them. Seen to fail against a reader that skips a check, drops the unknown keys or gives a default (below). | 424d695b5 |
| 1, tests that read it whole | `repo_flows::beside()` reads `flow/agents/` once a process and gives a copy. The helpers of `carry`, `carry_base` and `context`, which each kept a copy of their own, take it from there, and no test code outside `flow` and `repo_flows` calls `flow::agents::read` on the repository's `flow` directory (`grep -rn "agents::read(" crates` gives only the engine's own read in `wf-agents/src/running.rs`). `claude`'s test, which read it anew at each call, takes the same copy. | 424d695b5, 00fb11e2e |
| 6, the engine's start | `has`, `check`, `listed_as`, `situations::write` and the page's compiles take the reserved names of the system prompt from the files the source being compiled holds. The program's flows are parsed once at start, where they were parsed six times (five `has`, and `beside_of`). No test drives it; the tests of `running` and of the engine's start hold it. | 80a036690, 3fcb144a7 |
| 2, 3, 4, the three tests of `flow` | They plant a key in every table at once and read again, in halves, only the tables whose read said something besides the planted keys. Their expected lists are not changed. The test of emptied texts empties every text of a file in one read and holds that exactly the emptied keys are named. | 424d695b5, 00fb11e2e, f12a39bde |

### The three tests of flow, counted

A probe commit that counts the reads (never merged; its runs 48946225545 and 48949732088) gives, with the unknown key
planted as an integer and as a text:

| Test | Tables | Reads before | Reads now (integer) | Failing alone (integer) | Reads now (text) | Failing alone (text) |
|---|---|---|---|---|---|---|
| `an_unknown_key_in_any_table_beside_the_flows_is_named_once` | 247 | 247 | 89 | 10 | 69 | 6 |
| `an_unknown_key_in_any_table_of_the_flows_files_is_named_once` | 185 | 185 compiles | 17 | 64 | 11 | 18 |

The reads before are one a table (cause 2 and 3 gave 242 and 182 at the earlier head; the tables since grew to 247 and
185). A table fails alone where a shape takes the key in and then refuses it for another reason, as a tool's file refuses
a text the engine does not say; such a read stops where it stands, and its tables are read again in halves. The text is
what the tables of free-form texts take in as their own, so fewer fail. The expected lists did not change: the same
tables are missed (142 and 81 in both). A read costs the same however many keys it holds, so the reads are the cost; the
planting of the keys for the files a read holds adds a few reads' worth (inferred). The test of emptied texts makes 32
reads, 3 of them each of a whole file emptied, where it made 55.

### Where a test was seen to fail

On commits that were never on the branch (each its parent's tree with one change), through `run_tests`:

| Change | Test that fails | Run |
|---|---|---|
| `pull_request` skips the check that its texts are filled | `a_file_read_alone_is_refused_in_the_words_the_whole_read_refuses_it_in`, at `about` | https://github.com/Ming-Research/wf-agents/actions/runs/48949479011 |
| the reader of one file does not say the keys its shape lacks | the same test, at `colour` | https://github.com/Ming-Research/wf-agents/actions/runs/48949466976 |
| `cost` gives a default | `the_pull_request_the_questions_and_the_cost_are_each_read_alone_as_read_reads_them` | https://github.com/Ming-Research/wf-agents/actions/runs/48949472983 |
| the check that `superseded` is filled is taken out | `a_file_of_the_engines_words_that_lacks_a_text_or_holds_an_empty_one_is_refused_naming_its_file_and_key`, which says `superseded` is not named | https://github.com/Ming-Research/wf-agents/actions/runs/48949470110 |
| three shapes (`flow.toml`, `cost.toml`'s `[ping]`, a file of the declaration) take unknown keys | the three `every_table` tests of the flow's files, of the files beside the flows and of the declaration, each listing the table (`flow.toml:`, `agents/cost.toml: ping`, `wf-agents.toml: files.guide`) | https://github.com/Ming-Research/wf-agents/actions/runs/48949482618 |

The same tests passed on the branch's head: https://github.com/Ming-Research/wf-agents/actions/runs/48949476050. The test of
the tables of a block's words for the page was not changed by this work.

### Where the second read of the tests that paid two is

The tests that grew by 19 to 24 M in `grown.tsv`, 181 of them, by program: web 67, carry `agents` 30, driver 21, flow 12,
context 9, service 8, carry `system` 6, and a few in other programs.

- context `engineer` (9): `compiled_as` took the support's one copy of the files beside the flows, and eight tests of
  `engineer.rs` read the directory again for themselves: two reads in one process (read: the diff of 424d695b5). They
  now take the one copy of `repo_flows`, so a process reads once. Not yet measured.
- carry `agents::tests` (30) and carry `system::tests` (6): they took the crate's own copy of the files beside the flows
  (`acts::beside()`), which read them whole. Where their second read was is not found by reading, so it is not said to
  be gone. They now take the one copy of `repo_flows`; the measurement of the tests of these two groups says whether they
  still pay two.
- flow `agents` (12): the tests of the read itself. They read a copy of the files with a change, once or more, and that is
  what they test; they stay.
- web `routes` (67), driver (21), service `works` (8): no code in these paths reads the files beside the flows into
  their shapes. The web page does it only in `web/src/given.rs`, once for each request of the page that asks it, and
  none of these tests asks it (grep). What the 67 web tests, the 8 service tests and the 21 driver tests share is that
  each opens the driver on three flows, of which the repository's `deliver` and `home` each hold every file under `flow/agents/`
  (`Source` holds them since PR 699), and `driver::versions::keep` digests and stores every file of each flow it opens
  (`crates/driver/src/versions.rs`, `work::version_of`, `store.keep_flow`). That is two flows with the bytes of the files
  beside the flows, 244,185 bytes now, in place of the second read; it is a guess from the code, not a measurement. It is
  confirmed or taken back by one measured probe, in which `keep` skips the files beside the flows; the work that does it
  records the answer here, and changes `keep` only if the answer says so.

### The measurement that was not run

Three requests of `test-instructions` on 2026-12-12 07:45 UTC (the heads at the time: 00fb11e2e and 49244d8a2) were
refused with "Nothing was run": since PR 775 (2e9de6684) the engine tells a measurement's workflow by `{gate}` whether to
take the machine's gate, and refuses a measurement that may run on a machine the installation's settings do not name
`engine_only` unless an input of it holds `{gate}`. This installation's settings name no engine-only machine (they have no
`engine_only` in any version), so the NUC is a machine that takes the gate to the engine; the declaration of
`test-instructions` is written, as PR 775 says, for the NUC to be engine-only. The measurements of the changes above
wait for the settings to name the NUC engine-only.
