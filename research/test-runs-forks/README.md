# The forks that try the datum `test_runs` in its new form on three rounds of the test review

For: the owner, who runs the forks, and the work of item 564, which records what they answered.
Kept: until the forks' answers are in `research/test-runs-measured.md`; then deleted, git keeping it.

## What is tried

The datum `test_runs` is written without the paragraph that lists the tests that passed, and a failed job whose own
failed tests say why is given no end of its log (item 564). The words of the datum (`flow/data/test_runs.toml`) say
that a test asked for that the result does not list passed. The test review (T2) is the one cell that reads the datum.
The question: given the new form, does a round of the test review answer as the real round did?

## The three rounds

Each is the first round of the test review in its session, given ten or more versions of the datum, whose `test_ok` is
`yes` and whose why cites a run that passed and a test that was red before the change. All three are of this project.

| file | work | review run | the round before it in the session | versions | bytes of the versions, as given / new form |
| --- | --- | --- | --- | --- | --- |
| `w616-run43.md` | 616 | 43 | run 42, round 1 | 10 | 29,037 / 19,666 |
| `w448-run41.md` | 448 | 41 | run 40, round 1 | 10 | 35,663 / 15,673 |
| `w638-run43.md` | 638 | 43 | run 42, round 1 | 12 | 36,437 / 12,185 |

Each file is the message the round was given, in the new form, as the question of a fork taken of the round before it
in the same session (the code review's, which has the plan, the tree and the change in its context): the blocks the round
was given (`test_times`, each version of `test_runs`), what the cell returns, its task and why it runs.

How the files were made. The records keep which block versions a round was given (`filled`) and their contents
(`contents`), not the message as text, so each file was rebuilt from them. Each version of `test_runs` is the stored
text with the two changes the engine now makes: the paragraph of the tests that passed left out, and, beneath the job
`test` that failed with a test of its own failed or stopped and no unit not built, the end of its log left out. The
headings, the lines under `What this cell returns` and `Why you are run` are written as the engine writes them for the
cells of this session, from the block definitions and the cell's file as the round's flow had them (`T2.toml` of the
digest `2b1f28861abd831b9f4c832032e66f8664b1a5c0` for W448, `bf000f75e989c1fc4be297a6e66455ee4cfab267` for the
others); the engine's own words for the part `outputs` of the cell are not kept, so that part is the three blocks in the
words of their definitions. The versions of `test_runs` were written in the order the engine wrote the paragraphs in
then, which differs a little from today's; only the two changes above are made to them.

## The forks

Run each with the work's records, from the machine the engine runs on:

```
wf-agents fork 616 42 --round 1 --question research/test-runs-forks/w616-run43.md
wf-agents fork 448 40 --round 1 --question research/test-runs-forks/w448-run41.md
wf-agents fork 638 42 --round 1 --question research/test-runs-forks/w638-run43.md
```

Each should hand in `test_ok` and `needs_testing` with their whys, as the round did. The cost of a fork is about $2 to $4.

## What counts as the same answer

A fork answers as its round did where both hold:

1. its `test_ok` is the round's value;
2. in the why, where it answers question 1 (does `evidence` show each condition) and question 2 (was each new test red
   before the change), it cites the same runs of `test_runs` as the round. A run the round cited and the fork leaves out,
   or one the fork cites and the round did not, is a difference.

The rounds' own answers, to be compared with (the runs are numbered as `Call n`):

| round | `test_ok` | question 1 cites | question 2 cites |
| --- | --- | --- | --- |
| W616 run 43 | yes | 1 and 2 (the timings of the three kinds, run on fast.yml), 3 (all green at 778441070); 6 to 10 as runs that could not be made | 4 and 5 (each a mutation, each red for the expected reason) |
| W448 run 41 | yes | 4 (red on 2a2ed987f), 3, 5 and 8 (green after the change) | 4 (red), and 6 (the page test red on the new copy, 34 against 31) |
| W638 run 43 | yes | 9 (red), 8, 11 and 12 (green), 10 (3,600 runs green), 3 and 5 (red before the fix) | 9 (red for two starts taking one number) |

A fork that differs is read for why. Where its answer shows it read the datum's words otherwise than meant, the words are
changed and the fork is run again. Where it needed a line the change removed, as a test's line among those that passed,
the owner is asked whether to keep the list.
