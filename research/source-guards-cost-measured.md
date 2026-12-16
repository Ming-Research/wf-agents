# What the guards that read every source spend their time on

For: the work of item #976, which lowers the cost of the tests that read every source of the repository (the guards of
defaults and of names, and the check of test modules, in the crate `repo_rules`), and its reviewers. The implementation
checks its results and its times with the same harness; its before and after in instructions are counted on the NUC
by the declared measurement `test-instructions` (#990, merged in 1c2b41e88), as #948's question `counters` was answered.
Kept: while each source is scanned as the work of #976 leaves it; a work that changes how a source is scanned deletes it
or measures again. That the guard of defaults and the check of test modules read the sources on every thread is
`research/slow-growing-tests-measured.md`'s.
Written: 2026-12-11; the second run of instructions and the head not counted, 2026-12-12.

## The question

Where do the four tests that read every Rust source of the crates (and the guard of names, the page's sources too)
spend their time; which part can be made cheaper with the same findings on every source; and does building the crate
`repo_rules` optimised in CI do the same. The split of the time was exploratory. A prototype was to be taken only where
it gives the same result as the current code on every source of the repository and saves at least a tenth of its phase.

## The tests and their sizes

| Test | Program | Instructions on 2026-12-08 at 394b39c29 (#948) | Bytes it reads | Instructions a byte |
|---|---|---|---|---|
| `silent::tests::no_source_takes_a_failed_or_missing_value_for_a_default_without_saying_why` | repo_rules | 18.9 G | 10.11 MB of Rust | 1,870 |
| `names::no_source_names_a_cell_line_group_or_block_of_a_flow` | wf-agents bin | 13.7 G | 10.08 MB of Rust, 1.79 MB of the page | 1,150 |
| `names::tests::no_source_writes_the_number_of_a_work_or_an_item_into_a_sentence_by_a_place_that_names_nothing` | repo_rules | 10.8 G | 10.08 MB of Rust | 1,070 |
| `silent::tests::every_test_module_is_a_declared_test_path` | repo_rules | 2.9 G | 18.6 MB of Rust read, 3.35 MB lexed | |

The instructions are the project architect's (`research/tests-slower-since-pr699/grown.tsv` on the branch of #948). The
bytes were counted with `git ls-tree -l` at 394b39c29: the Rust files under `crates/` outside the declared test paths
(10.11 MB; under a crate's `src/`, 10.08 MB) and the page's TypeScript under `client/src` whose names say no test,
fixture, mock or fake (1.79 MB; the guard also reads the few such files a module imports). Between 8c1fbef11 and
394b39c29 the three guards grew by 4.2 G, 2.8 G and 2.3 G (9.3 G), and the Rust they read by 2.18 MB: about the same
instructions a byte as their whole.

## How it was measured

The fast workflow on the 14900K, 2026-12-11, on commits made off the work's branch and never merged: #948's probe
(`research/tests-slower-since-pr699/probe.patch` on that branch) and the measurement modules of
`source-guards-cost-measured/measure.patch`, which applies to 3d0a173e8. The probe opened no counter in any of the
three runs (`probe errno [2, 0]`, as in #948's runs of the same day), so only times were read: each phase's wall time
in the test's process (`Instant`), three rounds, and the process's user time as `getrusage` gives it, one reading.

The tests of a request run beside each other, and the 14900K has cores of two kinds, so a time moves from one process
to another: syn's parse of the same sources took 702 to 753 ms in one run and 839 to 920 ms in another. Phases are
compared within one run, and the prototypes within one process, old and new alternating file by file.

Runs: 48911446471 (commit 7ac0e87ea, the phases), 48911450002 (commit 3a4226dbf, the same with
`[profile.ci.package.repo_rules] opt-level = 3`), 48914019402 (commit 2032e9794, the prototypes). The sources then:
285 Rust sources outside the test paths, 10,302,906 bytes (the probe's file among them); 276 of them under a crate's
`src/`, 10,275,327 bytes; 778 Rust sources in all, 18.6 MB.

## Where the time goes (run 48911446471, rounds 1 and 2, ms)

The guard of defaults, over the 285 sources:

| Phase | ms |
|---|---|
| Listing the sources by git (twice) | 4.7 |
| `calls_include` over all 778 sources (which ones to read for `include!`) | 26 |
| Lexing every source (`TokenStream` from text, with the line of each token) | 210 |
| `syn::parse_file` | 702 to 753 |
| `parse_source` (the parse and the walk that refuses a cfg of more than twelve atoms) | 750 to 758 |
| The same and the `Finder`'s walk | 829 to 844 |
| `scan`, all of the above for a file, the second lex and the comment lines | 1,342 to 1,383 |
| `comment_lines` alone, on the 189 sources that have a place to check (9.4 MB), tokens given | 314 to 319 |
| `defaults_without_reason`, the whole check | 1,385 to 1,408 |

So of the whole check, the parse is about half, and a second lex of 189 of the 285 sources (about 15%) and their
comment lines (about 23%) are a third more: `scan` lexes a source again for the comment lines after `syn::parse_file` has lexed it, and
`comment_lines` turns every line into a `Vec<char>` and back.

The guard of names, over the 276 Rust sources:

| Phase | ms |
|---|---|
| `Scanner::scan` of every Rust source | 601 to 644 |
| of it, the `Vec<char>` and the line starts it builds first | 162 to 185 |
| `numbers()`, the whole check | 637 to 690 |
| the check of each literal in `numbers()` (11,378 literals) | 14 to 15 |
| `page_sources()`, listing, reading and scanning the page's code | 167 to 195 |
| `faults` over the Rust sources, with 128 names standing in for the flows' | 38 to 53 |

So the names guard is its scanner: about 60 ns a byte of Rust, in code that CI builds unoptimised, which asks at each
character whether each of several patterns begins there, through an iterator built for each pattern.

The check of test modules: the whole check 262 to 304 ms; `may_declare_test_module` and `calls_include` over all 778
sources 18 and 26 ms; `read_declarations` of the 103 sources they pass (3.35 MB) 192 to 224 ms.

Calibration, in the crate's unoptimised code: a loop over the bytes of the 285 sources that looks each byte up in a
table took 26 to 28 ms (2.6 ns a byte); the same by `Iterator::position` 36 to 50 ms; `chars().collect()` 75 to 111
ms. The standard library's text search runs as optimised code: `calls_include`, a `match_indices` of a word over
18.6 MB, took 26 ms (1.4 ns a byte).

## Building `repo_rules` optimised (run 48911450002)

User time of each test's process, one reading each, against run 48911446471:

| Test | Unoptimised (s) | `repo_rules` at opt-level 3 (s) |
|---|---|---|
| the guard of defaults | 1.647 | 1.524 |
| the guard of names (wf-agents) | 0.770 | 0.136 |
| the numbers of works and items | 0.865 | 0.078 |
| the check of test modules | 0.343 | 0.264 |

`Scanner::scan` of the Rust sources took 57 to 66 ms optimised against 601 to 644. The guard of defaults did not get
faster beyond the swing between runs (`scan` 1,382 to 1,495 ms against 1,342 to 1,383): its time is in syn and
proc-macro2, which CI already builds optimised as dependencies. What the optimised build costs in compiling is not
known: the measurement `rust-build` stopped before it measured, twice (runs 48913165221 and 48917247534), because the
measuring machine's scratch directory had 15.6 GiB free and a side needs 16. PR766 (cad20a791) has since dropped that
fixed check of room; the cost was not measured again, because the choice of changing the code does not rest on it.

## Prototypes beside the current code (run 48914019402)

Each runs in one process, old and new alternating file by file, and compares their results on every source.

| Prototype | Old (ms) | New (ms) | Sources compared | Differ |
|---|---|---|---|---|
| `scan` lexing a source once, as `syn::parse_file` prepares it, parsing the file from those tokens (`syn::parse2`) and reading the comment lines from them, on bytes | 1,540 and 1,517 | 1,156 and 1,178 | 285 | 0 |
| `comment_lines` on bytes: each byte of a literal blanked, line ends kept, block comments looked for only where the text holds `/*` | 332, 330 and 333 | 164, 158 and 157 | 189 files, the verdict of each of 204,566 lines | 0 |
| `read_declarations` parsing each piece from its tokens (`syn::parse2`) instead of printing them and parsing the text | 200, 227 and 206 | 181, 210 and 196 | 103 | 0 |

Lexing and refusing a cfg it cannot read took 95 to 110 ms of `read_declarations`.

None of the 787 tracked Rust sources begins with a byte order mark or `#!`, and 9 of the 284 outside the test paths
hold `/*` (`head`, `grep`, 2026-12-11).

## What it says

On 2026-12-11, on the 14900K, with these sources: the guard of names spends almost all of its time in its scanner, which
optimised code runs ten times faster; the guard of defaults spends about half in syn's parse, which is optimised
already, and a third in a second lex and in comment lines built of characters, which the first two prototypes cut by a
quarter of the check with the same findings on every source; the check of test modules gains 5 to 10 in a hundred of
`read_declarations` from parsing tokens it already has. Nothing here says what an optimised `repo_rules` costs to
compile.

## After the change (work 976)

On 2026-12-11. The change is in `crates/repo_rules/src/names.rs` and `silent.rs` (commits b90f68408 and 2cb5d3c9f on
the work's branch); no profile, manifest or dependency changed. What was done to each phase of the tables above:

- The scanner of names reads bytes. It acts only at the bytes that begin a comment, a literal or a bracket, passes a word
  whole, and finds the end of a comment or a literal by the standard library's search. Each file the guard reads is read
  once, the text kept beside its scan. A token of a literal is looked up among the names only where the result can be
  reported.
- `scan` lexes a source once, as `syn::parse_file` prepares it, parses the file from those tokens (`syn::parse2`) and
  blanks the comment lines on bytes, looking for block comments only in a text that holds `/*`.
- `read_declarations` parses each piece it keeps from its tokens.

### The same results as the readings they replaced

The harness, `source-guards-cost-measured/equal.patch` (applies to 2cb5d3c9f; never merged), holds each reading it
replaced under an `old_` name and runs both on every source. Run 48940427999 (commit 48e494835, on 2026-12-11), 20 tests,
the 11 that compare all passed:

| Comparison | Inputs | Differ |
|---|---|---|
| names, `Scanned` of each source | 789 Rust and 261 page sources | 0 |
| names, the same cut at 11,550 places | the same sources, each cut at 3 or 4 places, in twelfths of its length | 0 |
| names, the same on random strings of the marks | 150,000 strings of 1 to 40 pieces, read as Rust and as the page's code | 0 |
| names, `faults` and `named` | every source, the names being every token of every literal | 0 |
| names, `numbers()` | the sources the guard reads, against the old reading | 0 |
| defaults, `scan` | the 288 sources the guard reads: as they are; with their reasons made to say nothing (1,229 places then lack a reason); with an unclosed string added, so that they do not lex; with `fn (` added, so that they do not parse; and 15 samples with characters outside ASCII | 0 |
| defaults, `comment_lines` | 191 sources with a finding, 209,473 lines: whether each line holds a reason, and its text (exactly where the source's line is ASCII, otherwise with each run of spaces made one) | 0 |
| test modules, `read_declarations` | the 105 sources the prefilter passes | 0 |

Beside these, a source with a byte order mark and one with a shebang line before it were read by both: 0 of 288 differ in
each. Of the random strings, those on which the old scanner panics are not compared.

The harness reports a difference where a reading is wrong (run 48940425071, commit a4eb55d77, three one-line edits to
the code: the names scanner's `line` gives one line too many, `comment_lines` returns no text, and `read_declarations`
drops the modules of each piece). All 11 comparisons failed; the cut places, for one, said 3,327 of 4,200 differ.

Each of the four tests added to `names/tests.rs` fails on a commit with the mutation it is written for, and passes on
the others:

| Test | Mutation | Run |
|---|---|---|
| `a_character_outside_ascii_is_one_character_between_its_quotes` | the end of a character literal read one byte on | 48940103405 |
| `a_string_with_characters_outside_ascii_keeps_them_beside_its_escapes` | a run of a Rust string copied by byte indexes taken as character counts (the first test fails here as well) | 48940105845 |
| `a_backslash_before_a_character_outside_ascii_in_the_pages_code_takes_the_whole_character` | the page's backslash takes one byte | 48940112039 |
| `a_key_with_a_character_outside_ascii_in_the_pages_code_is_one_key` | identifier characters judged as ASCII alone | 48940108785 |

The testing of the work added seven more tests with characters outside ASCII (commit 26ed68890): five of the names scan
and two of the guard of defaults. Each was shown to fail on a commit with one edit of the file it tests that breaks what
it is written for. The commits were made off the branch's head (91d6ace33 for the names scan, 4e2ab0bb8 after it) and
never merged. A run named the tests of the file it edited, and in each row only the tests listed failed. The same
tests pass on the head: runs 48953259481 (18 of 18, the seven among them), 48953106279 (the names scan, 9 of 9) and
48953391214 (the guard of defaults, 5 of 5).

| Test | Edit | Run | Tests that failed |
|---|---|---|---|
| `the_string_literals_the_scan_reads_are_those_the_rust_lexer_reads_in_text_and_line` | the end of a character literal read one byte on (`Some(_) if self.byte(quote + 2) == Some(b'\'') => quote + 3`) | 48953115372 | it, and `a_character_outside_ascii_is_one_character_between_its_quotes` |
| the same | the runs of a Rust string copied by `text.extend(self.text.chars().skip(run).take(i - run))` | 48953109097 | it, and the two tests of the table above on characters and strings |
| the same | the line table built from the character offsets of the line ends | 48953111650 | it, and the line test below |
| `a_template_in_the_pages_code_with_characters_outside_ascii_reads_its_code_to_its_own_brace` | a template's text built from its bytes, each taken as a character, at its three places | 48953121834 | it alone |
| `a_regular_expression_after_white_space_outside_ascii_opens_no_text_and_a_division_after_a_word_is_none` | `is_ascii_whitespace` for `is_whitespace` where `regex_begins` passes blanks | 48953118559 | it alone |
| `a_literal_after_lines_with_characters_outside_ascii_is_on_the_line_its_line_ends_count` | the line table built from the character offsets of the line ends | 48953111650 | it, and the first test |
| `a_key_of_an_object_in_the_pages_code_holds_the_characters_outside_ascii_of_its_name` | identifier characters judged as ASCII alone | 48953470028 | it, and `a_key_with_a_character_outside_ascii_in_the_pages_code_is_one_key` |
| the same | `is_ascii_whitespace` for `is_whitespace` where `key_begins` passes blanks | 48953473295 | it alone |
| `a_text_that_looks_like_a_reason_gives_none_in_a_literal_or_a_block_comment_wherever_it_stands` | block comments blanked only where the text holds `/*!` | 48953388617 | it, and `the_text_of_a_block_comment_is_no_reason_whatever_it_holds` |
| the same | `offset` of a literal's start taken as a byte where the line holds characters outside ASCII | 48953386113 | it alone, by the panic of `comment_lines` that the blanked bytes are no UTF-8 |
| `a_shebang_line_that_holds_what_no_lexer_reads_is_left_out_with_its_byte_order_mark` | the byte order mark not left out | 48953397125 | it alone, on its second text |
| the same | the shebang line not left out | 48953394639 | it alone, on its three texts |

Each failure said what the edit does: the lexer test lists the strings the scan read wrongly and the lines they were
on; the template test reads `Ã©${}` for `é${}`; the regular expression test reads an extra string `é` before `y`; the
line test reads line 5 for line 4 in the page's source; the key test reads no key where `aé` and `é_b` stand; the
reason test finds no default without a reason where a `//` stands inside a block comment; the shebang test is refused
with "it does not parse".

### Instructions on the NUC (decisive)

The declared measurement `test-instructions` counted the four tests twice, 6 rounds each, with the same four names.
Millions of user-space instructions of each test's process and the programs it starts, the median of the rounds. A
run's base is the main commit its candidate's change began from (the engine says it in the run's result).

Run 48941314104: candidate 2cb5d3c9f, base 1c2b41e88.

| Test | Base | Twin of the base | Candidate | Candidate over base |
|---|---|---|---|---|
| `names::no_source_names_a_cell_line_group_or_block_of_a_flow` | 14,315.27 | 14,315.28 | 2,322.99 | 0.162 |
| `names::tests::no_source_writes_the_number_of_a_work_or_an_item_into_a_sentence_by_a_place_that_names_nothing` | 11,169.52 | 11,169.52 | 874.23 | 0.078 |
| `silent::tests::no_source_takes_a_failed_or_missing_value_for_a_default_without_saying_why` | 16,313.06 | 16,313.06 | 10,567.55 | 0.648 |
| `silent::tests::every_test_module_is_a_declared_test_path` | 2,733.64 | 2,733.64 | 2,600.26 | 0.951 |

Run 48945598236: candidate 75510140f, base 8c190bb7d.

| Test | Base | Twin of the base | Candidate | Candidate over base |
|---|---|---|---|---|
| `names::no_source_names_a_cell_line_group_or_block_of_a_flow` | 14,326.54 | 14,326.54 | 2,324.48 | 0.162 |
| `names::tests::no_source_writes_the_number_of_a_work_or_an_item_into_a_sentence_by_a_place_that_names_nothing` | 11,179.53 | 11,179.53 | 874.96 | 0.078 |
| `silent::tests::no_source_takes_a_failed_or_missing_value_for_a_default_without_saying_why` | 16,329.71 | 16,329.71 | 10,575.81 | 0.648 |
| `silent::tests::every_test_module_is_a_declared_test_path` | 2,735.68 | 2,735.67 | 2,601.68 | 0.951 |

The four together fall from 44,531.5 to 16,365.0 million, to 0.367, in the first run, and from 44,571.5 to 16,376.9,
to 0.367, in the second. In the first run a twin is within 0.000001 of its base and the six rounds of a candidate within
0.00005 of their median. In the second a twin is within 0.0000003 of its base (over it: 1.00000002, 0.99999997,
1.00000003 and 0.9999997, in the order of the table), and the engine's interval of each candidate over its base is one
value to two places (-83.78, -92.17, -35.24 and -4.90 parts in a hundred off 1). So each count is far inside the 1 in a
hundred the measurement judges to. Each ratio is the same to three places in the two runs, though their bases differ by
0.1% of the sources.
The second candidate's code is the first's but for two lines of a doc comment of `read_declarations`
(`git diff 2cb5d3c9f 75510140f -- crates/repo_rules crates/wf-agents/src/tests/names.rs .config`). The guard of defaults
keeps about two thirds of its instructions. The phase table above puts about half of its time in syn's parse, which CI
builds optimised already; that the instructions that remain are mostly there is a guess, not measured.

#### The head of the work is not counted itself

The work's head at c27e0d01e (main at d8f418510 merged in) was not counted. Its `crates/repo_rules` and
`crates/wf-agents/src/tests/names.rs` are the second candidate's, byte for byte (`git diff 75510140f c27e0d01e` over
them is empty); `.config` differs by the group `page-sources` that main added (8 lines of `.config/nightly.toml`), which
none of the four tests reads (`grep nightly` over `crates/repo_rules` and `crates/wf-agents/src/tests/names.rs` finds a
comment only). The request for the counts of the head was refused by the engine, on 8e5541f and again on 34ff86582,
saying: "Nothing was run: the measurement test-instructions may run on nuc, where it must take the machine's gate, and
its declaration has no input that holds {gate}, by which the engine tells the workflow to take it. Nothing was pushed."
The cause: since PR775 the engine tells the workflow to take the gate of each self-hosted machine its installation's
settings do not name engine-only, and refuses a measurement that may run on such a machine and holds no `{gate}`
input (`takes_the_gate` in `crates/carry/src/host/github/machines.rs`, the refusal in
`crates/carry/src/host/github/fast.rs`). `test-instructions` holds none, since PR775 took the NUC as engine-only, so
the settings the engine read do not name the NUC. That is inferred from the refusal and the code: the settings are not
in the repository. Naming the NUC engine-only is the installation's (`docs/installing.md`, "A machine only the engine
dispatches to"), and no change to the repository mends it.

What the growth of the sources since the bases can do to the ratios. Bytes by `git ls-tree -r -l`: the `.rs` files
under `crates/`; of them those under a crate's `src/` with no `tests` directory or `tests.rs` in the path, which is the
Rust the guards of defaults and of names read, near enough; and the `.ts` and `.tsx` files under `client/src/` whose
paths hold none of `test`, `fixture`, `mock` and `fake`, which is the page code the guard of names reads, near enough.

| Base | `.rs` under `crates/` | Of them, under `src/` and no tests | The page's code |
|---|---|---|---|
| 1c2b41e88 (first run) | 18,988,161 (787 files) | 10,500,560 | 1,944,923 (115 files) |
| 8c190bb7d (second run) | 19,010,156 (787 files) | 10,509,880 | 1,945,144 (115 files) |
| d8f418510 (the head's base) | 19,225,367 (790 files) | 10,595,028 | 1,967,237 (116 files) |

From the second run's base to the head's the Rust under `src/` grew 0.81%, all the Rust under `crates/` 1.13% and the
page's code 1.14%. With the input growing by a share g and the new reading spending r times the old one's instructions
on the added bytes, a ratio q becomes (q + g r) / (1 + g). It passes its limit only where r is above about 40 for the
guard of names (g = 0.86%, its Rust and page together), 32 for the numbers check and 26 for the guard of defaults
(g = 0.81%), and 5.3 for the test-module check (g = 1.13%, which reads all the Rust). The times of run 48940427999 below
found every reading faster than the one it replaced, summed over all the sources, so such an r is not expected; that is
an inference, not a count.

### Times on the 14900K (supporting)

Run 48940427999, three rounds, each source read by the old reading and the new one in turn, the one that goes first
swapped from a round to the next. The ratio is the new reading's time over the old one's:

| Reading | Sources | Ratio in each round |
|---|---|---|
| names scanner, Rust | 279 files, 10.5 MB | 0.087, 0.089, 0.088 |
| names scanner, page | 120 files, 2.0 MB | 0.170, 0.170, 0.174 |
| `scan` | 288 files, 10.5 MB | 0.716, 0.697, 0.694 |
| `comment_lines` | 191 files, 9.6 MB | 0.527, 0.526, 0.519 |
| `read_declarations` | 105 files, 3.5 MB | 0.914, 0.940, 0.950 |

The fast workflow's own time for each test, run 48939553886 on 2026-12-11 (b90f68408): the guard of names 0.179 s, the
numbers 0.084 s, the guard of defaults 0.813 s, the check of test modules 0.211 s. The comment of `names.rs` gives the
first; the group `sources` of `.config/nightly.toml` gives the range from the second to the third.

What compiling takes did not change: no manifest, profile or dependency moved.
