# Questions and answers

What the engine keeps of the questions put to the owner and of their answers, and what the engine itself asks the owner.

### decision question-handoffs-follow-the-question-version
An early handoff applies when the same question version begins to block work, with a new judgment when the version or the authority it rests on changes.
- rejected: an agent proposed confirming a handoff only once its question blocks the work; the architect rejected it for the owner, because an already handed-over version would need another check at the merge gate.

### decision a-marked-wait-keeps-its-trigger
An awaited event and the queueing of its notice are recorded against the exact active mark, so a restart preserves both due waits and their causes.
- rejected: an agent proposed matching the original messages and endings again when the question blocks; the architect rejected it for the owner, because it would need cross-work ordering and reads to recover which mark was active.

### decision an-answer-carries-its-reason
An answer is given to agents as the option taken and, marked as why, the answerer's reason where one was given.
- replaced: An answer giving only the option taken, its reason kept in the records alone, was on main; the architect changed it for the owner, because an agent could not tell why it was chosen.

### decision a-cell-that-asks-has-its-own-questions
Each cell that may ask has a datum of its own, `{cell}_questions`, which it writes and it or another cell of its line watches; answers are versions of it, given to every agent cell.
- replaced: Each asking cell watching its own questions was on main; the owner changed it, because with K1 taking the answer not to follow P1's draft, the reason and the answer meet in one cell, P1 does not run before the reason has come, and each refusal is drafted again at most once.
- rejected: an agent proposed asking P1's draft question in K1's name, so that K1 takes the answer and P1 asks nothing; the owner rejected it, because the rule of who asks must change all the same, and the question and the draft it asks about would belong to two cells, harder to match in records.
- replaced: One record of every cell's questions and answers for the work, `q_and_a`, with a block made for each asking cell to wake it, was on main; the owner changed it, because only the asking cell watches its own, so an answer wakes only that cell and no block is made just to wake a cell.
- rejected: an agent proposed hanging each answer on the version it answers, instead of making it a version of its own; the owner rejected it, because a cell given only the latest could then hold an answer without its question, and pairing the two would need a mechanism of its own.

### decision an-answer-that-changes-nothing-runs-no-cell
An answer is new to the cells that watch the questions only if it answers the question as last asked with another option than the work goes by; one that adds nothing is refused, any other is kept.
- rejected: an agent proposed that every answer run the asking cell again and be given to it; the owner rejected it, because picking the recommended option only records that he confirmed it, and changes no input.
- rejected: an agent proposed that an answer other than the recommended one reach the asking cell as the owner's words to it; the owner rejected it, because bound to the words it becomes a mess: words are words and questions are questions.
- replaced: Keeping an answer to an earlier version of the question, or one taking again the option the latest version is answered with, as a version that changes nothing was on main; the owner changed it, because the owner then thought the question that stands was answered when it was not.
- replaced: A trigger of the asking cell, fired when another option was taken or the question held the work, was on main; the owner changed it, because the questions became a datum the cell watches, and a version that changes nothing saves a round run for nothing.

### decision the-merge-gate-is-a-datum-the-engine-writes
The engine writes `asked`: `waiting` while a question of the work has no answer to its latest version, and `answered` otherwise; the check before the merge requires `answered`.
- replaced: The check before the merge requiring only that no judge's verdict stood at fail was on main; the owner changed it, because a question not waited for let the work go on by its recommendation, and every question still open should have his answer before the merge.
- rejected: an agent proposed a second gate before the implementation, holding it while a question that stops the work is open; the owner rejected it, because any cell may ask, and a cell that needs an answer asks and waits by itself.

### decision the-engine-adopts-what-the-owner-said-to-follow
The act `adopt` writes, as its cell's output, the version of the block its cell watches that its run began from, and names the owner's answer that its cell's test of an answer reads.
- rejected: an agent proposed that the cell that drafts the text write it as the text in force once the owner answers to follow it; the owner rejected it, because copying a text exactly is what a program does without fault, and an engine step is a cell the owner sees on the chart.

### decision the-engine-asks-the-question-a-test-of-an-answer-names
The engine asks the question a test of an answer names, in the test's words, as each run that wrote a block it reads finishes, not waited for and recommending the option the test looks for.
- rejected: an agent proposed that the cell that drafts the text ask the question itself; the owner rejected it, because the test then holds only where the agent names the question and orders and recommends its options exactly, and a slip goes unseen.

