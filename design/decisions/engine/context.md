# The context manager

What the engine sends to a round of an agent's cell when the cell is entered, and what the round's session holds.

### decision every-round-is-filled-with-what-its-session-lacks
Every round of an agent's cell, the first included, is sent the contents of the cell's data that its session lacks, each as the cell gives it, and which of them are new to the cell.
- replaced: Giving a cell its whole input each time it was entered was on main; the owner changed it, because cells are entered again and again, and sending the whole input each time would soon fill the context.
- replaced: The compiler working out in advance whether an input was already in the session was on main; the owner changed it, because its guess was wrong both ways, and what a session holds is known only while it runs.
- replaced: Giving inputs at different times by where they came from, whether written by the line, needed from the start or from outside, was on main; the owner changed it, because a session is given what it lacks and not what it holds, wherever that came from.
- replaced: Telling a round only the names and versions of its data, for its agent to read the contents itself, was on main; the owner changed it, because a round should be given the contents, not a list of what changed.
- rejected: an agent proposed giving a cell's first round only the names and versions, with the contents read in later rounds; the owner rejected it, because the model has no first round: a cell's first round is only the engine finding the cell by its data.

### decision a-datum-is-given-in-one-of-three-kinds
A cell gives each datum it watches or reads as its latest version, as the version it last worked from and the latest, or as all its versions; each is filled by its own kind, which the cell chooses.
- rejected: an agent proposed that where one datum of a round is of the first kind, the cell redo everything and the other data be given as their latest; the owner rejected it, because each input is filled by its own kind, so a cell may take a dialogue whole and the plan as what changed in it.
- rejected: the owner proposed giving nearly every cell only what changed in the data it works from; the owner rejected it, because the kinds already do that where a cell works from what changed, and give a dialogue whole and the rest as their latest.

### decision a-datum-the-session-holds-is-given-as-its-change
A datum given as the last and the latest is sent as what changed since the version the cell last worked from, if the session holds that version and the change is shorter; otherwise it is sent whole.
- rejected: an agent proposed sending both versions whole; the owner rejected it, because the cell's task asks what changed, less is sent, and the whole versions are in the records.

### decision a-versions-content-is-given-within-a-bound
A version's content, and what changed in it, is given in at most the bytes `given.toml` allows: its beginning and its end, what was left out said, and the whole's place where `query` can read it.
- replaced: Giving a version's content whole, however long, was on main; the owner changed it, because a check of 3.5 million characters could not be taken by a round, and the work stopped (data: `research/prompt-size-measured.md`).
- rejected: an agent proposed raising the limit of `query` on a stored value from 64 KiB to 16 MiB, so that `substr` reads any version in parts; the owner rejected it, because it moves the safety bound of `query`, and a function would run on longer strings, which the time limit does not stop.
- rejected: an agent proposed a function of `query` that reads one part of a stored value, `part(work, block, version, from, len)`; the owner rejected it, because it is one more mechanism and one more rule for what agents read, and a longer version only says how much was left out.

### decision the-entries-a-block-names-are-given-whole
A block marked `names_tree_entries` is given as each entry it names, whole within the bound, from the tree's latest version on the branch, by the tree's format; a line naming none is sent back.
- replaced: Each line's session reading the tree for itself, given only its files changed since then, was on main; the owner changed it, because the lines read different parts of it, and a review did not know the decisions the engineer worked from (data: `research/tree-reading-measured.md`).

### decision a-datum-a-move-renamed-is-given-again-whole
A session going on through a move is given whole each datum the move renamed, and each whose name a renumbering gave another cell's datum; what it was given before stays under its names then.
- rejected: an agent proposed counting what the session holds under a datum's old name as held under its new one; the owner rejected it, because the agent would be told it holds a name it never saw, and could only guess.
- rejected: an agent proposed telling the session each old name beside its new one; the owner rejected it, because that is a line of its own in every message, for what comes once a renumbering.

