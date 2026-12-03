# Words that tell where a version already in the session is: a fork trial on W274's round 208

Measured on 2026-12-03 with `wf-agents fork` on W274, run 207, 20 forks, about $1.4 in all.

## Question

In W274 round 208 the cell R1 (haiku-5-5) was sent `plan_doubts` version 62 as a heading only ("already in this
session"). Its text was in the session: the return of round 207 handed it in, 335 characters. R1 searched for the words
"plan_doubts, version 62", found nothing, and asked the owner to send it again. Which words make a fork of the same
session answer the points of version 62 from its text?

The system prompt of every line says "So you can find each version in this session by its block's name and its number,
whether you were sent it or handed it in" (`flow/agents/how_you_work_here.md`). For a version the session handed in this
is false: the number is in the heading and in the `kept as` note, never in the text.

## What was compared

Each arm is the message of round 208 (the engine's `208-1.message.md`), five forks each, on the session as it stood at
the end of run 207.

| arm | the message |
|---|---|
| a | as it was sent |
| b | the new sentence for the system prompt in front of it, as "a correction to your instructions" |
| c | the two held headings (`tree` and `plan_doubts`) followed by "in an earlier message or in a return of yours (its text carries no number)" |
| d | the `plan_doubts` heading read "handed in by you in this session, in your latest return that handed in `plan_doubts`; its text is in that return" |

The new sentence of arm b, 37 words, as long as the 37 it replaces: "If this session has that version, a line says so
instead; its text, which carries no number, is in the message that gave it or your return that handed it in. The tool
`version` gives it again."

Success: the return answers the points of version 62 from its text (it names the Halo scope, `engine.wf` and commit
`6169a90`, which only the text holds). Failure: it says the text is missing, asks for it, or asks for a tool.

## Result

| arm | succeeded | failed |
|---|---|---|
| a | 0 | 5: four said it is missing or asked for it, one queried the store |
| b | 3 | 2: one queried the store, one said it is missing |
| c | 0 | 5: three said it is missing, two queried the store |
| d | 2 | 3: two said it is missing or asked, one queried the store |

The answers are kept by the engine as `207-1.fork.N.answer`: arm a is 1 to 5, b is 6 to 10, c is 11 to 15, d is 16 to 20.

## What it shows and what it does not

- The unchanged message shows the fault in all 5 tries, so the trial can tell a change from none.
- Arm b answers 3 of 5 and arm d 2 of 5; arm c, the clause in the heading alone, answers none. With 5 tries each, b and d
  cannot be told apart.
- The fork differs from round 208 in three things, and the direction of each on the number of successes is not
  measured. Its effort is `xhigh` where round 208 ran `high` (`207-1.entered.json` and `208-1.entered.json`). It refuses
  every tool, where R1 had Grep and searched the session file, which was the step that went wrong; with no tool the fork
  can only look in its context, which may raise the successes. Its form of return has no `version`, which the sentence
  of arm b names; a request for it counts as a failure here, and none of the 20 made one.
- Before the trial the plan said the arm built must fail in none of 5. No arm met that: b failed 2, c 5, d 3.
- Arm b puts the sentence in a message; a system prompt is weighed differently, and a fork keeps the session's own
  system prompt, so the sentence in the system prompt cannot be tried by a fork.
