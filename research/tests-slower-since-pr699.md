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
stand_in.rs`). Key generation varies. The two readings of the same code already differ too much to attribute the
reported rise to a change in the code. Leave this test out of estimates.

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

Of the 3,231 tests, 623 grew by 9.5 to 12.5 M and 181 by 19 to 24 M. These ranges help pick tests to trace.
Neither range tells how many times a test read or parsed a file. For example, 373 tests under `carry::host::github`
fall in the first range. Count the ones that use a given reader by their calls, independent of the range.

## The causes, read from the code against these counts

Here "read" describes the code or a count in the data. A cause inferred from them is a guess until the same test
is measured with and without that step. The comparison of the two ways to check a tool's texts is below.

1. **A full parse may have grown dearer** (guess). The claude test of the flow's words in the table below grew from
   19.0 M to 38.7 M in `grown.tsv`. On both commits `crates/claude/src/permissions/tests.rs` reads the files twice,
   once through `of(false)` and once directly through `beside()`. Halving the test's count also halves all its other work.
   `flow::agents::read` reads and shapes every TOML file of `flow/agents/`. PR 699 added `tools/look.toml` and
   `tools/act.toml`: the keys of the files it reads went from 687 to 1,221, counted with Python's `tomllib`. The shaping is
   generic code compiled into `flow`, which CI builds unoptimised (`Cargo.toml`, `[profile.ci]`), so its cost follows
   the keys (inferred). Beside it, the check of a tool's texts against `TOOL_TEXTS` scans a list for each text
   (`crates/flow/src/agents.rs`, in `agents_of`): 267 texts of `look` against 267 names, about 35,000 comparisons a
   read where there were about 110 (read). The change to a set saved 0.25 to 0.30 M per full parse in the run below.
   In `crates/carry/src/host/github/tests.rs`, `words()` took only the pull-request part of a full parse.
   The same `config` also gets the check's words through `crate::acts::words()`. That separate path reads the files
   into memory through `flow::agents::writes` and parses a subset of them.
2. **`every_table::an_unknown_key_in_any_table_beside_the_flows_is_named_once`, 1.51 G to 4.93 G** (read). It reads the
   whole directory once for each table it plants a key in, 152 reads before and 242 after. Both the number of tables
   and the amount to parse per table grew.
3. **`every_table::an_unknown_key_in_any_table_of_the_flows_files_is_named_once`, 2.50 G to 3.19 G** (read). One compile
   of the engineer's flow for each table: 166 before, 182 after, each compile 15.1 M before and 17.5 M after.
4. **`agents::a_file_of_the_engines_words_that_lacks_a_text_or_holds_an_empty_one_is_refused_naming_its_file_and_key`,
   0.51 G to 1.05 G** (read). It tests removed and emptied texts by repeated whole reads.
5. **The driver's tests compile the repository's deliver flow twice where they compiled it once** (read:
   `driver/tests/all/support/mod.rs`, `with_homes` compiles `deliver()` and `home_flow()`, both from `flow/deliver`;
   `8c1fbef11` added `deliver()` alone when missing). The web and service fixtures changed at a different time,
   as the comparison below shows. Since #974 (PR 758, e5211006d) the tests take both flows from the crate
   `repo_flows`, compiled once a process.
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

The reads here count calls that check tool texts. The store test is the control. The set saved 0.25 to 0.30 M per
such call, with the same messages. This comparison isolates the change of lookup on that base. It does not tell how
much a full parse cost at either end of the December 8 comparison.

The NUC's counts of these tests are of the order of the probe's at the head of 2026-12-08, on other commits: 4,944 M
against 4,927 M, 1,026 M against 1,052 M, 38.3 M against 38.7 M, 31.4 M against 33.4 M, 32.3 M against 31.4 M and 43.7 M
against 40.9 M.

## Part 1 of #948

Written on 2026-12-12 on the work's branch. Part 1 is the causes 1, 2, 3, 4 and 6; the causes 5, 7 and 8 are #974, #975 and
#976.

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
tables are missed (142 and 81 in both). The test of emptied texts makes 32 reads, 3 of them each of a whole file
emptied, where it made 55. The instruction comparison must include the work of planting keys and the cost of each
read, which may stop early.

### Where a test was seen to fail

On commits that were never on the branch (each its parent's tree with one change), through `run_tests`:

| Change | Test that fails | Run |
|---|---|---|
| `pull_request` skips the check that its texts are filled | `a_file_read_alone_is_refused_in_the_words_the_whole_read_refuses_it_in`, at `about` | https://github.com/Ming-Research/wf-agents/actions/runs/48949479011 |
| the reader of one file does not say the keys its shape lacks | the same test, at `colour` | https://github.com/Ming-Research/wf-agents/actions/runs/48949466976 |
| `cost` gives a default | `the_pull_request_the_questions_and_the_cost_are_each_read_alone_as_read_reads_them` | https://github.com/Ming-Research/wf-agents/actions/runs/48949472983 |
| the check that `superseded` is filled is taken out | `a_file_of_the_engines_words_that_lacks_a_text_or_holds_an_empty_one_is_refused_naming_its_file_and_key`, which says `superseded` is not named | https://github.com/Ming-Research/wf-agents/actions/runs/48949470110 |
| three shapes (`flow.toml`, `cost.toml`'s `[ping]`, a file of the declaration) take unknown keys | the three `every_table` tests of the flow's files, of the files beside the flows and of the declaration, each listing the table (`flow.toml:`, `agents/cost.toml: ping`, `wf-agents.toml: files.guide`) | https://github.com/Ming-Research/wf-agents/actions/runs/48949482618 |

The same tests passed on the branch. The test of the tables of a block's words for the page was also run.
[Passing run](https://github.com/Ming-Research/wf-agents/actions/runs/48949476050)

Probe da90b6607924f7a475fac2324d7b67c9e6c7c631 restored a disk read for reserved names and disabled the two
parse caches. `the_names_reserved_to_the_system_prompt_are_those_of_the_files_the_source_holds` failed because it
saw the old name from disk. `what_is_beside_the_flows_is_read_once_for_a_process_and_is_what_the_engine_reads` and
`what_is_beside_the_flows_is_read_once_for_the_flows_that_hold_the_same_files` each saw two parses instead of one.
All three passed on 36c493e9. The existing tests that compare held and disk words and refuse flows with different
files also passed on main at d320e290c and on the branch.
[Faults restored](https://github.com/Ming-Research/wf-agents/actions/runs/48987479604)
[Passing main](https://github.com/Ming-Research/wf-agents/actions/runs/48987476724)
[Passing branch](https://github.com/Ming-Research/wf-agents/actions/runs/48987482361)

### What the tests that grew by 19 to 24 M did on December 8

These are paths in the code at the two commits of `grown.tsv`. The numbers in parentheses count tests in the range
by name prefix. A path describes the named fixture, which may run more than once or be absent in another test.

At both commits `crates/flow/src/source.rs` reads the files beside a flow into its source where the directory exists
(lines 94 and 114). Both versions of `crates/driver/src/versions.rs` digest the flow's files, copy each text and pass
the files to the store (lines 116 and 117). Counting the tracked `.toml` and `.md` files under `flow/agents/` with
`git ls-tree -rl` gives 39 files of 161,215 bytes at 8c1fbef11 and 44 of 234,487 bytes at 394b39c29.
These are file sizes. How often a test processes those bytes needs its own evidence.

| Group | 8c1fbef11 | 394b39c29 |
|---|---|---|
| web `routes` (67) | `crates/web/tests/all/routes/mod.rs:439` adds `deliver_flow()` to the test flow | Line 452 adds `home_flow()` in its place, also from `flow/deliver` |
| service `works` (8) | `crates/service/tests/all/works/mod.rs:799` and `stopped.rs:336` add `deliver_flow()` to trial | `mod.rs:873` and `stopped.rs:423` add `home_flow()` in its place, also from `flow/deliver` |
| `driver::all::driver` (21) | `crates/driver/tests/all/support/mod.rs:889,1087` adds a missing `deliver` | `with_homes` at lines 450–455 adds each missing flow of `deliver` and `home`, both from `flow/deliver` |
| carry `agents::tests` (30) | `crates/carry/src/agents.rs:4059–4061` reads the engineer source and takes the words from `acts::beside()` | Same two operations at lines 4186–4188 |
| carry `system::tests` (6) | `crates/carry/src/system/tests.rs:16–34` takes the words from `acts::beside()` and reads the engineer source separately | Same two operations, with `acts::beside()` still using a process-wide `OnceLock` |
| context `engineer` (9) | `crates/context/tests/all/support/mod.rs:286` parses in `compiled_as` and `engineer.rs:133` parses again in `carried_on` | Both parses remain, at lines 286 and 134 |
| flow `agents` (11) | `crates/flow/tests/all/agents.rs:2108` compares the full parse from held files with a full parse from disk | The same comparison at line 2159 needs both inputs |

`Files::parse` in `crates/flow/src/compile.rs` also reads selected files into their shapes. It reads rules and waits
at both commits. The later compiler also reads the tree, the questions and the acts. This is distinct from parsing
all the words through `agents::from_files`.

### What current tests do with the files

PR 747 (c858c01c2) first put both repository flows together in the web and service fixtures above. PR 758 (e5211006d)
gave them a shared compile in `repo_flows`. At 24471f7e5 the web fixture reads `crates/service/tests/trial/agents/`
and the repository flow reads `flow/agents/`. These are different inputs. The context calls above now share the
parse through `support::beside` and `support::words`. None of this measures the earlier growth.

The probes f60fde81c (from main at d320e290c) and 277f00eed (from the work at d87825d79) let each named test and its
fixture finish, then deliberately fail at the end to return the trace. The seven tests reached that marker on both
sides. The trace reports file counts and text bytes at each operation, and identifies each input by hashing its
sorted paths and texts. The repository input was 45 files and 248,726 bytes with fingerprint `f00d228575eae220`.
Each pass through the whole agents reader shaped 38 files and 179,105 bytes. A compiler pass on that input shaped
14 files and 64,982 bytes. In the table, an operation on the repository input has these sizes unless stated
otherwise. [Base trace](https://github.com/Ming-Research/wf-agents/actions/runs/48966277004)
[Work trace](https://github.com/Ming-Research/wf-agents/actions/runs/48966279783)

| Sample | Reads and parses, in order | Digests, copies and storage |
|---|---|---|
| web `routes::items::an_item_is_refused_continuing_what_no_branch_is_called_or_on_a_flow_that_starts_no_work` | Both sides read and shape the three trial files (24,327 bytes, `74003c485f248960`), then read and shape a subset of the repository files once through `repo_flows::deliver`. Zero full parses. | A driver open keeps `deliver`, `home` and `trial`. |
| service `works::stopped::an_opening_of_the_loop_that_fails_after_the_driver_opened_ends_its_launch_as_a_fault` | Same two inputs and compiler passes as web on both sides. Zero full parses. | Two driver opens on the same store each keep `deliver`, `home` and `trial`; the second inserts no new files. |
| driver `driver::outage::a_check_of_a_wait_that_ended_is_of_no_other` | Both sides shape four fixture files (36,152 bytes, `9dd76902a9556ef0`) for each of three in-memory flows, then read the repository files once and shape their compiler subset. Zero full parses. | One driver open keeps `deliver`, `home`, `judged`, `plain` and `short`. |
| carry `agents::tests::a_fork_whose_request_is_given_up_is_stopped_and_gives_what_the_lines_it_took_cost` | Both sides read the repository files three times: `acts::words` shapes 11 files (29,462 bytes), the engineer fixture shapes the compiler subset, then the fixture parses the whole input once. The work moves the last read to `repo_flows::beside`. | None. |
| carry `system::tests::a_session_is_given_otherwise_than_a_new_one_would_be_where_what_it_began_with_differs_from_what_is_made_now` | Both sides read the repository files twice. The first read parses the whole input once, and the second is the engineer fixture's compiler subset. The work moves the first read to `repo_flows::beside`. | None. |
| context `engineer::a_cell_is_told_how_to_write_a_block_only_where_it_writes_it` | Two calls run the engineer fixture. Each base call reads the source, fully parses from disk for the compiler's reserved names, shapes the compiler subset, then fully parses from disk for `carried_on`. Six repository reads and four full parses. The work reads the two sources and parses the whole input once through `repo_flows::beside`. Both compiler passes remain. | None. |
| flow `agents::the_files_a_flow_is_kept_with_are_the_files_beside_the_flows_read_as_they_are` | Three reads and two full parses on each side. The source is read, its held input is checked against an independent directory read, the held input is parsed, then an independent directory read supplies the second parse. Both parses have the same fingerprint. The comparisons require both paths. | None. |

Each `versions::keep` call digests every file, then digests the list of paths and digests, copies the paths and texts,
and passes them to the store. Each copy in the table below has the same file count and text bytes as that digest's
input. The SQLite store attempts one insert per file even when it keeps a previously inserted copy.

| Flow | Beside files and bytes per call | All files and bytes per call | Digest list bytes | Beside files and bytes first inserted | All files first inserted |
|---|---:|---:|---:|---:|---:|
| deliver | 45 / 248,726 | 68 / 278,989 | 4,589 | 45 / 248,726 | 68 |
| home | 45 / 248,726 | 68 / 278,998 | 4,589 | 0 / 0 | 1 |
| trial | 3 / 24,327 | 19 / 26,144 | 1,147 | 3 / 24,327 | 18 |
| judged | 4 / 36,152 | 18 / 37,594 | 1,085 | 0 / 0 | 11 |
| plain | 4 / 36,152 | 12 / 36,825 | 730 | 0 / 0 | 3 |
| short | 4 / 36,152 | 14 / 37,141 | 846 | 0 / 0 | 3 |

Web, service, driver and both carry samples rule out a duplicated whole parse as their current cost. The carry
compiler passes and act-word read serve different callers. The web, service and driver traces show why an extra digest
can look like a second read in the instruction counts. The December 8 paths establish when the fixtures changed.
They leave the instruction growth attributable to each step open.

### Cost of keeping the files

Probe 72ef02a29905a151d63f445b3d2b921a68e278fa removed the 45 repository files beside `deliver` and `home` from
both the version calculation and the file copies passed to storage in `versions::keep`. It kept the trial inputs,
compiled flows, outlines and test assertions. `test-instructions` on the NUC compared it against its parent, main at
d320e290c113bdca2b0eac6d24f609d3fc5cc97d. All three tests passed. The table uses the same names as the trace table above.
The verdict was `lower` and the twin's interval included 1 for each piece.
[First slice](https://github.com/Ming-Research/wf-agents/actions/runs/48991223130)
[Second slice](https://github.com/Ming-Research/wf-agents/actions/runs/49002100159)

| Traced test | Driver opens | Rounds | Base, M | Probe, M | Probe minus base, M | Candidate ratio, % off 1 | Twin ratio, % off 1 |
|---|---:|---:|---:|---:|---:|---:|---:|
| web routes | 1 | 12 | 117.265285 | 101.035731 | −16.229554 | −13.85 to −13.84 | −0.01 to +0.00 |
| driver outage | 1 | 6 | 225.234713 | 209.001839 | −16.232874 | −7.21 to −7.20 | −0.01 to +0.00 |
| service stopped | 2 | 6 | 139.629794 | 107.541049 | −32.088745 | −22.98 to −22.98 | −0.00 to +0.00 |

An open in these three tests digests and copies `deliver` and `home` and tries 90 beside-file inserts covering
497,452 bytes. The saving is the combined cost removed by the probe: digests, copies, file-map construction, and
the store's inserts and file-map write. The source and trace confirm those operations in the three named tests.
Other tests using a driver can install different flows and open it a different number of times. Their population is
unclassified. The page's `Offered::compile` and `Offered::installed` through `installed_version` also compute versions
and would need their own measurements. A digest-only comparison would keep the store input identical.

The version needs the files to report the words the flow ran with, so production still keeps them. The costs above
are for follow-up work and are excluded from the Part 1 total. To attribute a rise to a step in the December 8
comparison, compare the cost with and without that step at **each** old commit under the same conditions, then
subtract the earlier difference from the later one. The historical contribution is unresolved.

### Measured comparisons for Part 1

`test-instructions` on the NUC compared the uninstrumented branch at ef8a79a55 with main at 07b413eec7, which holds
#974, and with a twin of main. The request named 60 pieces: run 49031726343 ran rounds 1 to 6, and run 49034977962
rounds 7 to 12 of the four pieces whose twin interval held no 1 at the sixth round. A second request named 29 pieces
and ran in run 49033255750 (6 rounds). Every job passed. The intervals are the 95% intervals of the candidate's ratio
to the base as a percentage change; the twin's interval held 1 in every row of this table. Counts are in millions of
instructions. [Run 49031726343](https://github.com/Ming-Research/wf-agents/actions/runs/49031726343)
[Run 49034977962](https://github.com/Ming-Research/wf-agents/actions/runs/49034977962)
[Run 49033255750](https://github.com/Ming-Research/wf-agents/actions/runs/49033255750)

| Test | Base | Candidate | Saved | Candidate interval | Verdict |
|---|---:|---:|---:|---:|---|
| `engine::starting::the_engine_runs_every_flow_the_program_carries_in_the_order_of_their_names_and_says_its_version` | 1,311.451 | 1,227.949 | 83.502 | -6.37 to -6.36% | lower |
| `every_table::an_unknown_key_in_any_table_beside_the_flows_is_named_once` | 5,075.527 | 1,218.812 | 3,856.715 | -75.99 to -75.99% | lower |
| `every_table::an_unknown_key_in_any_table_of_the_flows_files_is_named_once` | 3,136.604 | 296.693 | 2,839.911 | -90.54 to -90.54% | lower |
| `agents::a_file_of_the_engines_words_that_lacks_a_text_or_holds_an_empty_one_is_refused_naming_its_file_and_key` | 1,049.221 | 609.622 | 439.599 | -41.90 to -41.90% | lower |
| `host::github::tests::agents::each_call_has_a_branch_of_its_own_that_is_not_the_works` | 33.145 | 13.301 | 19.843 | -59.87 to -59.87% | lower |
| `permissions::tests::the_flows_words_are_turned_into_the_programs_tools_rules_and_directories` | 39.161 | 22.440 | 16.721 | -42.70 to -42.69% | lower |
| `agents::the_files_a_flow_is_kept_with_are_the_files_beside_the_flows_read_as_they_are` | 46.693 | 46.177 | 0.516 | -1.11 to -1.10% | lower |

The startup test saved 83.502 M, above the 75 M that acceptance 6 asks. The two tests of unknown keys took 24.01% and
9.46% of their base, below 40% and 20%. The test of emptied and missing texts took 58.10%, below 65%. The named GitHub
and Claude tests saved 19.843 M and 16.721 M, above 15 M. The test of the files a flow is kept with, which rose by
0.408 M in the earlier run (48983931521, branch a5e1baf1 against main d320e290c) while the fixture cloned the cached parse
for its independent read, fell by 0.516 M after commit 02876b463 restored the direct read with both assertions intact.
The same criteria held in the earlier run too (the three tests of flow, 23.98%, 9.55% and 58.07%).

The 89 pieces of the two requests together: the medians of the savings sum to 9,550 M (9,557.5 M less in 76 pieces and
7.3 M more in 12, of which 11 are the rises below; the unchanged driver, service and web fixtures moved by under
0.02 M). The engine called three of the 12-round pieces without a conclusion, because their twin's interval held no 1
(-0.02 to -0.00%, -0.02 to -0.00% and -0.00 to -0.00%): `host::github::tests::fast::what_a_failed_test_said_is_kept_whole`
(-29.02%), `host::github::tests::red::a_check_that_fails_on_the_full_workflows_and_passes_again_on_the_commit_passes_it_and_is_observed`
(-27.37%) and `system::tests::a_projects_file_the_worktree_lacks_is_said` (-0.18%). The savings of the first two are
many times the twin's offset, and the estimate below counts them with their measured medians and says so.

#### The tests that rose

Eleven pieces rose by 0.4 to 0.8 M (+0.35% to +3.47%), all with the twin's interval holding 1:

| Test | Base | Candidate | Rise |
|---|---:|---:|---:|
| `agents::the_words_the_engine_says_are_those_of_the_files_held_not_of_the_disk` | 39.436 | 39.860 | 0.425 |
| `routes::given::the_form_each_cell_is_shown_is_the_one_the_engine_gives_the_program_for_its_line` | 136.731 | 137.210 | 0.480 |
| `form::the_engineer_s_lines_each_list_their_cells_blocks_and_only_those_that_write_questions_have_them` | 101.926 | 102.550 | 0.624 |
| `permissions::tests::the_permissions_are_given_as_the_command_lines_flags` | 20.080 | 20.776 | 0.697 |
| `real::declared::a_declaration_that_names_the_variable_the_flows_give_every_agents_program_holds_its_project` | 61.654 | 62.358 | 0.705 |
| `agents::what_the_engine_says_to_every_agent_is_read_from_its_files_beside_the_flows` | 31.308 | 32.019 | 0.711 |
| `real::declared::a_declaration_is_carried_only_where_its_protected_paths_name_it_and_one_that_cannot_be_read_holds_its_project` | 174.116 | 174.829 | 0.714 |
| `form::a_request_to_run_tests_names_tests_checks_measurements_a_commit_and_whether_to_lock_and_nothing_else` | 69.998 | 70.715 | 0.717 |
| `form::the_engineer_s_form_is_made_of_the_files_beside_the_repository_s_flows` | 70.219 | 70.939 | 0.720 |
| `real::declared::each_project_is_carried_with_its_own_heavy_commands_and_a_time_no_one_can_count_holds_only_its_project` | 78.702 | 79.432 | 0.730 |
| `system::a_setting_the_texts_name_with_no_value_makes_no_prompt` | 73.330 | 74.091 | 0.762 |

Each of them read the files beside the flows once itself on the base, and now takes a copy of the one read of the
process (`flow` tests: `support::read_beside`; `carry`, `claude`, `web` tests: `repo_flows::beside`). The cause is a guess
for these eleven: the copy a caller is given costs a clone of what is beside the flows, which is 0.4 to 0.8 M, and a
test that reads once saves nothing by the cache. It was shown for one test, `agents::the_files_a_flow_is_kept_with_are_the_files_beside_the_flows_read_as_they_are`,
which rose by 0.408 M with the copy and fell by 0.516 M when 02876b463 removed it. A test that reads twice or more
gains: the `claude` tests that read twice saved 16.7 M.

The one failed replay of the larger request is explained here too. The expanded comparison at 36c493e9 against 6789650f
stopped in round 1. The test
`real::declared::the_repository_declares_a_command_for_each_of_its_lock_files_and_the_cargo_one_writes_the_lock`
passed prepare but failed during replay on the base. The test's Cargo subprocess invoked the Rust compiler wrapper
inherited from prepare. The wrapper tried to append to the prepare phase's temporary log, whose directory had been
removed. The run produced no measurement artifact. The later requests left this piece out and keep it in ordinary CI.
[Failed replay](https://github.com/Ming-Research/wf-agents/actions/runs/48994018788)

### The estimate of Part 1

The estimate is of what Part 1 takes off the tests there were, against main at 07b413eec7. It is a count of tests by
the reads they reach, times the medians of the samples of the same kind in the run above. It is not a measure of the
whole suite, and the December 8 figures were counted on another machine with another start of the count, so it cannot
show that the suite is back at 580.6 G.

**Counting.** `tests-slower-since-pr699/reach.py` (kept with this record, deleted with it) reads the 6,406 test
functions of the workspace at 07b413eec7 and the 6,411 at ef8a79a55. It finds the functions that hold a whole read of
`flow/agents/` (`agents::read`, `agents::from_files`, `acts::beside`; at the candidate also `repo_flows::beside` and
the three readers of one file), and for each test the holders it reaches by the calls of the same test program or
library, by name. A name defined in the file, or once in the program, or that the call's path names, is an edge; an
ambiguous name is none, so a count can miss tests. A class is the tests of one program with the same holders at the base
and at the candidate, so each test is in one class and the totals do not overlap. The script says how many tests are in
a class and not how many times each reads; the saving of a class is the median of its measured members, which were
chosen by name from the class and not at random.

| Class (program; holders at the base, then at the candidate) | Found | Measured | Median saving, M | Range, M | Unmeasured members at the median, M |
|---|---:|---:|---:|---:|---:|
| `carry` lib; `words` of `host/github/tests.rs`, then `pull_request` | 409 | 8 | 19.81 | 19.72 to 19.84 | 7,943 |
| `carry` lib; `words` of `protected.rs`, then `asks` | 71 | 3 | 31.69 | 31.66 to 34.34 | 2,155 |
| `carry` lib; the engineer fixture of `agents.rs`, the shared read, then the copy | 54 | 3 | 0.26 | 0.17 to 0.27 | 13 |
| `carry` lib; `system/tests.rs`, the shared read, then the copy | 28 | 6 | 0.22 | 0.21 to 0.26 | 5 |
| `carry` all; `cost.rs`, then `cost` | 3 | 3 | 18.54 | 18.54 to 37.01 | 0 |
| `carry` all; `profile.rs` | 1 | 1 | | 51.52 | 0 |
| `carry` all; `real/declared.rs`, then the copy | 3 | 3 | -0.71 | -0.73 to -0.71 | 0 |
| `codex` lib; `words` of `read.rs`, then `cost` | 3 | 2 | 18.68 | 18.67 to 18.68 | 19 |
| `codex` all; `failures.rs` | 2 | 2 | 92.54 | 74.06 to 111.01 | 0 |
| `claude` lib; `beside` of `permissions/tests.rs`, read at each call, then the copy | 10 | 5 | 16.72 | -0.70 to 1,115.22 | 84 |
| `context` all; the engineer fixture (`compiled_as`, `carried_on`, `beside`) | 31 | 6 | 17.26 | 17.24 to 53.69 | 431 |
| `context` all; `compiled_as` and `beside` | 5 | 2 | 17.39 | 17.39 to 17.40 | 52 |
| `context` all; `compiled_as` alone | 3 | 2 | 17.39 | 17.39 to 17.39 | 17 |
| `flow` all; the helper `declared` of `agents.rs`, then the copy | 22 | 4 | 16.72 | 16.71 to 16.73 | 301 |
| `flow` all; `beside` of `system.rs`, then the copy | 20 | 1 | -0.76 | | -14 |
| `flow` all; the tests that take the copy only now (`agents.rs`, `form.rs`) | 13 | 5 | -0.71 | -0.72 to -0.43 | -6 |
| `flow` all; `every_table.rs`, `missed_beside_the_flows` | 1 | 1 | | 3,856.72 | 0 |

Also measured and in no class above: `every_table::an_unknown_key_in_any_table_of_the_flows_files_is_named_once`
2,839.9 M, the emptied and missing texts test 439.6 M, `real::reading::the_reason_a_return_gave_up_on_...` 18.5 M, the 10
`carry_base` tests of `cli.rs` (20.5 M each, 205.3 M), 4 more GitHub host tests that the rule did not join to the class
(19.7 to 19.8 M each) and the rest of the 89 pieces, among them `engine::starting::the_engine_runs_every_flow_...`
83.5 M and the 10 other tests of `wf-agents/tests/all/engine/` (0.50 to 1.18 M each).

**The total.** The 89 measured pieces saved 9,550 M together. The unmeasured members of the classes, 622 tests at their
class's median, add 11,000 M. The `wf-agents/tests/all/engine/` directory holds 59 tests that start the engine as a
program; 11 are measured, and the 48 others at the median of the ten (0.54 M) add 26 M. That is **20,576 M**, or
about 20.6 G, over 89 measured and 670 unmeasured tests (759 in all), against main at 07b413eec7.

What the total leaves out and how far it can be wrong:

- The protected-questions class has three measured tests, all near 32 M, which is about 1.6 reads of the files where the
  GitHub class saves one. If the other 68 save the 19.8 M of one read, the total is 0.8 G lower.
- Tests that reach a whole read at the base and are in no class with a measured member are not counted: `kept.rs` (22),
  `outside.rs` (11), `refresh.rs` (10), the tests of `carry` that also go through `protecting` (6), `hold.rs` and
  `git/tests/starts.rs` (3 each), `look.rs` (4), 4 engineer-fixture tests that also take the cost words, the 73 tests
  that take `real::beside` in `carry` all, 84 and 2 in `context`, 6 in `engine` (`merging.rs`), 7 of `form.rs` and 3
  of `agents.rs` in `flow`, and 4 in `web`'s lib. Those that read a whole parse once at the base and now read one file
  (`kept.rs`, `hold.rs`, `merging.rs`) should each save about 17 to 20 M, those that took the shared copy before and take
  it now about nothing; neither is counted. The 26 tests of `carry_base`'s `cli.rs` that reach the cost words (the
  file's 46 tests less 20 that reach no `program()`, counted by reading the file, because the rule gives no edge for its
  `crate::beside()`) have 10 measured at 20.5 M; the other 16 at that median are 328 M, not in the total.
- The rises of the eleven tests happen in every test that took a copy where it read once itself: 20 in `system.rs` of
  `flow`, 13 more in `flow`, 3 in `carry` all in the table, and the unmeasured ones, among them 29 in `web`'s
  `routes/look.rs` and 4 in `claude`. At 0.7 M each that is about 0.05 G; the total counts the measured rises only.
- The three tests the engine called without a conclusion are counted at their medians. `carry` all's lock test cannot be
  measured (the failed replay above).
- A count comes from a rule that reads names and not types: it can miss a test, and through a collision it can join one
  (the 151 tests of `wf-agents`' lib that the rule joins through `beside` of `running.rs`, and the 29 of `web`'s
  `routes/look.rs`, are not counted). `context`'s test support holds `repo_flows::beside` as a function value, which
  the rule does not read, so those classes show no holder at the candidate.

### Opening the counter on the NUC

Three requests of `test-instructions` on 2026-12-12 07:45 UTC (the heads at the time: 00fb11e2e and 49244d8a2) were
refused with "Nothing was run": since PR 775 (2e9de6684) the engine tells a measurement's workflow by `{gate}` whether to
take the machine's gate, and refuses a measurement that may run on a machine the installation's settings do not name
`engine_only` unless an input of it holds `{gate}`. The declaration of `test-instructions` assumes an engine-only NUC.

The next request on the NUC ran to completion after the installation change. The pilot measured
`every_table::an_unknown_key_in_any_table_beside_the_flows_is_named_once` over six rounds against main at 22f840cae,
with e778538c5 as the candidate. The medians were 5,066.764 M and 1,215.634 M instructions. The test took 23.99% of
its baseline instructions, below the 40% criterion. The candidate's interval was −76.01% to −76.01% at the reported
precision, and the twin's interval contained 1. The job took 447 s, and an individual base reading took 1.10 to 1.16 s.
This pilot shows that the counter opens and gives a comparison. The independent validation is recorded in
`test-instructions-measured.md`.
[Run 48965097637](https://github.com/Ming-Research/wf-agents/actions/runs/48965097637)