### decision why-you-are-run-tells-each-new-datum
A message ends with "Why you are run": for each new datum the cell watches, its name, the version last worked from, the versions that changed its meaning, and what the cell does, the first time too.
- replaced: Telling the version it last worked from and the latest was on main; the owner changed it, because when several versions come in at once the latest alone hid the one that changed the meaning, and the cell went by the latest.
- rejected: an agent proposed telling only the versions that changed the meaning; the owner rejected it, because a datum sent whole shows only its latest version in its heading, so the cell would no longer learn which version it last worked from, or that it never had.
- rejected: an agent proposed keeping the latest version beside the version last worked from and the versions that changed the meaning; the owner rejected it, because the cell went by the latest.
- rejected: an agent proposed telling the version the engine consumed, which is never larger than a version that changed the meaning; the owner rejected it, because the message and the page would then name different versions as the one the cell last worked from.
- rejected: an agent proposed putting what ran the cell first, with its versions, and then the data and the task; the owner rejected it, because the task says what the cell does, and then what ran it says what changed and what to do about it, in that order.
- rejected: an agent proposed words of the engine's own for the design tree and the session, with general sentences in a cell's task; the owner rejected it, because words for named data would then be copied into every cell.
- rejected: an agent proposed listing a datum the cell never dealt with, without saying what the cell does for it; the owner rejected it, because the cell then did not know how far to deal with each.

### decision the-task-is-given-once-a-session-under-its-heading
A cell's task is given once per session, after the data, under `## Your task`; if the session already holds it, the heading comes alone, with a line saying it was given before.
- rejected: the owner proposed putting the tasks of all a line's cells in its system prompt, with each message only naming the cell; the owner rejected it, because every cell would read the others' tasks, and a changed task would have to wait for a new session.
- rejected: an agent proposed putting the task right after the heading, so that sessions of different works share a cached start; the owner rejected it, because what is sent stays in the session in any order, and the model does better reading the material before what it has to do.
- rejected: an agent proposed sending nothing of the task if the session already holds it; the owner rejected it, because the cell would then not know what it has to do.
- rejected: an agent proposed dropping the heading `## Your task` and letting the cell's title name the task; the owner rejected it, because a task buried among headings is easily misread.
- replaced: Sending the task again in full when a return was sent back was on main; the owner changed it, because the agent had done the work and only handed it in wrongly, and should be told only that.

### decision a-cell-is-told-its-own-blocks-once-a-session
A cell is told the blocks it writes, each with the flow's words for it, once per session with its task, and their rules every round; the system prompt says only how every cell returns.
- rejected: an agent proposed a system prompt listing the line's whole set of fields, with each cell told the part it may use; the owner rejected it, because the agent would be left to match the two.
- rejected: an agent proposed giving each cell its own form of return every time it is entered; the owner rejected it, because it is given once per session, like any other material.
- replaced: Sending the words on how to return beside each cell's task, three times in a session of the engineer line, was on main; the owner changed it, because they belong in the line's system prompt, after the engine's own words.
- replaced: Telling every cell in the system prompt how to ask the owner was on main; the owner changed it, because cells that may not ask were told they may, and a question from one of them got the whole return sent back.

### decision the-rules-of-a-return-are-told-every-round
Each round is told, from the list the engine checks returns by, the rules that hold for it: blocks handed in every time, values standing with nothing but some blocks, and where a fail's points go.
- replaced: Telling which blocks a cell hands in every time only in its list of blocks, once a session, was on main; the owner changed it, because R1 left them out in 21.6% of runs told the list earlier in its session, against 3.3% of runs told it (data: `research/return-conditions-measured.md`).
- replaced: R1's rule for `deep_needed` at yes written by hand in its task was on main; the owner changed it, because a rule written apart from the definition the engine checks returns by can come to differ from it.
- rejected: an agent proposed making every rule part of that list, still told once a session; the owner rejected it, because the misses came in the rounds whose session was told the list long before (data: `research/return-conditions-measured.md`).
- rejected: an agent proposed giving the whole list of a cell's blocks, with their words, every round; the owner rejected it, because R1's list, 4,615 characters against 235 for its rules, would be sent every round for words unrelated to the misses (data: `research/return-conditions-measured.md`).

