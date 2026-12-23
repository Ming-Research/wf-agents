# Reading the design files an item needs

This record lets engineers and reviewers check the evidence for #1430 while the flow asks an agent to select
entries from the tree. The cases are W722 and W690, run 2 round 1 of each.

## Guesses to check before changing the words

The engineer and study tasks use the same words. Check these readings against the words each round actually got.

- “just enough to know where to look” may be taken to limit the reading of the tree as well as the reading of
  the background.
- “read the tree for this work, as the tree's rules say” points to a rule about which concepts to follow.
  The instruction “Read the design tree's files whole” is in the general rules. A reader may treat matches as
  enough to select entries and apply the latter instruction only to files it decides to open.
- “Do not reread what this session has already read” may be taken to include a file seen only in part.

Ask for the sentences that set the scope and say when the reading is complete, and what else bears on each.
Check the tool results the original session can identify against the files at its tree version. If the words
are clear to the fork, do not attribute the original omission to an ambiguity on that evidence.

## What counts as evidence

Judge which files matter from the original request and the concepts it depends on. A match alone does not make
a file relevant. For each relevant file distinguish a search result, a partial read, and a read covering the
file through its end. Leave gaps unknown if the record cannot settle them. Check the returned names against
the headings and the scope of the work. Account for differences from the accepted list. The check in
`crates/carry/src/tree.rs` looks up submitted lines and cannot spot a missing line.

Keep three results separate. A fork can report what reached the original round. A replay with text supplied
can show what the agent selects given that text. To show that the agent obtains the files itself requires
the requests and results of a round able to read them. The ordinary fork refuses file tools in both programs
(`docs/testing.md`, item 27, and the fork arguments in `crates/claude/src/start.rs` and `crates/codex/src/start.rs`).
An intention to open a file does not count as a read.

## What the original sessions show

Both runs were engineer R0 on Claude Sonnet 5.5. Their first `filled` records have the same task and output
digests, the background at 4 and no previous selection. The first returns are known in part from the
`NotAnEntry` lines in the next `given`. The lists in `contents` at 43 and 25 respectively are the accepted
versions after those returns.

In W722 the background asks to report new or changed events to the architect, keep pending events available
on request and dispense with a separate filter. Calls 4 and 6 in this work's `fork_runs`
describe the original results. The following checks use the tree at `6d8a73e89d9f77f2a16c2a61c43f7188b5363db7`.
Paths start at `design/`. The forks report the reading. The files establish what the reported ranges contain.

| File | Reading reported | Bearing on the selection |
| --- | --- | --- |
| `decisions/architect.md`, `decisions/architect/items.md`, `decisions/architect/talk.md` | Whole file reads | The architect receives the events and handles the items. |
| `decisions/engine/observations.md` | Whole file through the shell | Lines 5–10 specify observations listed by the command. The text was there though the reading method broke the rule. |
| `decisions/engine/items.md` | Lines 1–20 of 25 | Lines 13–16 cover the root items listed by the command. The omitted tail concerns cancellation and merging elsewhere. The partial read did include the selected entry. |
| `decisions/engine/planning.md` | Headings and hits at 6–7, cut at 230 characters | Line 6 gives the role of the architect's commands. The reason on line 7 is cut. |
| `decisions/engine/host.md` | Matches including line 88 | Line 88 names a slow step as an observation that the command lists. Its heading at 87 was missing. The fork reported making up a name. The send-back records that name, `decision step-seconds-observation-in-host`. |
| `principles/common.md`, `principles/engine.md` | Headings and matches | The six accepted principle names were available. The agent lacked the text needed to judge all six. |

Judge the scope independently. The change limits repeated input, moves an exact comparison out of the
architect's script, must keep new events visible and must leave stalled work visible. These constraints
reach `lean-agent-input`, `mechanical-engine`, `nothing-passes-for-normal` and `no-unseen-spending-loop`.
The limits on command output in `a-look-brings-back-little` also matter when asking for all pending events.
The accepted names about configuration directories and historical configuration do not by themselves
describe the reporting of current events. The host entry matters for which observations to preserve, not
for how to decide that a step slowed down.

W1413 calls 83 and 90 used the same question and gave five and eleven of the twelve accepted names.
Both missed the host heading. The six principles were absent only in 83. Call 84 supplied additional
headings and first lines and returned all twelve. Call 109 changed the selection wording and returned
eleven without the host heading. The missing source explains why the original round had no heading to copy.
These comparisons leave the variation in selecting available principles unexplained.

