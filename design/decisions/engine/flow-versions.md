# The versions of the flows

Which version of its flow a work runs on, what is kept of a version, and how what a work recorded on an earlier one is read.

### decision a-version-is-kept-as-its-files-and-its-outline
A version is kept once as its files, each file once, and an outline made as the engine starts on it, whose parts are only added and may be missing; no version is compiled again.
- rejected: an agent proposed keeping only the files and compiling every version a work ended on again at each start; the owner rejected it, because each later change of the flow's format or the compiler's checks would have to keep the old versions compiling, and old readings would pile up.
- rejected: an agent proposed keeping the compiled flow, or the page's whole view of a work; the owner rejected it, because each changes with the code, and every copy kept in the store would be migrated at each change.

### decision a-move-is-read-through-the-renumberings
A move records only the version, and a work's records, kept under the names they were recorded with, are read through the renumberings between the two outlines of each move in turn.
- rejected: an agent proposed storing in each move what it renames; the owner rejected it, because that follows from the two versions' outlines, and stored it would be a second copy of them.
- rejected: an agent proposed writing the new names over the records; the owner rejected it, because the store's tables are only added to (decision tables-only-added-to).

### decision a-work-that-ended-stays-on-its-version
A work that ended stays on its version and is decided, let go of and drawn by it; at each start every other work is put on the version installed, and a reopened work as it reopens.
- replaced: Reading every work by the flow installed was on main; the owner changed it, because a work that ended was then read by a flow it never ran on, and a cell added after its last would make a merged work go on (principle the-past-as-it-ran).

### decision a-round-is-read-on-the-line-of-the-version-it-began-on
The tally reads a round's line from its cell in the saved version, and at startup the engine reports a missing cell in an observation, holding unfinished work at fault and keeping recorded endings.
- rejected: an agent proposed storing the line in each round's record; the owner rejected it, because it stores what the records and the outline give (principle state-from-records), needs a migration, leaves old rounds read as before, and is a second source beside the usage page's reading.

### decision a-work-keeps-what-its-time-went-to
As a work ends, the engine keeps what its time went to as its version reads it, and when it held or wanted its project's turn; its bar is drawn from the first, the project's bars read the second.
- rejected: an agent proposed drawing the bar of a work that ended from its records alone, a pause as a pause and every other wait as not known; the owner rejected it, because no ended work would show what waited on the owner or on items, and reading those again would need a second definition.
- replaced: Reading what a work's time went to anew from its whole flow at each look was on main; the owner changed it, because a version no longer installed is compiled no more, so what its time went to could not be read again.
- rejected: an agent proposed reading again at each engine start the time of each work ended on the installed version, keeping it once more where it differs; the owner rejected it, because each start would take longer by a reading of each (data: `research/flow-versions/start-pass-cost.md`).
- rejected: an agent proposed keeping in each kept time the version of the reading that made it, and at a start reading again only the works kept by an older version; the owner rejected it, because it needs a new field, a migration and a version number kept by hand.

### decision the-bar-of-a-work-that-never-ends-shows-its-latest-days
The bar of a work whose flow never ends shows its latest seven days to its end or, while it goes on, to its last reading, and says where they begin and end. Every other bar shows the whole work.
- replaced: Laying out every work's whole time in the bar was on main; the owner changed it, because a work that never ends would show its whole life in the bar's 96 cells.

### decision the-time-bar-looks-at-the-ends-of-a-run
The time bar finds what a work waited for by looking at the two ends of a run of times and, where they differ, at the middle again, so a wait that came and went between two looks is not drawn.
- replaced: Deciding what a work waited for at every time of its span was on main; the owner changed it, because the bar is only for a rough look at where the time went and needs no exactness, and the reading grew with the square of the records (data: `research/reading-the-records-measured.md`).
- rejected: an agent proposed a function of the deciding code giving the decision at every place of a work in one pass; the owner rejected it, because the time bar is only for a rough look at where the time went and needs no exactness, so it is not worth adding a function to decide.

### decision the-bar-asks-the-engine-whether-the-turn-holds-a-run-at-rest
The time bar asks the engine's `held`, as the page does, whether another work's turn keeps a run at rest from its next round, at up to twice the time to draw a bar that mostly waits for the turn.
- replaced: The time bar judging for itself whether another work's turn kept a run at rest from a round was on main; the owner changed it, because it could differ from the engine where the next step is not a round (data: `research/flow-versions/turn-bar-cost.md`).
- rejected: an agent proposed `engine::held` taking records apart from the work, with the run's log not scanned for each failed round; the owner rejected it, because it could save only part of the cost, the run's log still being read, and how much was not measured.

### decision the-version-keeps-the-words-the-flow-says-and-the-page-says-them-from-it
A version keeps with the flow's own files every file beside the flows that the engine says words from; the engine and, beside an engine, the page say the words of those files, not the disk's.
- replaced: The engine reading the files beside the flows from the disk apart from its version's files, and the page reading them from the disk at each request, was on main; the owner changed it, because the page said words the engine did not run (principle the-past-as-it-ran).