### decision a-question-says-whether-its-cell-waits
A question says whether its cell waits; where its flow allows, a return may name one it waits for; either holds the work at the cell until answered or new input reaches it; no other way to stop.
- replaced: Only the cell that asked a question being able to wait for it was on main; the architect changed it for the owner, because a cell that came to need another cell's question went round until a limit held the work.
- rejected: an agent proposed letting a step of every flow name the question it waits for; the architect rejected it for the owner, because a wait in the architect's flow could hold the keeping of the project's items.
- replaced: A question the cell waits for holding the work at that cell whatever else became new to it was on main; the owner changed it, because a question asked on old input held the work and counted as waiting on the owner after the input changed, so only a stale question could be answered.
- replaced: A confidence from one to five on each question, with four and five letting the work go on, was on main; the owner changed it, because four and five came down to stop or not anyway, and the agent can say itself whether to stop.
- rejected: the owner proposed that a cell that cannot go on say so separately, as a message with a blocking mark or through its output, answered by words that let it go on; the owner rejected it, because a question that stands alone and waits says the same, so no other kind is set up.
- rejected: an agent proposed a field on the question for why it waits, `why` and then `because`; the owner rejected it, because nobody reads it on its own: the reason goes into what the question asks.
- replaced: Another agent's message to a line waiting until the question was answered was on main; the architect changed it for the owner, because a message asking to make the question not waited for then reached no round.

### decision a-question-is-written-under-its-name
A cell names each question it asks, and writes it anew under that name; a cell of its line withdraws it by name with a reason, unless answered; one not written stands.
- replaced: A cell withdrawing a question the owner had answered, by its name and a reason, was on main; the owner changed it, because what the owner settled by answering must not be erased by a cell in one line.
- rejected: an agent proposed handing in all of a cell's questions again each time, with an unchanged one kept by its number; the owner rejected it, because a question left out was then withdrawn, and a rewritten one lost its answer.
- rejected: an agent proposed that the engine number each question and tell the cell the number in its next message; the owner rejected it, because nothing in the return that asks could then point to the question.
- rejected: an agent proposed withdrawing a question by its name alone; the owner rejected it, because the page could then show neither that it was withdrawn nor why.

### decision a-question-may-stand-alone
A question is an entry in its cell's questions, not in a text: a text the cell writes points to a question as `{{name}}` where they belong together, and one that no text points to stands alone.
- rejected: an agent proposed keeping each question in the text of the cell where it arises; the owner rejected it, because some cells cannot or should not change their text, and a changed text runs every cell that depends on it again.
- rejected: an agent proposed that a question name the block and the section it belongs to; the owner rejected it, because only a text embeds a question, and the text refers to the question anyway, so no reference both ways is needed.

### decision the-check-holds-a-protected-change-until-the-owner-lets-it-merge
Each protected change, but a text within its ceiling, merges by a yes to a question the engine asks and recommends, holding nothing at a round's end; a held temporary file never passes the check.
- replaced: Nothing stopping a change to the protected paths was on main; the owner changed it, because such a change should wait for his yes before the merge, as one more question waited for like the others.
- rejected: the owner proposed a cell of its own that checks a change to the protected paths; the owner rejected it, because the engine asking a question about it needs no cell of its own.
- replaced: The question asked when a round changed protected files, holding the work until the owner answered, was on main; the owner changed it, because the check holds to the change he let merge and a later change is asked about again, so a stop midway only made the work wait.
- rejected: an agent proposed that the question recommend no option, with the work going on as if the change may merge; the owner rejected it, because going on by that option before the answer is recommending it.
- replaced: Asking about a temporary file as about any protected file was on main; the architect changed it for the owner, because each edit asked again, 72 of 324 of one project's questions (data: `research/temporary-protected-files-measured.md`).
- rejected: an agent proposed asking at the check before the merge about a temporary file still there; the architect rejected it for the owner, because the merge it offers does not happen, and a work that forgot to delete the file would wait for an answer.
- rejected: an agent proposed that the engine know a temporary workflow by being new and running only on trial branches; the architect rejected it for the owner, because it covers 59 of 72 and the engine would read workflow triggers (data: `research/temporary-protected-files-measured.md`).

### decision texts-agents-are-sent-keep-to-a-ceiling
A change of only words agents are sent merges on the code review's pass while its path keeps to the ceiling main declares; over it, or where a ceiling changes, only the owner's yes lets it merge.
- replaced: Asking the owner, or the architect for him, about every change of these texts was on main; the owner changed it, because he cannot read each, and approved one by one they took a project's guide from 12K to 33K characters.

### decision an-answer-on-a-protected-change-holds-while-it-stands-in-its-place
An answer on a protected file's change holds while that change, applied to main's file as it now is, gives the work's file.
- replaced: Telling a change by its lines alone once main had changed the file was on main; the architect changed it for the owner, because the same lines moved where they affect another thing kept the answer.
- rejected: an agent proposed telling a change with the three lines around it; the architect rejected it for the owner, because main changing only nearby text would send an unchanged change to review again.

### decision a-refused-protected-change-is-acted-on-not-asked-again
A refused protected change left as it was is not asked about as a round ends: the cell the answer runs is sent back until it takes it back, changes it or gives a new reason.
- replaced: Asking again as each later round ended was on main; the architect changed it for the owner, because the same question brought nothing new to judge.

### decision the-architect-withdraws-its-own-item-question
The architect withdraws an item question it asked, with a reason, while the owner has not answered; it stays in the talk with the reason and counts for nothing.
- replaced: An item question ending only by the owner's choice, the architect able only to say in the talk that none is needed, was on main; the architect changed it for the owner, because a settled question stayed among what waits on the owner.
