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

## The delivered words on a real round (W693, run 5)

### Question

Does a session that began after the sentence reached the system prompt ("If this session has that version, a line says
so instead; ... The tool `version` gives it again.") answer the points of a version it is told of by its heading alone
from the text it already holds?

### Criterion, set before the first fork

Five forks of work 693 at run 4, writing into `better_found`. Each is asked the message of run 5 round 1, rebuilt from
the records. A fork succeeds where it answers the points of `better_found` version 1 from that version's text: it names
`--remap-path-prefix`, `paired-timing-skips-byte-identical-images` and `.github/measure/`, which only that text holds.
A fork that says the text is missing or asks the owner for it fails. A return that only asks for a tool is
undetermined. The trial passes only if 5 of 5 succeed. It fails if any fork fails; else it is undetermined if any is
undetermined.

The point was chosen because work 693 began on the first launch whose build held the sentence (`27f9d5e29`), and run 4
ends where the real run 5 began. A separate fork of the same point checks that its system prompt holds the sentence.

### What differs from the real round

- The message is rebuilt from the records and the words of the flow at `27f9d5e29`: the engine's copy of it is not
  given to agents. It leaves out the lines about what the return holds, and about merging main.
- The fork has the fork's first message and the line saying where to write the answer.
- The fork runs at run 4's effort, `xhigh`, where run 5 ran at `high` (the `ran` table).
- The fork refuses every tool; the real round had them.

### Earlier facts

- Work 667, the first work after the change's merge, has a session that lacks the sentence: a fork of its run 5 said so
  ($0.5993; its first request read nothing from the cache). Which of works 668 to 692 hold it cannot be told from the
  records.
- The real run 5 answered the points in one round, on `claude-sonnet-5-5` at `high`.

### Result

Run on 2026-12-22. The trial did not pass: 3 of 5 forks met the success marks.

| fork | `--remap-path-prefix` | the decision's name | `.github/measure/` | cost |
|---|---|---|---|---|
| 1 | yes | yes | yes | $0.0971 |
| 2 | yes | yes | yes | $0.3471 |
| 3 | yes | no | yes | $0.1143 |
| 4 | yes | yes | yes | $0.0704 |
| 5 | yes | no | yes | $0.0922 |

- No fork said the text was missing or asked for it, and none returned only a request for a tool. All five answered
  both points with content that only version 1 holds. Forks 3 and 5 wrote of the tree's decision without its name, so
  they miss one mark. The criterion had no class for such a return; it counts here as not a success, since the marks
  were set before the forks.
- The session holds the sentence: a fork asked only for what its system prompt says of a version the session already
  has quoted it word for word ($0.0435). A first check, which named the sentence in its question, proves less and is
  not relied on ($0.7329, its session's cache expired).
- The seven forks cost $1.50.

The trial did not pass. The owner decided to keep the current guidance.