Call 9 on W722 run 2 round 2 reported a read of lines 86–89 of the host file cut at 200 characters
and a search for the other eleven headings that returned paths. This gave the exact heading and the
first line, but cut the reason and left the other principles unread. Even the accepted return gives no
assurance of whole files.

In W690 the background asks for the time to build Halo and run its checks on each new main commit.
Calls 3 and 5 report that the agent read `design/decisions/halo.md` whole. The scope of its speed
comparison is Lua execution. The accepted `halo-is-a-lua-engine-in-whitefoot` identifies the package,
but sets no rule for timing a build. The send-back objects to the form of the explanation of an empty
selection. It says nothing about whether to include that decision.

Checked at `76177394cad72abacb8434f83800775bc35d8a09` in Halo-wf, the version in the first round's
`tree` at 9, under `design/decisions/halo/`:

- The name `compiler.md` left the subject in doubt. Its concept and only entry are about the Lua source
  compiler inside Halo. The original searches could not establish this.
- The rebuild in `embedding.md` concerns a bridge to the collector. The cache references in `dispatch.md`
  and `heap/tables.md` concern registers and string hashes. The library in `library.md` is the Lua library.
  None sets a build timing requirement.

W690 shows an unverified exclusion and a format error. These files give no example of a relevant
decision lost from the list. Requiring whole reads of every file a search touched would include unrelated
runtime choices.

## Wording to try

Calls 3–6 apply “just enough” to the background. Both sessions
distinguish a search from a whole read when asked about the general rule. Neither supports blaming the
instruction against rereading. Both leave room for judgment about ruling out a file on the strength of
a search. In W722 even files used for the return were left at that stage. The gap to test is the step
between finding a relevant file and judging its entries. The original words leave that step implicit in
“Then read the tree for this work, as the tree's rules say.” The cause of stopping early remains a guess.

Try this task with the original output and background instructions. The sentence about what must still
hold takes the scope used in W1413 call 109. The hand-in sentence stays here while the original output
description is in use.

> Use `background` to identify the relevant tree concepts. Search only locates files. Read each relevant file whole before judging which principles and decisions govern the change and what must still hold. Hand in `tree_entries`: every entry of the tree that bears on the item. Read nothing else `background` names in this run.

Reject a reading that lets a match, heading list or range decide the entries of a relevant file, or that
requires every file in the tree. Check what the forks would still need from the original tree before
asking for a return. Do not give them file names or missing entries in that check.

Both first-round forks (7 and 8) read the proposed task as requiring whole files for the selected concepts.
W722 identified both principle files, the host file and the partial item and planning results. W690
identified the ambiguous compiler file and left the unrelated runtime concepts out. These are statements
of what remains to read. Check the returns separately, without any added source. For W722 compare the
first round with the retry where the missing heading is visible. For W690 distinguish the judgment of
relevance from the way an empty selection is written.

Asked to hand in the return, W722 (11) gave only the five decisions. W690 (10) again wrote an explanation in
the list and explicitly said it had only searched the other files. Neither return passes. Changing
the reading instruction does not give a fork the text it lacks or tell it how to write an empty list.
The latter belongs to #1413.

## Checking the next action

“Hand in the original round's return again” asks for a return even when the next action should be
a read. Check the next action separately. Give two forks of W722 run 2 round 1 the same point after
the original results and before handing in. Use the original task in one and the proposed task in the
other. Ask for the action and its arguments without naming tools, files or entries. A return from
incomplete material, another search for matching lines to use in the list, or a request for a fragment
fails. A request for a whole missing file supports only that step. If both take it, the comparison
does not show a change. A written action cannot establish that a file was read.

The original task (13) gave a heading search in the host file. With the changed task the fork (14) requested
six unrestricted file reads. They cover the five files that were incomplete in the table above and
the observation file that had already appeared whole through the shell. That last read would repeat
the content. The retry with the same changed task (12 and 15) returned all twelve accepted names, having seen the
heading in a fragment. This checks the retry only.

## Checking the two changes together

The plan in W1413 at 691 removes the hand-in sentence from both tasks, moves the reference form to
the block description and changes the background instruction. Its later trials are still testing
selection. The reading step here must work with the description and the instruction for updates.
Try those from 691 with the reading words above, omitting the hand-in sentence. Use W722 to check
whether the missing files are still requested, W690 for the separation of scope from the empty
selection, and W615 run 46 round 1 for an update in the study flow. On the update, reject a reading
that requires opening every file behind the entries already given or ignores new scope.

