# The context manager

What the engine sends to a round of an agent's cell when the cell is entered, and what the round's session holds.

### decision every-round-is-filled-with-what-its-session-lacks
Every round of an agent's cell, the first included, is sent the contents of the cell's data that its session lacks, each as the cell gives it, and which of them are new to the cell.
- replaced: Giving a cell its whole input each time it was entered was on main; the owner changed it, because cells are entered again and again, and sending the whole input each time would soon fill the context.
- replaced: The compiler working out in advance whether an input was already in the session was on main; the owner changed it, because its guess was wrong both ways, and what a session holds is known only while it runs.
- replaced: Giving inputs at different times by where they came from, whether written by the line, needed from the start or from outside, was on main; the owner changed it, because a session is given what it lacks and not what it holds, wherever that came from.
- replaced: Telling a round only the names and versions of its data, for its agent to read the contents itself, was on main; the owner changed it, because a round should be given the contents, not a list of what changed.
- rejected: an agent proposed giving a cell's first round only the names and versions, with the contents read in later rounds; the owner rejected it, because the model has no first round: a cell's first round is only the engine finding the cell by its data.

### decision a-datum-is-given-in-a-kind-its-cell-chooses
A cell takes each datum in a kind it chooses: latest, last and latest, all, latest entries, earliest new entries (only those given consumed), or questions open and answered or newly answered.
- replaced: Every version of each cell's questions given to every engineer and study cell was on main; the architect changed it for the owner, because a new session was sent replaced questions and the file differences of answered ones.
- rejected: an agent proposed that the kind `all` leave out replaced versions of questions by itself; the architect rejected it for the owner, because all would not be all, an exception the chart does not show.
- rejected: an agent proposed that where one datum of a round is of the first kind, the cell redo everything and the other data be given as their latest; the owner rejected it, because each input is filled by its own kind, so a cell may take a dialogue whole and the plan as what changed in it.
- rejected: the owner proposed giving nearly every cell only what changed in the data it works from; the owner rejected it, because the kinds already do that where a cell works from what changed, and give a dialogue whole and the rest as their latest.
- replaced: Giving a datum of the second kind as its latest alone where the session lacked the version the cell last worked from was on main; the owner changed it, because a review must see what changed since the version it last reviewed, however its session began.
- replaced: Giving a datum in one of three kinds, its latest, the last worked from and the latest, or all, was on main; the owner changed it, because a work that never ends, given a record of entries or a cell's questions whole, would be given more each round.
- rejected: an agent proposed giving the latest new entries up to the bound, the rest read one by one with `version`; the owner rejected it, because the entries left out had to be read one by one before the datum counted as dealt with, so the work grew with the backlog.

### decision compaction-keeps-the-sessions-history
The engine counts compactions, keeps the record of what reached the session and adds only the reminders from the tools the round can request.
- replaced: Repeating the whole message at compaction and filling the next round from the top was on main; the owner changed it, because both copies took space the agent needed for its work.

### decision a-held-version-is-told-where-to-be-found
The system prompt says that an earlier version came in a message or in the session's return without a number, and that the tool `version` gives it again.
- rejected: the owner proposed naming in the heading the cell and the round that handed a version in; the owner rejected it, because it names another cell against principle an-agent-knows-only-its-task, and an agent counts rounds unreliably.
- rejected: an agent proposed giving a held version's text again; the owner rejected it, because keeping the pointer costs nothing and changes no design, while giving it again sends it twice and changes a decision (data: `research/held-version-pointer-trial.md`).

### decision the-entries-a-block-names-are-given-by-name
A block marked `names_tree_entries` is given as its names under the files the tree's latest version on the branch has them in, for the agent to read there; a line naming none is sent back.
- replaced: Giving each entry named, whole within the bound, was on main; the owner changed it, because agents can read the tree themselves, a line that read it was sent it again, and half of what was sent was cut at the bound.
- replaced: Each line's session reading the tree for itself, given only its files changed since then, was on main; the owner changed it, because the lines read different parts of it, and a review did not know the decisions the engineer worked from (data: `research/tree-reading-measured.md`).

### decision the-situations-tool-writes-the-situations-a-search-reached
`wf-agents flow situations` writes the situations that rounds found by a seeded, bounded search stood in, each with a script that carries its round out again; `--first` ends it at each cell's first.
- replaced: A test at every change that ran the search on every flow and each situation's script again to its round was on main; the owner changed it, because it took 52 single-thread seconds a run and caught no defect in 245 recorded runs.
- replaced: Deriving situations by rules, held to the rounds of works by tests, was on main; the owner changed it, because 105 of 1392 states written for the engineer's flow were reached by no round, and two of three deletions made by reading the flow were wrong.
- rejected: an agent proposed keeping the rules, checked both ways on the small flow and one way on the engineer's flow, the states no round reached only counted; the owner rejected it, because the tool could then write states no round of the engineer's flow reaches.
- rejected: an agent proposed failing the engineer's flow test on any line a round stood in that the tool does not write; the owner rejected it, because 22000 rounds in 30 s leave 42, and 70000 rounds at about 107 s still leave 12 (data: research/situations-search-measured.md).
- rejected: an agent proposed raising the tool's bound to 70000 rounds; the owner rejected it, because the tool would take about 107 s and 12 lines would still be left (data: research/situations-search-measured.md).
- rejected: an agent proposed running several seeded searches side by side and merging them in a fixed order; the owner rejected it, because it is another mechanism that holds several cores for 30 s, and what more it would find was not measured.
- rejected: an agent proposed one more try at the search itself; the owner rejected it, because such changes moved the count by tens of lines, as a seed does, and nothing free of cell names points at the 22-step chain (data: research/situations-search-measured.md).

### decision a-try-keeps-what-it-was-given
Before its program starts, a try keeps what it runs on and what its message fills in a file beside it, and a later start records from there what the records lack.
- rejected: an agent proposed having each try wait, before its program starts, until the store has kept what it fills; the owner rejected it, because every start would then wait on the engine, and with the agents on another machine every try would wait across machines.

### decision a-cell-is-given-what-it-wrote-only-where-it-reads-it
A cell is given the latest of a block it writes only where its file reads or watches it, in the kind its file gives it; the engine adds none.
- replaced: Giving a cell the latest of each block it writes that its file did not read or watch, where its session lacked it, was on main; the owner changed it, because the flow's files and the matrix did not show it, and a cell that needs no earlier version was given it too.
