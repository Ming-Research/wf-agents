# Which turns the model service stops as `reasoning_extraction`

Measured on 2026-12-15 from the engine's own records (`store.sqlite`) and the saved streams of every round
(`rounds/<work>/<run>-<round>.stream.jsonl`). Question: do the words the flow sends (a new session's first message, the
message that returns a `run_tests` result, the system prompt) make the service stop a round as a request for the model's
reasoning, and did the engine started at 18:01 UTC on 2026-12-15 make it more frequent?

Every figure below is printed by `research/reasoning-refusals-measured.py <data directory>` (a read-only recount, about
13 s; it starts `rg` once, because reading the 13 GB of streams in Python takes minutes). The data directory grows, so
a later run counts a little more than the figures here, which are the run on the day of the last commit of this note.

## What was counted

- A refusal is a `message_delta` of a stream whose `stop_reason` is `refusal`. 218 of them lie in the saved streams of
  133 rounds (the files of forks were left out). A try is a row of `ran`.
- A pause by this cause is a row of `pauses` whose reason holds ``Details: `[reasoning_extraction]` ``: 19 rows, all at
  I1, over 17 works (the person's own pause of W1069 repeats the cause and is not counted).

## Findings

1. What the service stopped is the model's own response, not a message the engine sent. In all 218 stopped messages the
   message holds a thinking block and no text (217; one holds a tool call too), and the stream's first note reads
   "Opus 5.5's safeguards stopped the response above". What a stopped message answers: the result of a command the agent
   ran (183), the program's own sentence "Your response above was stopped by a safety classifier ..." (31), the engine's
   message of the round, as the round's first turn (4: W467 run 25, W857 run 13, W868 run 21, W877 run 4, each with a
   session context of 173,000 to 289,000 tokens, thinking 4,600 to 71,600 tokens, and the program's retry went on).
   The last stopped message of each of the 19 pauses answers a command's result or the program's sentence.
2. W1069 (run 8, round 1) and W1229 (run 12, round 1) were not first rounds of a new session. `said_sessions` gives both
   runs the session id of their line's earlier runs, and `sessions` holds no row for either work. W1069 answered the
   engine's message with six turns that ran commands; its seventh turn, answering a command's result, was stopped at
   about 4,400 thinking tokens, and the program's retry (turn 8) at about 6,400. W1229's message holds the `run_tests`
   result; the agent answered it with a `git log` command (turn 1); its next turn, answering that result, was stopped at
   about 2,950 thinking tokens, and the retry (turn 3) at about 9,300. The script lists these turns.
3. The stopped turns are long thinking. Messages of Whitefoot items on Opus 5.5 at effort `xhigh` in I1 (12-08, 12-10,
   12-15), by the thinking tokens the stream estimates for the message:

   | thinking tokens | messages | stopped |
   |---|---|---|
   | 0 | 7,091 | 0 |
   | 1 to 999 | 13,079 | 2 |
   | 1,000 to 2,999 | 1,898 | 8 |
   | 3,000 to 5,999 | 653 | 14 |
   | 6,000 to 9,999 | 327 | 36 |
   | 10,000 to 19,999 | 333 | 61 |
   | 20,000 to 39,999 | 175 | 46 |
   | 40,000 and over | 164 | 33 |

   A stopped message ends where it was stopped, so its estimate is a lower bound. At effort `high`, Whitefoot items on
   Opus 5.5 (all cells, same days) had 51 messages over 5,999 thinking tokens and none was stopped, and 2 stopped among
   8,814 messages under 6,000.
4. The stops sit in one combination. Tries stopped at least once, by project, cell, effort and model (all rounds kept):

   | project | cell | effort | model | tries | stopped |
   |---|---|---|---|---|---|
   | Whitefoot | I1 | xhigh | claude-opus-5-5 | 3,549 | 124 |
   | Whitefoot | R1 | high | claude-opus-5-5 | 1,398 | 3 |
   | Whitefoot | R2 | xhigh | claude-opus-5-5 | 138 | 2 |
   | Whitefoot | D1 | xhigh | claude-fable-5-2 | 391 | 1 |
   | Whitefoot | I1 | xhigh | claude-sonnet-5-5 | 1,870 | 0 |
   | Whitefoot | other cells | high | claude-opus-5-5 | 3,481 | 0 |
   | wf-agents | I1 | xhigh | claude-opus-5-5 | 547 | 0 |
   | wf-agents | I1 | xhigh | claude-sonnet-5-5 | 6,191 | 2 |
   | Firn-wf | I1 | xhigh | claude-sonnet-5-5 | 620 | 1 |

5. The 18:01 UTC engine did not make it more frequent. Whitefoot I1 on Opus 5.5 at `xhigh`: tries stopped by day:
   11-25 to 12-04: 0 of 683; 12-05: 1 of 69; 12-06: 1 of 205; 12-07: 5 of 827; 12-08: 54 of 1,199; 12-10: 43 of 224;
   12-12: 0 of 49; 12-15 before 18:01: 17 of 226 (7.5%); 12-15 from 18:01: 3 of 54 (5.6%). The stops come in spells
   of days, and the two rates of 12-15 are alike.
6. The program retries once after a stop. 19 pauses lie in the 133 stopped rounds; in the others the retry went on.
7. The thinking text is kept empty in the stream (`"thinking": ""` with a signature), so what the thinking held when
   it was stopped cannot be read from the records.

## What this does and does not show

- Shown: no message of the flow was the stopped one; the spells do not follow the engine's start; the stops follow long
  thinking by Opus 5.5 on the Lean proof work at `xhigh`.
- Not shown (guess): that the length of thinking, or the effort, causes the stops. Effort and length move together in
  this data, and the content of the thinking is not kept. A cause is confirmed only by removing it, for example by
  running the same work at effort `high`, which no round of this data did for I1.