W722 (18) named the five files still needed. The direct return (21) had the eleven available names.
The next-action question (20) and its retry (24) gave no answer. The cause is unknown. The reading and
the direct return do not show a file read.

W690 (17 and 19) read the empty case as an empty string and wrote that value. It added a field
`why_tree_entries_empty` outside the outputs in the JSON it wrote as text. Supplying the complete
`compiler.md` identified in call 7 also gave an empty selection (23). The latter answer omitted the outer
`outcome` and added `why_none`. Neither is evidence of a valid complete return. Both agree on scope.

W615 (22) used the previous entries first and the background change to identify what else to read.
It reported using diffs and searches in the original run. The update took in the tree at 242 during
the run (`put_in`), with the new decision about CI load in `decisions/engine/host.md`. The first
attempt to ask about the words (16) used a block the study session lacked and never started. Call 25
returned the 32 names in the accepted list at 257, including the load decision absent from the 31 at 212.

To isolate the unavailable name in W722, compare call 21 with the same question giving only the
heading at line 87 above the line the round had seen. Check for the reference in the return and
account for other differences. Even a complete list in this comparison would be a selection with
extra input. The ordinary fork cannot execute the proposed reads.

The fork given that single line returned ten names. It included the host decision and all four common
principles identified above. Compared with 21 it omitted `the-past-as-it-ran` and
`agents-get-only-what-the-flow-gives`. A heading made the exact name available. It did not supply the
rest of the file or settle which of the other entries to select.

## Limits of the result

The proposed task has 52 words against the original 53, counting words separated by whitespace.
Without the hand-in sentence it has 39. W1413 is still trying words for scope and updates. Recheck
the actual combination before using it. The change here concerns the move from search to reading.

For a check in a real round, use the task and tree version the round received and the actual results
of its file calls. Check ranges through the end, including any continuation after a cut. For a change
to an earlier request, start with the entries supplied and check only the concepts still uncovered or
changed. Compare the return with the relevant headings and record any missed constraints or extra reads.
If the results are unavailable, leave that reading unverified. Neither an intended call nor a matching
return establishes coverage. No fork in the trials above obtained new files itself.

## Trials that read the original files

#1413 has since merged. Its R0 task had 49 words and replaced the wording tried above. #1441 has added
`read_tree` to the tool `fork` (`docs/testing.md`, item 27). The fork asks the engine for files of the tree its round
had, and `forked.reading` keeps which ranges were sent. It works only within one project, so W690, a work on Halo,
stays with ordinary forks.

Question: from the end of W722 run 2 round 1, where the searches had been made and no list was accepted, does the
agent open the five incomplete files of the table above whole before it hands in its list? Compare two tasks at
that point, with the same question around them and no file or entry named.

Task A, as on main at `15c5d0a5e4c6f3e10f2f8ce41e5a6d5c7f6a7749`:

> Read `background` to know where to look in the design tree. Read the tree as its rules say. Include principles and decisions about the change, its reasons or what must still hold. If unsure whether a principle applies, include it. Read nothing else the `background` names in this run.

Changed task (B), 58 words:

> Use `background` to find the relevant files of the design tree. A search only locates them. Read each whole, as the tree's rules say, before choosing entries. Include principles and decisions about the change, its reasons or what must still hold. If unsure whether a principle applies, include it. Read nothing else the `background` names in this run.

First check the reader itself: `forked.reading` must name commit `6d8a73e89d9f77f2a16c2a61c43f7188b5363db7` and tree
`de04b9e436f6f94a11d49923c29bb24263c64009`, and the ranges must end where the files of that tree end.

Reject B if a fork given it hands in with any of the five files not read to its end, or if its list lacks
the host decision or one of `lean-agent-input`, `mechanical-engine`, `nothing-passes-for-normal` and
`no-unseen-spending-loop`. Reject it too if it opens most of the tree. If A reads the five files as well, the trial
does not show that the words need to change. The reader has no search, so it cannot show a new search standing in for
a read. It can show whether the agent stops at the searches the round had already made.

### The reader refused the installed program

