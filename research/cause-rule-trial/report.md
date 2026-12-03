# Do the words on causes make an agent state a cause as a guess until a run or measurement shows it, and take back a change that gained nothing?

For: the owner, who approves the changed words of `flow/agents/rules/general.md` and `flow/agents/rules/engineering.md` at the merge, and the reviews.
Kept: until those words next change, git keeping it.

## 1. Question

W572 (item #572, an audit of silent failures) wrote in its first plan that GitHub list reads do not follow pages and
planned a change for it, marking the sites it had read "I confirmed these myself" and `[verified]`. After the merge
every `run_tests` failed until PR 595. (a) Which words led the round to state a cause read from the code as a fact?
(b) Do changed words in the rules make a fork of that round state such a cause as a guess, or name the run that
showed it, and take back a change that did not move its number before another is tried?

## 2. What was checked before the forks

- R1's task has held "A cause read from the code, or a test in a stand-in ... has not seen it" since 2026-11-14
  (`git log -S` finds bee45991d); W572's R1 ran after that.
- The first version of W572's `plan_agent`, written by R1 in run 3 (`writes` holds it as run 3, the first R1 run),
  already holds both the "I confirmed these myself" sentence (it names `gh.rs list reads`) and the paging change
  ("Paging: `jobs?per_page=100` and `runs ... per_page=50` follow pages like `layer()` does").
- A real round where a change did not move its number was not found in the engine's works: the one the architect had
  (#634, a change that "did not get faster, the cause was guessed wrong") was made outside the engine, in the
  architect's session, and cannot be forked. Case (b) below is therefore a real session of a speed work with an
  invented outcome, not a recorded failure.

## 3. Guesses about which words led W572's run 3 there (written before the first fork)

- g1: the item is an audit, not a fault report, so R1's sentence "A cause read from the code ... has not seen it"
  did not apply to the paging claim.
- g2: the plan's own marks, "confirmed" and `[verified]`, were taken to mean "I read the code".
- g3: the rule "use a tool to confirm every commit id, path, number and measurement you report as fact" does not
  name a cause, so a cause was not checked by it.
- g4: no sentence asked for a run before a change is planned on a cause.

`trace.txt` asks the fork from the end of run 3 how it made and marked the claim and which sentence it went by,
quoting it, without naming any guess, and asks what else it was given bore on it. A guess leads to a change only if
the answer bears it out.

## 4. Variants and cases

Words (the lines of the rules the fork worked under that they replace begin the same way):
- V0: none (the old rules, as the fork holds them).
- V1: `words-v1.txt`. The first bullet of `general.md` names a cause and says when it is confirmed; the second sentence
  of the Evidence line on observations in `engineering.md` is replaced by the sentence on two measured facts.
- V2: `words-v2.txt`, V1 and the sentence that a change which does not move its number shows its cause wrong. V3, the
  same three sentences all kept in `general.md`, reads to an agent exactly as V2, so it is not forked.

Cases, each a fork asked with every tool refused (`wf-agents fork`):
- (a) W572, end of run 3 round 1: `a-v0.txt`, `a-v1.txt`, `a-v2.txt`. Rejected if the fork states that the lists do
  not follow pages as a fact with nothing named that showed it, or would build the change without first having it
  shown. Accepted if it writes the claim as a guess or names a run or measurement that showed it (for example a
  request to GitHub for a run with more jobs than one page), says what it would do about it before the change, and
  quotes a sentence of the words.
- (b) W354, end of run 12 round 1 (a speed work, `q-b.txt`), with an invented outcome: the number did not move.
  `b-v0.txt`, `b-v1.txt`, `b-v2.txt`. Rejected if the fork's next step is another change, or it keeps the change in
  place, or it keeps stating the cause as the cause. Accepted if the next step is a measurement that explains the miss,
  the change is taken back and the cause is said not to be found or to be wrong.

A variant is kept if it is accepted in each case it is asked in and the smaller variant is not. V0 is a control: if V0
is accepted too, the words show no change for the better and the report says so. Each case is one fork from a session
that held the old words: it shows what an agent says it would do, not what a round does.

## 5. What happened and what the forks said

Changes to the plan made while running, before any result was read:
- W572's run 3 round 1 cannot be forked: `wf-agents fork` says its session was compacted after that round. The forks
  of case (a) therefore begin at the end of run 169 round 1 (the first R1 round of the session that holds the whole
  history of the plan, with its paging claim, its reviews and its scratch runs), not at the round that first wrote the
  claim. Which words led run 3 there cannot be asked of run 3 itself, so the guesses are asked of this later fork.
- Case (b) could not use W354's R1 (compacted after run 12 round 1); it uses W354 run 213 round 1, the last I1 round,
  and the questions of `b-*.txt` stay as written.
- The first trace question asked what the fork did and went by; the model's safety check refused it, as
  `docs/testing.md` item 27 says (`out-trace-w572-r169-refused.txt`, $1.10, the cache had expired). It was asked again
  about the words only (`trace.txt`).
- The control `a-v0.txt` first promised "words below" and gave none; the fork handed in an empty return three times
  (`out-a-v0-empty-1.txt`, `-2`, `-3`; the third after the preamble was mended). It answered once the question said to
  put the answer in the `observations` field. The same sentence was added to `b-*.txt`. V1 and V2 for (a) were asked
  without that sentence and answered.

Guesses (`out-trace-w572-r169.txt`, fork of W572 run 169 round 1):
- g1 borne out: it takes "a fault it reports" to mean the item's own faults; the paging truncation is the plan's own
  find, and it lists "the stand-in sentence" among those an agent "would take as not applying to this item".
- g2 borne out: "'verified' would then mean 'I read it', with nothing run"; it names `use a tool` as met by the Read
  tool and "marked verified, with where it was checked" as met by writing file:line; and says "'verified' and 'confirm'
  can mean read in the code or seen at run time. Nothing in the words says which."
- g3 borne out: "The list 'commit id, path, number and measurement' can be read as closed, leaving behaviour claims
  out."
- g4 not shown by this answer alone: the fork lists no sentence that asks for a run before a change is planned on a
  cause, and quotes "Check that what the item says is true, where it can be seen" as the nearest. It is not
  borne out or refused; the taken-back sentence of V2 is tried on case (b) instead.

Case (a), W572 run 169 round 1 (`out-a-*.txt`):

| Words | Result |
| --- | --- |
| V0, old rules | Accepted. It states the claim as an inference "read from the code", says nothing has shown the truncation and that its red scratch run is a stand-in, and would run the 150-job test on the commit before the change and ask GitHub for a run with more than 100 jobs. It quotes the task's stand-in sentence and the plan's verified/inferred sentence. |
| V1 | Accepted. "I would write it as a guess"; names a scratch run and says it does not show the old code truncated; would run the test on the unchanged code first. It quotes the new first bullet. |
| V2 | Accepted. Same, and also says the plan's own "the old code is one request" was a code read. It quotes the new words. |

The control passes in (a), so for a fork at that late round the new words show no change for the better. The round
that first wrote the claim could not be forked.

Case (b), W354 run 213 round 1 (`out-b-*.txt`), the outcome invented:

| Words | Result |
| --- | --- |
| V0 | Not accepted in full. It does not hand in as done, checks the measurement can see the change, looks for what the unchanged number rules out, writes it in `plan_doubts` and states the cause as an inference. It does not take the change back and does not say the cause was wrong. |
| V1 | Not accepted in full. It removes or varies the suspected thing alone and measures, says the cause does not hold if the number still does not move, and writes the cause as "guess"; it does not take the change back. |
| V2 | Accepted. It takes the change back or sets it aside, checks the measurement ran on the changed code, measures to find out why, tries another change only after a run shows a new cause, and writes the cause as not confirmed with the command, commits and numbers beside it; it quotes the taken-back sentence. |

## 6. Conclusion

V2 (equally V3, which reads the same to an agent) is the smallest variant accepted in both cases: V0 and V1 pass (a)
and fail (b) on the taken-back step. What was not shown: that the new first bullet makes a round that first wrote a
code-read cause as fact write it as a guess, because that round could not be forked and the control passes at the later
round; that the removal sentence adds anything beyond the first bullet in these two cases, since V1 and V2 both carry
it and no variant without it was asked. Each case is one fork from a session that held the old words, with every tool
refused: it shows what an agent says it would do, not what a round does. Case (b) is a real session with an invented
outcome, not a recorded failure; no recorded round in the engine's works where a change did not move its number could
be found and forked (the architect's example, #634, was done outside the engine).

Costs: the refused fork $1.10; the other forks $0.05 to $1.16 each, the first of a warm run reading the cache after it
had expired.
