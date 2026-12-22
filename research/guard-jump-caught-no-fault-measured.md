# Run guard: first prompts that jumped, and no fault behind them

Question: has the run guard's stop on a jump, where a round's first prompt rises past two lines of its cell's history,
ever stopped a round into which something was wrongly put, and what did its stops cost?

Data: the engine's records on 2026-12-22. The stops are the rows of the table `back` whose words are the guard's; what
they cost is in the table `spent`. The prompt of each call, what it read from the cache and what it wrote are in the
kept stream of each round (`rounds/<work>/<run>-<round>.stream.jsonl`).

## The stops

The guard stopped 22 rounds for a jump, which together cost $12.44. It judges the first call once that call has begun,
so the call was already paid for. All 22 rounds then ran again in a new session, which read its files again.

## Where the rise came from

The guard compared a round's first prompt with the last prompt its records held of the session.

| the rise | rounds |
|---|---|
| what the round before had written in its last call | 6 |
| the result of a tool the round before had read in the same answer as its return | 2 |
| what the round before had added before its connection broke off | 3 |
| back to a size the session had had already | 10 |
| not known | 1 |

- What a call writes, and what a tool gives back after it, is in the session's next prompt and not in that call's own.
  In the first row (works 738 run 71, 838 run 22, 861 run 12, 981 run 133, 859 run 10 and 1516 run 40) the last call
  before the rise had written most of it: 13,515 tokens of a rise of 14,783 in the first, 74,394 of 77,455 in work 859.
  Of work 1516, on Codex, no call is kept; its round before ended at the limit of its output, having written 143,720
  tokens, and the rise was 128,176. In the second row, work 1670 run 56 followed a read of a file of 130,438 characters
  and rose by 46,782 tokens; the other is work 1518 run 106.
- A round that broke off with its connection tells no context, so the guard compared with an older prompt. Against the
  true last call the three (works 479 run 36, 494 run 122 and 500 run 172) rose by 428, 1,004 and 294 tokens.
- In ten (works 687 run 92, 852 run 151, 994 run 38, 1029 run 226, 1060 run 211, 1320 run 19, 1387 run 85, 1524 run 157,
  1552 run 96 and 1554 run 68) the one round before had a smaller prompt than the round before it. The stopped round
  read from the cache what that earlier round's last prompt had held, to within 4 tokens. What it held was in the
  session already; why the one round between was smaller was not looked for.
- Work 493 run 76 missed most of its cache, and what it rose by was not found.

## What follows

None of the 22 was found to be a fault. What bounds a session's size is the program's own compaction, and what bounds a
round's cost is the budget of its work. A session that is full again as soon as it is new raises its own alarm.

What is given up: where content is wrongly put into a session, nothing stops the round on the spot.

What this does not show: the size of a rise and the cache tell where it came from, not whether every part of it was of
use.