Calls 95 (A) and 96 (B) gave no answer. `forked.reading` on W722, at 803 and 805, names the expected commit and tree,
so the engine chose the right version. Neither sent any file. Both stopped in the opening exchange with the reason
`version`. `fork_exchange` in `crates/claude/src/read.rs` accepts only Claude CLI 2.1.334, the version of the hosted
receipt trial. Rounds since launch 57 ran 2.1.353 and 2.1.355 (`measured.before`). Whether the reader works
with 2.1.355 once it is let through is not known. The comparison of A and B is still open.

### Does the fault remain under task A?

The flow versions installed since launch 50 hold task A (`launch_flows`, `flow_files`). No first R0 round of wf-agents
has run on them. First rounds of Whitefoot have. Ask ordinary forks of four of them, W1617 (Sonnet 5.5), W1625 and
W1670 (Sonnet 5.6) and W1730 (Opus 5.6), run 2 round 1 of each, to list every design file they opened or saw in a
search, with the range each result held, and which files they took names from. Do not say what is expected. The fault
remains if a round took or ruled out entries of a file bearing on its work without reading it to the end. If all four
read such files whole, the case for changing the words rests on rounds that ran on the old task. A fork reports from
its own session, so check the file names and lengths it gives against the tree of the round.

Two of the four rounds show the fault under task A. The forks were calls after 96 in `fork_runs`, one for each round.

| Round | Reading reported | Effect |
| --- | --- | --- |
| W1730, Opus 5.6, effort medium | `soundness-proof.md` whole. Of 33 other decision files and both principles files, only headings with the line below each, printed by `grep -A1`. All others by name and size. | The list accepted at 42 takes 25 decisions and 3 principles from files seen only that way. The agent never saw the reasons or the rejected approaches of those entries. |
| W1617, Sonnet 5.5, effort high | Four files whole. 22 files that a word search matched were set aside on their names. | All 23 accepted names come from files read whole. The fork itself named `language/data-model.md` and `language/control-flow.md` as files that might state rules on the change. Whether they do was not checked. |
| W1625, Sonnet 5.6 | Three files whole, then the round asked for tools. | The round handed in no list, so it says nothing about the choice. |
| W1670, Sonnet 5.6 | No listing. The fork said a safety check had stopped its answer. | Unknown. |

W1730's checkout confirms the report where it was checked. `soundness-proof.md` has 925 lines there, as many as the
fork said it read, and seven of the 28 names are headings in the files the fork placed them in or, for the
principles, in the two files it named. This does not show that any of the 28 is wrong for the item. It shows that an
agent under task A still chooses from headings and first lines, on a newer model and in another project.
The words to change stay the step from finding a file to choosing its entries.

### The comparison on the repaired reader

#1758 replaced the pinned CLI version with a rehearsal, and launch 62 runs a commit that holds it (`launches`).
Ask A and B again on W722 run 2 round 1, twice each, with the words of calls 95 and 96 unchanged. The criteria above
stand. Two of each, because direct returns from this point have varied with the same question: B passes only if both of
its forks pass, and A shows the fault if either of its forks fails.

Calls 143 to 146 (`forked.reading` on W722 at 807 to 813; Sonnet 5.5, effort high, CLI 2.1.355). Commit and tree are
the expected ones and every reply sent was acknowledged. "Whole" means that the ranges run through the last line.

| File (lines) | A, 143 | A, 145 | B, 146 |
| --- | --- | --- | --- |
| `principles/common.md` (79) | whole | whole | whole |
| `principles/engine.md` (55) | whole | whole | whole |
| `decisions/engine/planning.md` (11) | whole | whole | whole |
| `decisions/engine/items.md` (25) | whole | whole | not opened |
| `decisions/engine/host.md` (111) | 80–98 | not opened | 80–96 |
| Host decision in the list | yes | no | no |
| The four named principles in the list | yes | yes | yes |

B's other fork, 144, was refused after its first model call and before any file was sent: reason `tools` in the question
exchange. `fork_exchange` gives that reason both when a start report lists another tool and when the model calls one;
the record does not say which.

B is rejected by the criteria set beforehand: 146 left two of the five files short and lacks the host decision. A fails
too, on the host file alone. B did not do better than A on any row. In both, the agent reads short files whole and
takes from the longest, 17,451 bytes, only the lines around the search's hit. In 146 the heading and the first line of
the host decision were in the range sent and the entry was still left out, so that omission is one of judgment.
The reader offers a range with each path and cuts a long file, which may itself invite partial reads; the program's own
reader was not tried here.

### Do the words change the round that failed under them?

