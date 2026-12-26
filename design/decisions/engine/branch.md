# What the engine reads of a work's branch

What the engine reads from a work's branch, and to whom it attributes what it reads.

### decision a-version-read-at-a-rounds-end-is-that-rounds
While a cell that may change the work waits for results, no read writes the branch's head or tree, which that cell's run hands in; a return that answers an act is told if they are new.
- rejected: an agent proposed writing every new head read from the branch as coming from outside; the owner rejected it, because a tester's commit would then set the review's limit on going round back to zero.
- replaced: Handing in what a round committed at the end of every round of a line that may change the work, one that asks for calls included, was on main; the owner changed it, because the code review ran on a branch whose tests had not come back yet.
- rejected: an agent proposed handing it in as it was, and holding that version from the other cells in the walk until the cell's calls ended; the owner rejected it, because the walk would need one more rule, for a version written and not yet new to the other cells.

### decision a-round-of-tests-is-counted-from-the-head-it-began-on
A round of a line that changes only the project's tests is counted from the commit its branch was at as it began, which the engine keeps before the round's program starts.
- rejected: an agent proposed keeping the head each round of every cell that may change the work ended on, and counting the next round from it; the owner rejected it, because every such round would read the head, those that now read none too, and a failed round needs a rule of its own.
- replaced: Counting from the work's head, without the merges of main on top, was on main; the architect changed it for the owner, because the round is handed the branch's tip and nothing of a merged main is the round's.
- replaced: Counting a run's change from the latest version of the head the records hold was on main; the owner changed it, because while a cell waited for the results of calls what other cells committed was written as no version, and was counted as the run's.

### decision what-a-testing-round-changes-outside-the-tests-the-engine-takes-back
As a tests-only round of a work not cancelled ends, the engine puts back what it committed outside the tests in a commit of its own; while that is owed, only a reply to the owner runs.
- replaced: Holding a run to the files its earlier rounds were sent back for, compared with what they were as the run began, was on main; the architect changed it for the owner, because a file another cell committed since was still named after the run had taken its own change back.
- rejected: an agent proposed that the run still take its change back itself, judged by whether reverting its rounds' changes still changes the file; the architect rejected it for the owner, because lines another cell changed nearby stayed, and the refused change with them.

### decision lock-commits-take-turns-with-testing-rounds
The lock step and a tests-only round of one work take turns, so a commit of lock files is never taken for that round's change.
- rejected: an agent proposed running both at once, the engine keeping each lock commit it makes and leaving it out when it takes changes back; the architect rejected it for the owner, because it needs a new kind of record kept for good and an exception to the rule for taking back.

### decision a-listed-file-is-told-by-its-diff
A listed file's reason is the one of the entry whose telling is the same change: the same lines, and, where main's file is as it was, the same end content; the engine reads each listed file's diff.
- replaced: A reason taken for a listed file from an entry with the same two blob ids as the file and kept word counts, with no diff read, was on main; the architect changed it for the owner, because a change of only a file's mode has the same blob ids, so only the diff tells it.
