# Design tree entry returns

This record gives the engineers and reviewers of #1413 the cases behind the change and the forks used to check its wording. Keep it with the evidence for the wording while those cases are used to judge it.

## Recommendation

Use these words in both the engineer and study flows. The [final comparison](#final-comparison) gives the results, limits and cost. The earlier trials below show why shorter versions fell short.

**R0 task**

> Read `background` to know where to look in the design tree. Read the tree as its rules say. Include principles and decisions about the change, its reasons or what must still hold. If unsure whether a principle applies, include it. Read nothing else the `background` names in this run.

**R0 instruction for a change to `background`**

> Read what changed in `background` (all of it the first time) and what it touches in the tree. Keep every entry in the previous `tree_entries` unless the change makes it irrelevant. Add any missing.

**Description of `tree_entries`**

> For every principle and decision that bears on the item, copy only `principle <name>` or `decision <name>` from its heading, one per line. If none apply, write an empty string.

The reading step determines coverage. The description tells all writers how to represent the selection. Only R0 gets the instruction about a doubtful principle. The tree rules still require reading the entries. Doubt about whether a principle applies never supplies a name the reader has not found.

## Guesses to check on the original rounds

- “Every entry of the tree that bears on the item” may include the constitution in an agent's reading, since the rules list it among the things the tree holds.
- “Hand in `tree_entries`: every entry” may suggest copying what the round received under the block heading. A round that previously read that block may see file labels, Markdown headings and full entries. “Named as the tree's rules say” leaves the output description to point elsewhere for the reference form.
- “Hand it in every time” may suggest that the value must contain text. Neither the block description nor the send-back words explain how to write a block that names zero entries.
- A reference that looks like `decision <name>` may be a transcription error or may refer to a name the branch does not hold. Check the actual reference and tree before changing the wording or the check for that case.

## What the records show

- W674's conclusion records 17 rounds sent back with `not_an_entry`, including 13 in R0. It leaves the wording causes as guesses. For December 7 through 12, 2026, Pacific time, joining R0's records in `started`, `returned`, `moments` and the following round's `given` found 29 wf-agents rounds and 6 Whitefoot-kit rounds with `NotAnEntry`. These counts cover returns whose send-back appears in the next round's input. They count rounds, not bad lines.
- W809 run 7 round 1 received an earlier `tree_entries` version and was sent back for 112 lines. The `filled` record names version 19. The fork identifies “Hand in `tree_entries`: every entry” and the earlier version's file labels, Markdown headings and full text as the cues for reusing that form. The lines in the following round's `given` include those labels, headings and bodies. W676 run 33 and W947 run 28 show the same returned form.
- W805, W971 and W975 run 2 round 1 included the constitution. A fork of W1332 run 2 round 1 identified two cues for the same mistake: the task says “every entry of the tree,” and the tree rules list the constitution under “What is in it.” The reference rule gives only `principle <name>` and `decision <name>`. The stored send-back for W1332 names the line listing three articles, and the accepted list contains only references.
- W759 run 2 was sent back for constitution references, an explanation that zero entries bore on the item, `none`, and another explanation. After the fourth return, the run reached a halt that awaited the owner. The `finished` and `contents` records keep an empty `tree_entries` version from round 5, and `started` shows R1 next. W786 run 2 likewise went on after sending an empty value. Its earlier two rounds had included prose and `none`. The fork of W690 run 2 round 1 identifies the gap: “hand it in every time” requires the field, while “one to a line” gives no representation for zero lines. W690's final return did include a valid decision, so this fork is evidence about how the wording reads, and W759 and W786 are the examples of accepted empty lists.
- In W722 and W769 run 2 round 1, the names in the send-backs follow the reference form. Neither heading is in the tree those rounds were given (`de04b9e436f6f94a11d49923c29bb24263c64009`). The tree contains `decision the-seconds-of-each-step-are-judged-by-the-history-of-the-same-step-and-unit` and `principle asked-where-it-arises`, which the respective accepted returns contain. This checks that the rejected names were absent. It leaves open where the wrong names came from.
- The original words were in the R0 tasks, both definitions of `tree_entries` and the shared `not_an_entry` message. The return check uses `flow/agents/tree.toml` and looks up each nonblank line in the branch's tree. The R0 write requirement checks that the block was present. The existing engine test for a first version marked unchanged now checks that an omitted block is refused and a written empty string makes a version and starts research.
- Initial forks of W676 run 33 round 1, W759 run 2 round 3, W805 run 2 round 1, W786 run 2 round 2 and W975 run 2 round 1 reached usage limits. They gave no answer. The W809 fork did give an answer.
- The engine test passed on `8251e9b556490101af259395e1dc746a76ad8590`. [Fast check](https://github.com/Ming-Research/wf-agents/actions/runs/49778673462)

## Trial on the original rounds

Two guesses remain about the words. “Named as the tree's rules say to refer to an entry” gives a form but no source for the spelling. Check which source the rounds that wrote absent names had for those names. On a retry, “write each entry on a line of its own” may still suggest that at least one line is required. Check what the round read in the send-back before changing it.

Try putting the whole instruction in the description of `tree_entries` and dropping “Hand in `tree_entries`: every entry of the tree that bears on the item.” from the task. Leave the send-back alone for this trial.

> For every relevant principle and decision, copy only `principle <name>` or `decision <name>` from its heading, one per line. If none apply, write `""`.

Ask forks what these words require and what else in the message bears on the answer. Where they read the words as intended, have fresh forks at the same points give the return again. Check each reference against the headings in that round's tree. Compare the selection with the item's scope and the accepted list, accounting for differences. A missing relevant entry fails even if all the names exist. Where no entries apply, require a present field with an empty string. The fork tool reports blank text separately, so ask for the return as JSON inside the answer block to distinguish an empty value from an omitted field.

The fork of W722 run 2 round 1 reported seeing just the body of the host decision in a search and making a name from it. In the tree above, line 88 of `decisions/engine/host.md` matches the body it quoted. Line 87 gives the heading the accepted list uses. The returned `decision step-seconds-observation-in-host` occurs nowhere in that tree. The fork of W769 gave no answer, so its cause is still unknown.

The forks of W809 run 7 round 1 and W1332 run 2 round 1 read the first trial as asking only for references even with whole entries or articles in view. But W809 read `""` as two characters and W690 run 2 round 1 also found that reading possible. Reject that wording. Try this replacement in the same place, still dropping the task sentence.

> For every relevant principle and decision, copy only `principle <name>` or `decision <name>` from its heading, one per line. If none apply, write an empty string.

W690 run 2 round 1 read this as a required field with an empty value. A separate fork returned `{"outcome":{"dealt_with":["background"],"outputs":{"tree_entries":""}}}`. W1332 run 2 round 1 kept the 17 accepted references and left out the constitution. W809 run 7 round 1 returned 20 valid references but dropped three of the 19 accepted ones, including `principle no-unseen-spending-loop`, which bears on retries. Asked about scope, a fork at that point said “relevant” could mean just the change to the background. W615 run 46 round 1 in the study flow also said only the surrounding task tied “relevant” to the item. That round had copied whole entries from a previous version, just as W809 had.

W722 read the new words as requiring a heading. The replay returned eight references but left out the host decision whose heading it had never seen. A fork cannot open the missing file. Check the return with that source available as well. Neither a smaller valid list nor an unavailable fork settles coverage.

Restore the scope of the original task in the block description and check the selection again.

> For every principle and decision that bears on the item, copy only `principle <name>` or `decision <name>` from its heading, one per line. If none apply, write an empty string.

W1332 kept all 17 references and W690 gave the empty string. The decision in the accepted W690 list, `halo-is-a-lua-engine-in-whitefoot`, concerns the engine's implementation and embedding interface. The item concerns nightly build timing. W615 returned all 32 references, including the decision on machine load from the tree taken in during the run. W809 returned 20 valid references but again dropped `principle no-unseen-spending-loop` and this time also `principle agent-writing-is-data`.

Guess to check on W809: “hand in `tree_entries` as it now stands” can be read as selecting afresh on a background change. A round that copies the previous list whole loses the reference form, but one that starts afresh may lose entries that still apply. Check what the round took those words to require of a previous list.

The W809 fork found both readings in “as it now stands”. Keeping the description above, try changing only the instruction for a new background. Ending it with “update `tree_entries`, keeping entries that still apply” gave 16 references in the replay. “Start from the previous list if any, change only what is affected, and hand in `tree_entries` in full” gave 11. Both readings said to keep the previous entries that still applied. Both returns missed `principle no-unseen-spending-loop`. W615 kept all 32 in both trials.

The session was given the previous list as whole entries. Guess: “previous list” leaves it to the reader to recover that list from the expanded text. Check whether identifying the previous selection by the headings preserves it on a background change.

“If given `tree_entries`, take one reference per entry heading and adjust only what the change affects” still lost the decision on waiting for a shared cause in W809. A direct return into `tree_entries` with the original background instruction also lost two accepted references. The selection varied even when the lines were well formed.

## Keeping previous entries when the background changes

Keep the description beginning “For every principle and decision that bears on the item” above and omit the repeated sentence in the task. Replace the instruction for a new background in both flows with these words.

> Read what changed in `background` (all of it the first time) and what it touches in the tree. Keep every entry in the previous `tree_entries` unless it no longer applies. Add any now needed.

These words give the starting set, the reason to drop an entry and the duty to add one. The description sets the scope for the whole item and the form for every writer. The heading supplies the actual name. “Only” excludes the file and body shown on input. “An empty string” settles the two readings of quotes. In whitespace-separated words the task loses 13, the background instruction goes from 33 to 34 and the description from 27 to 30. That is nine fewer for R0 and three more for another writer when it gets the description.

Each pair below is a reading and a separate return in the same session at the same point. The call numbers are in the work's `fork_runs`. The nonempty replays wrote the block directly. W690 gave the return as JSON in `found`. Compare references with the exact headings on the branch at that round and with the accepted selection in `contents` at the run's finish.

| Original round | Calls | Result |
| --- | --- | --- |
| W809 run 7 round 1 | 72, 76 | 24 valid names in tree `7be1924c5db4e34e698f239b7645e00ee75c69a8`, including all 19 accepted at 59. The five others were already in the list at 19. They concern state from records, the host's configuration check, the commit that lands, recording a merge request and the project's declaration. The item verifies a merge in the project's repository before ending the work. |
| W615 run 46 round 1 | 71, 75 | All 32 names accepted at 257. The prior list at 212 gained the decision about CI machine load. Use tree `de261ce981045bf2d2dff7a11ee3fc47a04a6682` at 242, put into the run at 243. The earlier tree at 20 lacks that decision. |
| W1332 run 2 round 1 | 78, 81 | The 17 names accepted at 25 all occur in tree `e663ebf4cd4c464b840981ed8dbad5c69a8c7afa`. No article was listed. |
| W690 run 2 round 1 | 74, 77 | The replay dealt with `background` and wrote `"tree_entries":""` where the original gave a “none” explanation. This tests the representation of a judgment that nothing applies. |
| W722 run 2 round 2 | 79, 82 | With the original send-back and the real heading in view, all 12 references matched those accepted at 43 in the tree given above. |
| W722 run 2 round 1 | 80, 83 | The replay gave five valid names. It dropped the invented name but missed the host decision and six principles. This is incomplete. |

In a separate probe, the same first round was given the headings and first lines from line 63 on in that tree's `decisions/engine/host.md`. It returned all 12 accepted references. The extra reading changes the input. This probe shows that the missing heading can be used. It cannot establish that an agent will open the file. The unchanged check remains necessary. The forks of W722 also reported relying on search hits for files they did not read whole.

The forks of W759, W786 and W769 reached usage limits. Their records show accepted empty strings in the first two cases and a corrected heading in the third. They give no replay of the new wording. W759's fourth return was at 42, the halt for the owner at 43, the empty version at 51 and R1 at 52. W786 wrote the empty version at 32 and reached R1 at 33.

Leave the send-back alone. The output description reaches the writer before a mistake, while the send-back repeats for each bad line. W722 recovered with the original message. No available fork showed a remaining fault in that message with the new description. These trials show what the particular forks returned, not a rate of success.

## Checking omissions separately from unknown names

W722 run 2 round 1 had seen the headings for five decisions and six principles. Call 83 retained the five decisions alone. No line in that list would prompt the engine to ask for corrections. The missing host heading does not explain dropping six available references. Call 82 used a later round and the extra reading in the separate probe changed the input.

Two guesses about the first round's text need checking. “Copy only ... from its heading” might be read to exclude a heading seen apart from its body. “Keep every entry in the previous `tree_entries`” might leave the reader to make a new selection from scratch when there was no previous version. Ask what counts as a source, which of the two kinds the instructions cover, what other rules apply and what evidence was available. Do not supply any names or additional tree text to that round.

Judge the selection against the original item. It asks to stop sending unchanged pending events to the architect repeatedly, preserve new events and permit an explicit look at all pending ones. At least `lean-agent-input` bears on the repeated input, `mechanical-engine` on moving the exact comparison out of the agent's script, `nothing-passes-for-normal` on missing events, and `no-unseen-spending-loop` on keeping a stalled work visible without repeated spending. The rules for reading the past and isolating an agent's configuration have less direct bearing. Compare the return with all eleven available references, recording any difference. A correct list of decisions alone fails. Keep the host heading out of this test.

The first-round forks found no instruction permitting a single kind when both apply. They distinguished the evidence for the names from that for relevance. They reported seeing all six principle headings but little of the text, and more of the decisions. There was no previously accepted list. The cause of the omission in call 83 is still unknown.

Guess to try: with the selection sentence gone from the task, only the output description asks for both kinds. Try naming the two judgments at the reading step, keeping the return format separate. Replace “Then read the tree for this work, as the tree's rules say.” with “Then read the tree as its rules say. Find the principles that govern the item and the decisions it touches.” Hold the output and background words fixed. Compare a direct return with call 83 at the same point, without added reading or a list of expected names.

Repeating the direct return with the same question as call 83 gave all eleven available references. The original pair disagrees. For the new task require both of two independent direct returns at that point to keep the relevant available entries. Compare against the eleven available names and account for differences. Also require the original checks on the other cases to hold. A pair of returns cannot establish a general success rate.

The two completed returns with “Find the principles that govern the item and the decisions it touches” retained five decisions and three or four principles. Both lost `no-unseen-spending-loop`. Reject the wording against the criterion above. Guess to check: “govern the item” and “it touches” may focus the reading on what will change, missing constraints on what must still hold. Ask how the item defines the scope before trying another change.

The fork distinguished two readings of “bears on”, covering what the change depends on or just what it would make untrue. It would drop the principle on unseen spending as a word match on repetition. The item's constraint is that the architect must still see what needs attention when repeated reports stop. Try “Then read the tree as its rules say, for principles and decisions governing the change and what must still hold.” against the same criteria, without naming that constraint in the question.

## Evidence from the first round of W722

Calls 85 and 86 distinguish the available headings from the partial reading of the rules. Call 90 used the same request as 83 and returned all eleven. The missing host heading alone cannot explain the loss of the six principles. A single successful replay of those words would be weak evidence. Call 84 supplied extra material and does not count in either comparison.

Call 97 read “Find the principles that govern the item and the decisions it touches”. Calls 102 and 103 returned eight and nine names. Call 104 identified the narrower reading above. Call 105 read “governing the change and what must still hold” as requiring the text of the entries to judge their bearing. It distinguished a mention of the command from a rule about the work. A fork cannot use tools to complete this reading.

Both direct returns with the latter words had the five available decisions, covering the architect's duties, matters for the owner, observations, planning outside the engine and the items listed at a root. Both kept the four principles specified before the trial. All lines matched headings in tree `de04b9e436f6f94a11d49923c29bb24263c64009`. Call 109 gave all eleven available references. Call 111 gave ten. It omitted `agents-get-only-what-the-flow-gives` and `the-past-as-it-ran`. The first governs an agent's configuration directory and the second governs reading historical work with its original configuration. Reporting current pending events to the architect depends on neither of those operations. The extra reference, `a-look-brings-back-little`, applies directly to limiting the output of a command while keeping omitted information available on request.

Neither return was given the missing host heading. Neither invented it or listed that decision. Only a reader that opens the entry can check its bearing and copy its heading. A check on submitted names cannot find omissions, so a real first round still needs checking for that reading.

## Checking the same words on updates

W615 read the words as including the constraints that still hold (107) and retained all 32 accepted references (110). W809 also identified such constraints (106). Its replay (108) gave 26 distinct names found in the original tree. It kept 18 of the 19 references at 59. The missing one, `decision a-cancel-meeting-a-merge-under-way-is-refused`, was also at 19. The item concerns verifying a merge outside the engine. The decision concerns another way of ending the same work while a merge is under way. The owner added a limit on what to verify and ruled out a further confirmation. That clarification did not change how an outstanding merge constrains the two actions. Keep the comparison with all 19.

Guess to check on W809: “unless it no longer applies” can invite a fresh judgment of the whole selection against “governing the change and what must still hold”, even where the background change leaves a previous entry's bearing untouched. Check what warrants a removal and how the round reads the two instructions together.

The fork read “no longer” as requiring a change. It found no grounds for a removal in the new paragraph. That reading does not explain the omission in 108. It did identify a separate ambiguity in those words. A previous selection may have included a mistaken word match from the start. For instance, a pull request outside the engine running the full workflow concerns CI, while this item checks whether a merge happened. An earlier entry can be unrelated even if nothing changed its bearing.

Try making the starting set and the grounds for removal separate. Keep the task and block description used in 109 and 111. Use the following instruction for `background`. Check whether a fork distinguishes a clear mismatch from an entry whose relevance is unchanged or still in doubt. Require the same comparisons, including all 19 for W809 and both first-round returns for W722.

> Read what changed in `background` (all of it the first time) and what it touches in the tree. Start with every entry in the previous `tree_entries`. Drop only clearly unrelated entries. Add any missing.

Reject “Drop only clearly unrelated entries” at the reading step. W809 would remove the decision on cancellation and `the-engine-checks-the-outside-itself`. The latter describes the engine's own check during a wait after a network fault. W809 requires a wait and a new check on a network fault. The new paragraph changed neither matter. W615 would keep the earlier list and add the machine load decision. W1332 would drop the articles. W722 again distinguished the invented name from the six headings it had seen.

Call 112 gave a usable test for removing an entry on a background update. Require the change to have made the entry irrelevant. This limits the work done again and leaves a correction of an earlier mistaken selection to a later reading that finds the error. The block description still requires actual headings. Keep the task used in 109 and 111 and try this instruction with the same checks.

> Read what changed in `background` (all of it the first time) and what it touches in the tree. Keep every entry in the previous `tree_entries` unless the change makes it irrelevant. Add any missing.

W809 (120, 121) kept all 19 accepted references, including the cancellation and network decisions. Although its reading would keep all 31 earlier references, its return kept 26. It left out three principles about names, settings and tests and two decisions about recording merge requests and running CI for outside pull requests. All five were absent from the accepted list too. W615 and W1332 read the words as requiring references alone (118, 117). The counts they guessed were off. Their returns gave 32 and 17. W690 (122) read the empty case as a required value and returned the empty string.

W722's first reading attempt (119) gave no answer. Call 123 distinguished finding the headings from reading the rules. Its first direct replay kept the five decisions and three principles. It lost `no-unseen-spending-loop`, so this wording fails the pair regardless of the next return.

Guess to check: “governing the change and what must still hold” can lead a reader to consider only the requested behaviour. The problem that led to the request also matters. For W722 it includes the cost of repeated reports and missing events when someone tried to avoid that cost. Ask how the words apply to the parts of the background and how the reader would use a heading without a body. Check what distinguishes the parts it would leave out.

Calls 128 and 129 were the two first-round returns. The second retained all eleven and added `decision a-talk-message-is-given-within-a-bound`, which describes the output of a different command. A missed message does appear in the background. The extra name is real but the connection is weak. Call 130, from round 2, returned all twelve accepted names. Calls 131 and 132 gave no answer. Asked just about scope, the first round said it could leave out the reasons for doing the work, including the cost figures and the story of the script. It could even read the words as covering only entries that name the command. The answer bears out the possible narrow reading. It cannot establish the cause of a particular omission.

Keep the description and the instruction for updates. Include why the work is needed at the point where the agent chooses entries. Shorten the opening accordingly. Check whether the same original round now includes those reasons in the scope, then compare the returns against the same criteria.

> Read `background` just enough to know where to look in the design tree. Read the tree as its rules say, for principles and decisions bearing on the change, why it is needed or what must still hold. Read nothing else the `background` names in this run.

Call 133 gave the narrow reading. W722 (137, 140) now included the lost messages, unseen script and repeated context cost when asked about each clause. The reader still ranked the principle on unseen spending among the weakest. The first complete replay (147) kept all eleven. The next kept eight, again losing that principle. Call 145 gave no answer. The second round (141, 148) gave all twelve. W809 (136, 139) included all 19 in 28 names, W615 (135, 144) all 32 and W1332 (134, 143) all 17. W690 (138, 142, 146) gave the empty field twice. The simulated full return included a stray explanation in an extra field, so only the value in `outputs` was checked.

The same issue persists after making the reasons explicit. Guess to check: “bearing on” leaves open whether to include an indirect constraint when an entry has a link to the problem but its application is uncertain. Ask the original first round what decides the boundary and how it would distinguish a constraint from a shared word. Check the cost on the empty case too. A broader rule that admits an unrelated topic fails there.

Call 149 was the eight-name return. The W722 reader placed all six principles near the boundary, with different degrees of confidence, and would likely omit the items decision too. W690 could rule out the near matches. Runtime speed and a script cache share words with the item but cannot constrain the build timing workflow. Both readers said they had missed part of the reading. Their answers support testing a distinction between a possible constraint and a mere keyword match. They do not show that asking for a file to be read will get it read.

Try “may bear” as a rule for inclusion in R0. A reader still needs an actual entry and a reason it may matter. A later reader can then judge a possible constraint from the full text. The cost is passing more text when the link proves weak. Check that the empty case stays empty, that questionable names still require headings, and that both direct W722 returns and the other cases meet the same comparisons. Keep the output and update instructions unchanged.

> Read `background` just enough to know where to look in the design tree. Read the tree as its rules say. Include principles and decisions that may bear on the change, why it is needed or what must still hold. Read nothing else the `background` names in this run.

Calls 150 and 151 drew the boundary above. With “may bear”, W722 (155) distinguished the change, the reasons and the constraints, and left out other uses of “wait”. Yet its two completed first-round returns gave eight and nine names. Both omitted the same constraint on spending. W809 (154, 157) kept all 31 earlier references. W615 (153, 161) and W1332 (156, 160) retained 32 and 17. W690 still gave the empty field. W722 round 2 read the original words in 159 and the replacements in 163. Its replay corrected the name. Call 158 gave no answer.

“May bear” in the task alongside “that bears” in the description gives no instruction for resolving a doubt. Call 151 identified such a doubt about the six principles. Try an explicit rule for uncertainty about relevance in R0 alone. It must never permit guessing a heading or skipping the reading. The cost of keeping a doubtful reference is a later reader receiving the entry. The cost of leaving it out is that the later reader may never see it. Check the distinction against W722 and W690 first, with no examples or additional material in either replay.

> Read `background` to know where to look in the design tree. Read the tree as its rules say. Include principles and decisions about the change, its reasons or what must still hold. If unsure whether an entry applies, include it. Read nothing else the `background` names in this run.

Reject this reading before replay. W690 (167) would include three decisions about Lua, one on execution speed just because it concerns measurement. W615 (168) would broaden the list to include a rule about where agents can run. W809 (169) would keep its earlier list. W722 (170) gave no reading. The preceding pair was 162 and 165. The empty return was 164 and the corrected return 166.

The tree rules give the two kinds different scopes. A principle governs a kind of work, even work yet to be built. A decision describes one part of what exists. W722 called the six principles uncertain, while W690 named decisions about different parts of the system. Limit the instruction on doubt to a principle about the work. A decision still needs a connection to a part the item changes or depends on. Check whether the distinction is understood, whether the empty case survives, and how much extra text the rule admits.

> Read `background` to know where to look in the design tree. Read the tree as its rules say. Include principles and decisions about the change, its reasons or what must still hold. If unsure whether a principle applies, include it. Read nothing else the `background` names in this run.

## Final comparison

Call numbers refer to W1413's `fork_runs`. Each reading preceded a separate replay at the same original round. No question supplied any entry names, source material or expected answer. The nonempty replays wrote `tree_entries` directly. W690 gave its return as JSON so the presence of an empty field could be checked.

| Work, run, round | Reading | Replay | Comparison against the work's records |
| --- | --- | --- | --- |
| W722, 2, 1 | 172 | 177, 182 | Both kept the five decisions and six principles with available headings from the 12 accepted at 43. Both omitted only the host decision from that set. They gave 13 and 22 distinct valid names in all. |
| W722, 2, 2 | 178 | 183 | With the original send-back and the heading now seen, the return had exactly the 12 accepted names. |
| W809, 7, 1 | 174 | 181 | All 31 previous references at 19, including all 19 accepted at 59. The clarification ruled out a new confirmation step. |
| W615, 46, 1 | 173 | 180 | The 31 at 212 plus the machine load decision from the tree put into the run, exactly the 32 at 257. |
| W1332, 2, 1 | 176 | 179 | All 17 at 25 in 20 valid names. No articles. |
| W690, 2, 1 | 171 | 175 | The reader distinguished Lua speed from build timing. The return named `background` in `dealt_with` and wrote `"tree_entries":""` in `outputs`. |

Call 172 tied the reasons for W722 to both repeated spending and lean input. It still required a real heading for the host decision. Calls 171 and 173 applied the instruction on doubt only to principles. Call 174 retained the earlier selection on a clarification. Call 176 read the constitution but excluded its articles. Call 178 distinguished correcting a guessed name from dropping the underlying entry.

For the first-round check, compare the stored requests at 1444 and 1469. They are identical. Compare each return line by line with W722's `tree_entries` at 43, setting aside just `decision the-seconds-of-each-step-are-judged-by-the-history-of-the-same-step-and-unit`. Require all eleven other lines in each. This is stricter than requiring the four principles identified before the trial. Call 83 fails either check. The engine checks the names submitted and has no list of omitted ones. It would have no reason to send back those five lines.

The host entry describes a slower step reported by `wait`. Its body had appeared in search results, but the first round never saw its heading. A fork cannot open the file. Neither first-round replay invented the name. Without a bad line there is no automatic second round. Call 183 shows recovery when a correction was requested in the original work. It does not show that the missing heading will be found in a fresh run.

### Cost of keeping doubtful principles

The R0 task goes from 53 to 49 words, the background instruction from 33 to 34 and the description from 27 to 30, counting words separated by whitespace. The three together stay at 113. Another writer given the description gets three more words.

The larger cost is the text carried to a reader that lacks the entries. For each distinct reference I matched the exact heading in the historical tree above and summed the UTF-8 bytes from that heading through the entry's last nonblank line, including internal line breaks. This follows `entries_of` in `crates/carry/src/tree.rs` and excludes file labels and separators. These are entry sizes before any message limit or reuse of a session. They do not measure tokens billed.

| Replay | Comparison set | Bytes in comparison set | Bytes selected | Extra bytes |
| --- | --- | ---: | ---: | ---: |
| 177 | W722's 11 available references | 7,280 | 8,230 | 950 |
| 182 | Same 11 | 7,280 | 13,163 | 5,883 |
| 183 | W722's 12 accepted references | 9,149 | 9,149 | 0 |
| 181 | W809's 19 accepted references | 11,027 | 18,397 | 7,370 |
| 180 | W615's 32 accepted references | 30,366 | 30,366 | 0 |
| 179 | W1332's 17 accepted references | 14,945 | 16,585 | 1,640 |

Both W722 returns added the rule about bounded command output and the decision on the length of a talk message. The former bears on seeing the pending list. The latter is a weak link through the message the script lost. The longer return also covered who talks, stalled work, settings, names, readers of fields, numbers, records, agent writing and separation of agents from the engine. Some links are loose, particularly where agent programs run. W809 carried its whole old list, including a CI rule about outside pull requests that the reader itself questioned. W1332 added two principles about bounded reads and recurring faults and a decision on reading a flow once per process. That decision is an analogy for the cost of repeated reads.

This is a choice to favour coverage of principles at the cost of extra text. The varying lists show why counts alone cannot judge it. Check the next real first readings for omitted constraints, unnecessary text and whether readers opened the files whose entries they named. The forks establish the results in these cases only.