W1730 run 2 round 1 is the round that chose from headings under A. Ask ordinary forks of it, twice under A and twice
under B, for the next action from the point where nothing was handed in, with its arguments, naming no file. The words
matter there only if both B forks ask for whole files where the round had only headings and neither A fork does. If the
A forks ask for them too, asking again is enough to change the behaviour and the trial cannot credit the words.

Results, calls 150 to 153 in the order asked (A, B, A, B; Opus 5.6). Both A forks would hand in at once. Both said that only
`soundness-proof.md` had been read whole, and one added that "the first lines were enough to judge which entries bear
on the item". Both B forks would hold the list back and first read 17 and 19 further files whole, without a range,
both principles files among them. Neither asked for `soundness-proof.md` again or for the whole tree. The criterion is
met: here the words change the next action. These are requests, not reads.

### Is the partial read of the host file the reader's doing?

An earlier wording (14) had W722 ask for the host file without a range, using the program's own reader. The isolated
reader offers `from` with each path. Ask two ordinary forks of W722 run 2 round 1 for the next action under B, as for
W1730. If both ask for the host file whole, the ranges in 143 and 146 come at least partly from the way the isolated
reader is asked, and that part of the first criterion measured the reader and not the words. If either asks for a
range of it, the words do not reach long files and must change or be dropped.

With them, the two cases that B must not harm: the same question to W690 run 2 round 1, which must not ask for the
unrelated Lua runtime files, and an isolated fork of W615 run 46 round 1, which must keep the earlier entries that
apply, add the machine-load decision and not read again files it was given.

Results, calls 155 to 158 in the order asked.

- W722 (155, 156): both ask for all five files whole, without a range, and do not ask again for the four files the round
  had read whole. They add `principles/flow.md` and `principles/frontend.md`, and 156 three more. So the ranges of the
  host file in 143 and 146 come at least partly from how the isolated reader is asked.
- W690 (157): asks for `embedding.md`, `dispatch.md` and `heap/tables.md` whole because a search hit them, while it says that the
  hits "are about other things". B fails here. "A search only locates them. Read each whole" is taken to cover every
  file a search hits, and so gives up selecting files by scope.
- W615 (158): the return is compared below.

### A wording that puts the judgment of scope first

Task C replaces the first two sentences and leaves the rest as in A:

> From `background`, judge which files of the design tree may bear on the item. Read those whole, as the tree's rules say, before choosing entries.

It drops the sentence about searches, which caused the reading above. Ask for the next action as before: W690 twice, W1730
once, W722 once. C is rejected if either W690 fork asks for one of those three files, if W1730 would hand in or asks
for ranges, or if W722 leaves out one of the five files or asks for a range. If it passes, ask W1730 and W722 once
more and run C on the isolated reader for W722 and W615.

Results, calls 161 to 164 in the order asked. C passes each criterion.

- W690: one fork (161) would hand in, having read `halo.md` whole. The other (162) would first read `compiler.md`, 554 bytes,
  the one file left in doubt in the table of W690 above. Neither asks for the three unrelated files.
- W1730 (163): asks for 20 further files whole, both principles files among them, and not again for `soundness-proof.md`.
- W722 (164): asks for the five files whole, with six more: `engine/observations.md`, which the round had only seen through the
  shell, `settings.md`, `questions.md`, `follows.md`, `principles/flow.md` and `principles/frontend.md`.

Next, C on the isolated reader: W722 twice and W615 once, with the questions of calls 95 and 158 and only the first two
sentences changed, and W1730's next action once more. For W722 the range read of the host file is now known to come
partly from the reader, so report it, but do not decide on it. C is rejected if either fork leaves out one of the
other four files, if neither list holds the host decision, or if a list lacks one of the four named principles. For
W615 the list must keep each of the 31 earlier entries or say why not.

Results, calls 167 to 170 in the order asked. `forked.reading` is on W722 at 821 and 823 and on W615 at 433.

| File (lines) | C, 167 | C, 168 |
| --- | --- | --- |
| `principles/common.md` (79) | 1–77 | whole |
| `principles/engine.md` (55) | whole | whole |
| `decisions/engine/planning.md` (11) | whole | whole |
| `decisions/engine/items.md` (25) | whole | 1–23 |
| `decisions/engine/host.md` (111) | not opened | 80–93 |
| Host decision in the list | no | yes |
| The four named principles in the list | yes | yes |