### decision a-version-is-told-by-the-line-that-wrote-it
Each version a round is given names the line of the cell whose run wrote it, or says the owner wrote it, as the records and the outline of the work's version say; it is never stored.
- replaced: Never telling a round who wrote a version was on main; the owner changed it, because a reopened session could not tell a point from a reply, two cells of one party misjudged whose turn it was, and a judge could not see that the owner had ruled.
- rejected: the owner proposed naming the cell that wrote it; the owner rejected it, because one party may be two cells, a cell should not know the other cells, and cells get renamed.
- rejected: an agent proposed naming the writer by its role, such as the judge, the maker or the doubter; the owner rejected it, because the roles need a mapping in the flow's files, and would mislabel what a cell wrote itself.
- replaced: Reading the line from the flow installed was on main; the owner changed it, because a run was then told by the line its cell has in a flow the work never ran on (principle the-past-as-it-ran).

### decision a-compaction-gives-the-round-again-at-once
When a session is compacted during a round, the program's hook gives it the round's whole message again as the compaction ends, and the session counts as reopened from there.
- replaced: Giving a session compacted during a round what it lost only at the next round was on main; the owner changed it, because the rest of the round would otherwise run without what it had been given.

### decision the-work-is-told-once-a-session
Which work and item a round belongs to is part of the message that the session keeps: it is told once per session, and again only when it changes.
- rejected: an agent proposed a line under the heading of every message; the owner rejected it, because it never changes within a line.
- rejected: the owner proposed putting it in the line's system prompt; the owner rejected it, because the system prompt must be the same for every session of a line, and one different character lost the whole cache they shared.

### decision a-datum-with-no-version-is-left-out
A datum a cell is given that has no version yet is left out of the message: no line says it has none.
- rejected: an agent proposed a line for each, saying it has no version yet; the owner rejected it, because with nothing to read it takes no part.
- replaced: Sending inputs that held nothing in every message anyway was on main; the owner changed it, because nothing should be sent for an input that holds nothing.

### decision the-situations-tool-writes-the-situations-a-search-reached
`wf-agents flow situations` writes the situations that rounds of works found by a seeded, bounded search stood in, and tests run each one's script again to the same round.
- replaced: Deriving situations by rules, held to the rounds of works by tests, was on main; the owner changed it, because 105 of 1392 states written for the engineer's flow were reached by no round, and two of three deletions made by reading the flow were wrong.
- rejected: an agent proposed keeping the rules, checked both ways on the small flow and one way on the engineer's flow, the states no round reached only counted; the owner rejected it, because the tool could then write states no round of the engineer's flow reaches.
- rejected: an agent proposed failing the engineer's flow test on any line a round stood in that the tool does not write; the owner rejected it, because 22000 rounds in 30 s leave 42, and 70000 rounds at about 107 s still leave 12 (data: research/situations-search-measured.md).
- rejected: an agent proposed raising the tool's bound to 70000 rounds; the owner rejected it, because the tool would take about 107 s and 12 lines would still be left (data: research/situations-search-measured.md).
- rejected: an agent proposed running several seeded searches side by side and merging them in a fixed order; the owner rejected it, because it is another mechanism that holds several cores for 30 s, and what more it would find was not measured.
- rejected: an agent proposed one more try at the search itself; the owner rejected it, because such changes moved the count by tens of lines, as a seed does, and nothing free of cell names points at the 22-step chain (data: research/situations-search-measured.md).

### decision the-small-flows-search-test-has-bounds-of-its-own
The small flow's search test runs the search with no end by plateau and an archive of 4000, which finds every line its histories stand in; the tool's own bounds stay as they are.
- rejected: an agent proposed those bounds for the tool too; the owner rejected it, because an archive four times as large costs the tool, on the engineer's flow, time and memory not measured, and the search's time grows faster than its rounds (data: research/situations-search-measured.md).
- rejected: an agent proposed that the small flow's test only prints the lines the search misses, as the engineer's flow's test does; the owner rejected it, because the test would no longer hold that the search finds every line its histories stand in, and a worse search would go unseen.

### decision a-try-keeps-what-it-was-given
Before its program starts, a try keeps what it runs on and what its message fills in a file beside it, and a later start records from there what the records lack.
- rejected: an agent proposed having each try wait, before its program starts, until the store has kept what it fills; the owner rejected it, because every start would then wait on the engine, and with the agents on another machine every try would wait across machines.
