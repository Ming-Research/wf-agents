# When a fork gets the question in its only message

For engineers checking #1369. Keep this until a check of the installed change replaces the comparison below.

## What the two receipts establish

The table pairs each requester's `fork_runs` entry with the target's `fork_began` and next `forked` for the
same run and round. The end just precedes the receipt and the price rounds to the amount on that receipt.
Both starts were on launch 42, build `616a3d525aa68f3e668ac8103a689a41d22c7afd` (`moments`, `launches`).

| Requester and call | Entry | Target, run, round | Start number | Entries | Output tokens | USD |
| --- | ---: | --- | ---: | --- | ---: | ---: |
| #1365 call 3 | 208 | W953, 1774, 1 | 1 | 12011–12012 | 65 | 1.829888 |
| #1366 call 13 | 270 | W1265, 112, 1 | 3 | 786–787 | 57 | 0.906856 |

Both receipts report a model call for the question and no outcome. Both source rounds ran with Codex,
`gpt-6.3-astra`, high effort (`ran`). On that build this reply requires enough completed messages and
parseable JSON with neither kind present as an object after conversion. See `Inner::forked` in
`crates/carry/src/agents.rs`, `returned` in `crates/codex/src/read.rs` and `block` in
`crates/service/src/fork_tool.rs`. The tool's records do not expose the original stream. The saved answer
for a structured return is already converted. Neither the receipt nor the token count identifies the original JSON.

The same target and block as call 13 gave answers to calls 12 and 16 (entries 268 and 297). The questions
differ. Call 16 kept the proposed rule and changed how the question was asked. It cannot isolate any one change.

## What to try

Launch 42's `../agents/cost.toml` in `launch_flows` and `flow_files` opens with “The next message is a
question. Until it comes, hand in the smallest return the format allows.” The question ends with “Write
your answer in `outputs.{block}`. Where you have nothing to point out, say why there.”

* Guess 1. The opening can be read as requiring a minimal return now, even though the same message
  already asks for an answer. Ask a fork to identify which words govern when and where to answer and
  what else bears on that reading, without suggesting an interpretation. Only a reading that identifies
  the delay or conflict supports this guess. It cannot establish what an earlier fork read.
* Guess 2. The return form lets the smallest reply carry no answer. The flow's `top` requires one property.
  The Codex conversion in `crates/codex/src/strict.rs` makes each kind independently nullable, drops the
  property count and removes nulls on the way back. Two nulls would become `{}`. Check the actual form
  and the reader independently of the wording. A valid choice of kind alone still allows an omitted block.

Use W1265 run 112 round 1 and `testing` throughout. The session of W953 continued after the target
(`said_sessions`, entry 12019). Codex can fork only at the end. For the control, give the exact question
from call 13 again. For the proposed input, keep the question and destination sentence and omit the
opening. Ask about the reading again, then try the same task. Reject a reading that calls for waiting,
another tool or a reply outside the named block. Count an answer only if the block explains the reporting
rule and the bearing of earlier material on this round. Keep each failure and cost. A refusal before the
question cannot test either wording.

The installed tool takes a question and a block. It adds its own opening, so asking a fork to read a
replacement is a wording trial only. Check the actual bytes separately in the program's start test. Only
an installed run without the opening can test its removal end to end. A successful control means the
failure is not consistent on that input. This comparison cannot estimate a failure rate.

## What the forks showed

All six calls used the target and block above on launch 42. The entries in the second column are the
positions of the receipts in this work. The next two columns locate the spend in the target work.

| Call | Entry | Start | Entries | USD | Result |
| ---: | ---: | ---: | --- | ---: | --- |
| 1 | 138 | 9 | 820–821 | 0.926616 | Identified the conflict in the installed message and answered in the requested block. |
| 2 | 142 | 10 | 822–823 | 0.944976 | Answered the original question, including the difference between earlier reports and new evidence. |
| 3 | 158 | 11 | 824–825 | 0.911056 | Asked to read the proposed message in quotation marks. The outcome omitted the block. |
| 4 | 174 | 12 | 826–827 | 0.914928 | Asked to read the message after a divider. The outcome omitted the block. |
| 5 | 190 | 13 | 828–829 | 0.918384 | Asked to read the message from the start of the question. The outcome omitted the block. |
| 6 | 207 | 14 | 830–831 | 0.944656 | Identified the task and applied the rule to earlier reports and this round's evidence. |

Call 1 read the instruction to wait as still in force literally, and saw the question in that same
message. This supports guess 1. Call 2's request matches #1366 call 13 exactly, down to the text in
`fork_runs`. The same request can succeed. Calls 3 through 5 each reported a model call and an outcome.
They gave no reading. These failures demonstrate the limit in guess 2 even when the model chooses
the right kind of return.

In call 6 the text after the divider matches the original question exactly. The program still supplied
the old opening, and the trial added an instruction to answer now and identify the task. This checks
that the task can be answered with the proposed text. It cannot isolate the effect of omitting the
opening. The six calls cost $5.560616 in all, including $2.744368 for the three missing blocks.

## Which change addresses the conflict

The carrier already appends the destination to the question before handing it to the program. On
launch 42 the Codex start joined the opening to that question and expected one result. Giving it just the prepared
question removes the contradictory instruction without adding words. Claude gives the opening a
separate turn and expects two results. The earlier [Claude trial](fork-cache-shared-history.md)
found that later forks read the common first request from the cache. Keep that turn for Claude.
The [Codex trial](codex-trials/t9_engine.py) gave a fork a single direct question and got
[a structured answer](codex-trials/results/t9/fork.json) in an observation. That checks transport
only. An observation cannot substitute for the requested block here.

The [saved strict form](codex-trials/results/t9/engineer-form-strict.json) requires both names but
allows each value to be an object or null. It also allows null outputs. The
[Structured Outputs guide](https://developers.openai.com/api/docs/guides/structured-outputs)
requires an object at the root, rules out a root `anyOf` and permits one in a property. A required
wrapper could hold two closed alternatives, each requiring just its own kind. It would change the
wire form and inverse conversion across a session, while leaving the requested block optional.
No trial here ran such a wrapper.

There is a separate boundary at the reader. The ordinary round check in
`crates/carry_base/src/returns.rs` reports `AsksAndWorks` for both kinds together. On launch 42,
`block` checked for tools only when the outcome was absent or not an object. An outcome containing
the requested text alongside a tools object therefore passed that branch in the reader test on
`62d3dc855ba833d51f45d8bc23e080817134ce33`. Neither original receipt showed a mixed return.

On the installed change, reuse the question, target and block of #1366 call 13 if that round remains
available. Check the receipt for an answer applying the rule, and the target's records for its cost.
Keep a missing block or a missing outcome as a failure. If the session cannot be forked, a different
round can check delivery only. It cannot stand in for this comparison.