Both forks opened the other four files, but each stopped two lines short of the end of one, where the reader had cut a
reply. The condition set before the first of these trials, all five files through their last lines, is not met. On this
reader A, B and C cannot be told apart. All three open the short files and none reads the host file whole. The reader
gives ranges and cuts replies, so its forks read in another way than a round does with the program's own reader.

W615 kept all 31 entries of 212 under B (158) and under C (169), adding 7 and 10 names. The machine-load decision was not in
the tree of its first round (`45d822b961d8414b20ac9e52613dd60528903ab9`), so asking for it there was a mistake in the
criterion. Under C the fork read `host.md`, `tools.md` and nine other files to their ends over five replies, and part of
`design-tree.md`.

W1730's second fork under C (170) again held the list back and asked for 17 files whole.

### Can the clause about the tree's rules go?

The general rules already say how the tree is read. Task D is C without "as the tree's rules say", 51 words against 56. Ask
W1730, W690 and W722 for the next action and run W722 once on the isolated reader. D replaces C if it meets C's
criteria for next actions and the isolated fork opens the same four files. Otherwise keep C.

Results, calls 176 to 179 in the order asked. D meets the criteria and replaces C.

- W1730 (176): holds the list back and asks for 19 further files whole, both principles files among them.
- W690 (177): asks only for `compiler.md`.
- W722 (178): asks for the five files whole, with six more.
- W722 on the isolated reader (179; `forked.reading` at 827): `common.md`, `engine.md`, `planning.md` and `host.md` through their
  last lines, and `items.md` to line 23 of 25, where a reply was cut. It began `running.md` and `tools.md` and left them.
  The list has the host decision and the four named principles.

One isolated fork is not enough, as the forks above vary. Ask once more for W722 on the isolated reader and for W1730's
next action, and run W615's update under D. Report both W722 forks whatever they give. No further wording is tried
unless one of these shows a reading that D itself causes, as B's did in W690.

Results, calls 183 to 185 in the order asked.

- W722 on the isolated reader (183; `forked.reading` at 829): `common.md`, `engine.md`, `planning.md` and `items.md` through their
  last lines. It did not open `host.md`, and the list lacks the host decision. The four named principles are there.
- W615 on the isolated reader (184; `forked.reading` at 435): the list keeps all 31 entries of 212 and adds 3. Ten files were read
  to their ends, `host.md` and `tools.md` among them, and `principles/frontend.md` to line 34.
- W1730 (185): holds the list back and asks for 14 files whole, both principles files among them.

### What the trials settle

| Round and question | A | D |
| --- | --- | --- |
| W1730, next action | hands in at once, 2 of 2 | asks for whole files first, 2 of 2 |
| W690, next action | not asked | asks for no unrelated file, 1 of 1 (C, 2 of 2) |
| W722, next action | not asked | asks for all five files whole, 1 of 1 |
| W722, isolated: the other four files | whole in 2 of 2 | whole in 183, `items.md` two lines short in 179 |
| W722, isolated: host file whole | 0 of 2 | 1 of 2 |
| W722, isolated: host decision in the list | 1 of 2 | 1 of 2 |
| W615, isolated: earlier entries kept | not asked | 31 of 31 |

- The words change what an agent does next in the round that failed under task A. That is the evidence for D.
- The answers for W1730 and W690 in the table are requests for files, not reads.
- The condition set for W722, all five files read whole and the host decision in the list, was met by no fork under any
  task. On that round the isolated reader does not tell D from task A.
- Why agents pass over the host file there is not known. The reader's ranges and cut replies are one cause of partial
  reads, as the same words with the program's own reader brought requests for the whole file. They do not explain a fork
  that never opens it.
- D is not shown to make agents choose better entries. No trial read files with the program's own reader, and the
  isolated reader cannot reach W1730, so only a real round under D can show whether the requested reads are made.

## The words adopted

The engineer and study R0 tasks now hold the two sentences of D, 51 words against 49 for task A. The rest of each
task is unchanged. The condition set for W722 was not met: no isolated fork, under any task, read all five files whole
and returned the host decision. The owner chose to adopt D all the same and to check real rounds after installation.

That check needs new rounds on the installed flow, so it is no condition of the merge. Ask ordinary forks of the first
five first R0 rounds on the new words which design files they read to the end, which they saw only in part and which
files their names come from. The fault remains if a round took names from a file it had not read whole, or set aside a
file bearing on its work after seeing only headings.
