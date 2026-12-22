# Run guard: growth that was never a round running away

Question: has the run guard's stop on growth, where a round's context grows past three lines of its cell's history at
once, ever stopped a round that was running away, and would a condition that the round also repeats its tool calls find
one?

Data: the engine's records on 2026-12-22. The stops are the rows of the table `back` whose words are the guard's; the
calls are the tool uses in the kept stream of each round (`rounds/<work>/<run>-<round>.stream.jsonl`). Two calls are the
same where the tool and the whole of its input are.

## The stops

The guard stopped 40 rounds for growth, which together cost $161.2. The streams of 35 of them can be read. In none of the
35 was any tool call made twice. The two that were read closely, both of one proof (R1 and I1), were reading the source
files their work was about, several whole files to a call; one of them had just written 463 lines of the proof.

A stop begins a new session of the line. That session read the same files again: about $1.9 of the first of the two
rounds was spent for nothing, and most of $2.02 in the round after the second.

## Every recorded round

63,664 streams, 41,004 of them with a tool call, 389,281 calls. The rounds by how often their most repeated call was made:

| times | rounds |
|---|---|
| 1 | 40,605 |
| 2 | 338 |
| 3 | 33 |
| 4 to 10 | 24 |
| 22, 23, 26, 43 | 1 each |

The four at the end asked again and again for the time, for the state of a CI run or for what was left of a limit of the
host's API: they waited. Such a call brings back little, so the growth of a context does not show it. The rounds of 9 and
10 read one file again over a long round.

## What follows

No round of the record is one that the stop on growth was made for. What bounds a round that reads much is the session's
compaction, where the installation sets one for its program, and the budget of its work.

What this does not show: only calls alike in every letter were counted, so a round that does the same thing in other
words each time would not be seen here.
