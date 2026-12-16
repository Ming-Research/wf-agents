# Where the page's guard and the test of the old numbering spend their time

For: the work of item #1350, which makes the store's test
`a_file_with_a_version_of_the_old_numbering_is_given_the_names_the_migrations_of_that_version_had_done` faster; the
work of item #1356, which makes the page's guard of its sources (`client/src/guard/page-sources.test.ts`) read
TypeScript's own tree; and their reviewers.
Kept: while the guard reads the page through ESLint; the readings of the test are of the test as it was, opening seven
old files, and its readings after the change of item #1350 are at the end. Each of the two works adds its readings
after its change here, under its question below, and a later work that changes either again deletes the file or
measures again.
Written: 2026-12-15.

## What was measured, and how

The readings below are exploratory: no criterion was written before them. They were taken by probe tests on commits made
off the work's branch and never merged, each named alone in a request of `run_tests` on 2026-12-15, so each ran in its
own fast workflow on its own runner of GitHub's (4 threads, Node 24.21.0, TypeScript 5.9.3, typescript-eslint 8.72.1,
ESLint 9.39.5). `page-guard-and-old-numbering-test-measured/phases.patch` is commit 600e960ed, on f8f128e19 (the page's
phases and the store's probe); `typescript-tree.patch` is commit 35d734abe on 600e960ed (the floor of a guard that
reads TypeScript's own tree). A request also runs the guard of defaults of its kind beside it; each probe waits first
(8 s for the page, 3 s for the store) so that it has ended. Times are milliseconds. A probe takes its rounds in one
process, the ways alternating, and fails with its readings so that the run's result carries them.

## The page's guard (runs 49702934369 and 49704205799)

136 sources, 2,328,650 characters in the first run (137 and 2,332,017 in the second, a probe's own file counted).

Warm, in the test's thread, each phase over every source (rounds 1 and 2; round 0 in brackets):

| Phase | ms |
|---|---|
| TypeScript's parse alone (`ts.createSourceFile`, no parents) | 120.5, 124.5 (297.1) |
| typescript-estree's `parse`, tokens and comments | 955.2, 975.2 (1,426.9) |
| the same without tokens | 808.4, 793.0 (861.1) |
| `parseForESLint` (the same and typescript-eslint's scope analysis) | 1,260.7, 1,234.9 (1,401.4) |
| eslint-scope's analysis alone, of typescript-estree's tree | 757.4, 696.3 (707.3) |
| ESLint's `Linter`, no rule, the guard's parser | 1,702.3, 1,660.2 (1,927.8) |
| the same, a parser of typescript-estree's `parse` whose scopes ESLint analyses with eslint-scope | 2,037.7, 2,087.5 (2,088.3) |
| the `Linter` with the three rules, as the guard | 1,921.2, 1,826.4 (2,028.7) |
| the same, the parser of typescript-estree's `parse` | 2,187.7, 2,166.9 (2,507.3) |

So of the guard's 1.87 s warm, TypeScript's own parse is 0.12 s; turning its tree into ESLint's (ESTree, with the
comments) 0.68 s; the tokens 0.16 s; typescript-eslint's scope analysis 0.28 s; ESLint's own work with no rule 0.43 s;
and the three rules 0.19 s. Cold, each in a worker of its own that loads its modules anew, alternating: the guard
3,064.0, 3,018.7 and 2,831.9 (its modules loaded in 328 to 345; typescript-eslint 220 to 235, ESLint 79 to 80); the
parser of typescript-estree's `parse` 3,257.1, 3,275.8 and 3,159.3. TypeScript alone loads in 163 to 178.

Both parsers found the same 7 places in the sources (the probe's own files) in every round, and, with all three rules on
every one of the page's 284 scripts, tests included, the same 7,981 findings (rule, line, column, end and message),
with no file that differs; two sources that do not parse were refused by both with the same message.

The floor of a guard that reads TypeScript's own tree and not ESLint's (`tstree.probe-floor.mjs`): each source parsed
with each node's parent set, every node walked (331,907), and the comments found as every `//` and `/*` outside a
literal of the tree (a string, a template's parts, a regular expression, the text of a JSX element) and outside an
earlier comment. Warm 178.3 and 164.4 (221.3); cold, alternating with the guard in the same run: the floor 513.2,
506.3 and 560.1 (TypeScript loaded in 151 to 164), the guard 2,621.0, 2,527.9 and 2,788.5. The comments it found are
those typescript-estree finds (type, start, end and text), 11,943 in the page's 286 scripts, with no file that differs.

## The test of the old numbering (run 49702938387)

104 migrations, 115 tables. The test's own phases, summed over its seven stops (0, 1, 19, 40, 47, 48 and 49 migrations
done), rounds 0, 1 and 2:

| Phase | ms |
|---|---|
| opening the old file by the store (copy, bridge, the rest of the chain, in one transaction) | 514.7, 510.3, 510.2 |
| the chain alone on a second copy, bridge included, in one transaction (not a phase of the test) | 490.0, 485.6, 485.3 |
| `VACUUM INTO` alone of a third copy (not a phase of the test) | 20.4, 19.9, 19.6 |
| bringing the file the copies are taken from, stop to stop | 27.3, 27.5, 27.6 |
| copying the file and putting the version back | 13.2, 13.0, 12.9 |
| the dumps, the shape and the names done | 76.1, 76.1, 76.1 |
| opening again and the dump after it | 19.4, 19.4, 19.4 |
| the new file opened and its shape | 13.9, 11.2, 10.8 |
| the first schema made in the file the copies are taken from | 1.3, 1.2, 1.2 |

The test's own work came to 665.9, 658.7 and 658.2. The openings are 77 in a hundred of it, and the chain 95 in a
hundred of the openings. One opening ran the chain in 80.6 to 84.3 from no migration done (104 to do) and in 60.8 to
61.7 from 49 done (the newer 55): the newer migrations cost about 1.1 ms each to an opening and the older 49 about
0.45 ms. So each migration added costs this test about 7 x 1.1 ms, one for each stop, and more as the schema grows.

## Questions for the two works, written before their measurements

1. The page's guard read by TypeScript's own tree (item #1356). Comparison: in the fast workflow, cold, each way in a
   worker of its own, the guard as it was (ESLint, typescript-eslint) against the guard as the work leaves it,
   alternating, three rounds each, on one commit; and, with every rule on every one of the page's scripts, tests
   included, the findings (rule, line, column and message) of both. Criterion: the new reading is taken where every
   script's findings are the same and the median of its rounds is at most 0.5 of the median of the guard's as it was;
   otherwise it is rejected.
2. The test of the old numbering opening two old files (16 and 49 migrations done) in place of seven (item #1350).
   Comparison: the test named alone in the fast workflow, three runs at the base and three at the head. Criterion:
   taken where the median at the head is at most 0.5 of the median at the base, and every wrong bridge or count the
   seven stops failed on fails the tests that remain (the work names each and shows it failing); otherwise rejected.

## After the change (item #1350)

On 2026-12-15, in the fast workflow on GitHub's runner of four threads, by `run_tests`. The change is in
`crates/store/tests/all/store/migrate.rs` alone: the test opens the old files of 16 and 49 migrations done in place of
those of 0, 1, 19, 40, 47, 48 and 49, and makes one dump less. The base is b5517b800 and the head is 8d27b6ae6 (the same
code but for the test); the second and third readings of each are commits with the tree of that one and a later parent
(`git commit-tree`), so that each reading is a run of its own. The test is named alone.

### The time

| Reading | Base (seconds) | Head (seconds) |
|---|---|---|
| first | 1.865 (run 49706147614) | 0.324 (49706157504) |
| second | 0.658 (49706421035) | 0.266 (49706428005) |
| third | 2.103 (49706425041) | 0.316 (49706432100) |
| median | 1.865 | 0.316 |

The head's median is 0.17 of the base's: the criterion of question 2, 0.5, holds. The base's second reading is the
smallest of the three by far and still falls short of the head's largest by a factor of two (0.658 against 0.324). A
fourth reading of the head, 0.457 s (run 49706206105), was taken beside three other tests and is not counted.

### That each wrong bridge or count the seven stops failed on fails the tests that remain

Each wrong version is one change to `crates/store/src/migrate.rs` on a commit made off the base (the test as it was) and
off the head (the tests that remain), never merged. Each cell says whether the tests failed, and the run.

| Wrong version | The test as it was, on the base | The changed test | `each_version_of_the_old_numbering_is_given_the_first_names_before_it_and_no_other` | `a_file_that_lacks_migrations_is_copied_whole_before_it_is_migrated` |
|---|---|---|---|---|
| M1: a name too many recorded | fails, 49706435720 | fails | fails | fails (run of the three: 49706458829) |
| M2: a name too few recorded | fails, 49706440483 | fails | fails | passes (49706462571) |
| M3: the table of the version not dropped | fails, 49706444288 | fails | fails | passes (49706466441) |
| M4: the set returned is every old name | fails, 49706448601 | fails | passes | fails (49706469907) |
| M5: the copy's number one too many | fails, 49706451883 | fails | passes | fails (49706473346) |
| M6: no copy at the last version | fails, 49706455334 | fails | passes | passes (49706477631) |

So each wrong version the old test failed on fails at least the changed test, and M1 to M5 fail two of the tests that
remain. M6 is held by the changed test alone, at its stop of 49 migrations done (`copies.len()` is 0 there), which is why
that stop stays. In M3 the old test fails in its own helper (`brought_before` brings the first-schema file through the
bridge, and the version's table is still there when the test puts the old numbering back), and the changed test fails the
same way at its first stop.
