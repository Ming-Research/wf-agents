# Showing the project's own programs in what the owner reads

For #1474 and its reviews. Keep this record, and `writing-with-examples-trials.md` beside it, until the owner-reading words in `flow/agents/return/return.toml` next change, with this version in Git.

## Question

Plans, questions, conclusions and the architect's backgrounds and talks are read by a programmer who knows what the project is for but has not read its code. Two faults were seen in real rounds:

- W1186 run 41 round 1 wrote a plan that began "before the join and after an unbound spawn, the division and call preconditions were wrongly proved". It showed no program, so the reader had to imagine one.
- W1454 run 32 round 1 listed Git file-loss cases in prose, with no case the reader can trace.

The `plan_owner` words said "Use none of the code's names", which writers could satisfy by leaving out the project's own programs too. Nothing else asked for an example.

## What was changed

- The words sent once, with the list of what a cell returns, to every agent cell that writes a block the owner reads (`[outputs].owner_reads` in `flow/agents/return/return.toml`) now ask for the smallest real case of what the project's users write or run, in a code block, with what it does now and what it should do; sketches marked; designs explained by parts, gains and costs; how a change is carried out left out; only what the reader needs, each thing once.
- The `plan_owner` words say that how the change is carried out belongs in `plan_agent`.
- The architect's writing rules, the question words and the page's copy of the engineer flow are as before the item. An earlier version of this item put separate example rules in the plan words and the architect's rules. Its plan for W1454 still carried engine-internal steps (locks, split index), so it was withdrawn.

Words as sent, counted by whitespace (the rule of `wf-agents flow situations`): `owner_reads` 40 before, 170 after; `plan_owner` words 29 before, 23 after. Agent cells that receive `owner_reads` (cells of `kind = "agent"` whose outputs include a shown block): engineer R1, D1, Q1, Q2, I1, P1, P2, T1, T2, T3, T4; study R1; architect L1, K1, P1. That is 15 cells. The engineer cells M1, M3, S1, the study cell S1 and the architect cells P2, S1 are engine cells and are sent nothing.

## Trials on the original rounds

The whole texts of every reading and sample are in `writing-with-examples-trials.md`. This section says what they are and what they showed.

The original rounds of W1454, W954 and W953 ran on Codex. On 17 December four forks were asked of W1454 32/1, W954 2370/1 and 2800/1 and W1186 41/1. Three returned "the account reached its usage limit" with no model call and a cost of $0.0000. The fork of W1186 run 41 was refused because a later attempt followed and Codex forks only at a session's end. The limit lasts until 23 December (O4882). O4882 also records that no tool yet puts new words into a round's real input for another program.

**Forks (real sessions, Claude).** Rounds of this work run on Claude, so four were forked: a verdict round (run 223, T1, `review_ok`), a plan-review round (run 218, P1, `plan_ok`), a question round (run 220, Q1, `more_words`) and an I1 round that wrote `protected_changes` (run 225). Each cost $0.07 to $0.13 and read 99% of its first request from the cache. Each quoted the sentences it could read another way and wrote a sample under the new words. All four named the same sentence as the one real risk, "Leave out how a change is carried out: the code that does it (its files, types, functions and calls) ...": a stricter reader could drop the file and line a verdict's point is about, or the path and the cell names in a protected-change reason. All four read it as the code that carries the change out and not the file a point or a protected reason is about, and their samples kept file, line, cells, real rounds and the account of the trial. The question round kept the `ask`, `does` and `follows` slots and its sample dropped history and repeated figures. Their reading is that the words govern what is marked "the owner reads it" (the verdict's `why`, the question), not the review points. No sentence was changed.

**Other program (Claude subagents outside the engine).** For the Codex rounds, a read-only Claude subagent was given the new words, the original text the round handed in and its facts, and was asked for a reading and a sample. They are not forks and did not see the round's real input. The original of W954 2370/1 and 2800/1 could not be read back; the stored text of the item stands in (the background of #1386, and for #1282 the plan with its question and answer). Results against the originals:

- **W1454 plan.** A command block marked a sketch with now and wanted results; the shared checkout and the independent repository compared on the `merge.default=union` conflict by cost and gain; the rule limit and stop conditions kept; split index and sparse checkout named once; no order of lock, check and write; longer than the 645-character original.
- **W1186 plan.** The `gate` program with what the checker does and should do; the two ways compared by gain and cost in a table; the loop and scope statements kept; no Rust, no loop program shown.
- **#1386 background.** One Whitefoot sketch of `Pair<u8, n>()` and `Pair<n, u8>()` with the model's recorded result; every decision, the exclusions and the manual part kept; no gains or costs added because the original states none; no Lean or Rust; longer than the original by the sketch, the headings and the plain-word glosses.
- **#1282 plan.** Two Whitefoot lines for `Array` marked a sketch; the premise in plain words; the recorded answer with gain and cost; the cache choice and its cost; no Lean; about 1.6 to 1.8 times the original by its own count. The sketch used capacity 4 where the stored texts say capacity 1: a flaw of the trial, not corrected.
- **#1387 background (W953 2116/1).** About the original in length, all figures and times kept, no code.
- **Clashes.** Read against the question words, a verdict's `why` and `protected_changes`, no outright clash; the protected-change rule is the one with real risk. The subagent offered an optional guard sentence ("A part that another instruction requires, such as a path, a cell name or a trial, stays."); the four forks read the sentence without it, so it was not added.

## What the earlier drafts showed

A first wording that only said not to explain through the implementation's code gave samples for #1186 and #1454 that carried the engineering plan's steps, checks and Git internals, several times longer than the original plans. The added requirement to give only what is needed to see the problem and judge the choice, each thing once, answers that.
