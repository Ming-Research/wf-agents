# The store

Where the records of the works are kept, and how the store's tables change.

### decision tables-only-added-to
Rows are only added to the tables the deciding code is given, each row in its place in the order of what happened; there is no general store of events beside them.
- replaced: Tables whose rows each transaction set to the current state, with a record of the changes beside them, was on main; the owner changed it, because the deciding code is given a work's records as they were at one moment, and tables that are only added to give that with no copy kept.
- rejected: an agent proposed a log of every event that is only added to, with snapshots now and then and the current state in memory; the owner rejected it, because the SQL would take a detour for nothing, when one transaction gives the state, its acts and its history together.

### decision a-save-writes-what-comes-after-where-the-store-ends
A save reads of the store only where each of the work's tables ends, and writes what the work holds after it: what came before is never read again.
- replaced: Reading the whole stored work at each save and comparing it entry by entry with the one in memory was on main; the owner changed it, because a work that never ends is saved after each step and grows as long as it runs, and outside tests no entry changes once added.
- rejected: an agent proposed that the store work out the new keys of the maps that have no place from the entries that bring them; the owner rejected it, because the store would copy which step adds which key, and a key added by a step it does not know of would be lost unseen.

### decision migrations-are-found-by-name-and-the-store-records-which-were-done
The build lists `db/migrations` by name and the store records each migration done by name, does the missing ones in name order and refuses an unknown name.
- replaced: A hand-written list of migrations and a version number, a migration taken by its number, was on main; the owner changed it, because two works that each add one took the same number and the one merged second had to renumber, merge main and run CI again.

### decision each-thing-taken-for-a-work-names-its-launch
Each thing the engine takes for a work is kept with a time and the launch that took it, so that a try, return, cost or merge is read to its launch; what was kept before launches names none.
- rejected: an agent proposed a column on the table of tries; the owner rejected it, because the costs and returns of a round that one launch began and the next ended would be read wrongly, and each further table would need a column of its own.
- rejected: an agent proposed no column, working out the launch from the time of the row; the owner rejected it, because every reader would write the join itself, a clock set back would join wrongly, and a repair of wrongly recorded costs would rest on that guess.

### decision a-run-rests-at-a-halt
A run rests at a halt until it has its result, whether of a tool, a limit or the engine's wait: names that hold every kind say `halt`, `call` is a tool's alone, and `model_calls` the model's.
- replaced: `call` as the name of everything a run rests at, in the records, the flow's words and `let-go --call`, was on main; the owner changed it, because one word named a tool, a limit, the engine's wait and the model's calls.
- rejected: an agent proposed `rest` for it; the owner rejected it, because noun and verb take one form, and the word fills the code in other senses, most of them "the rest of", so a search for it finds little.
- rejected: an agent proposed `stop` for it; the owner rejected it, because the store has `stops` (the engine stopped) and a work can be stopping, so one word would name two things.
- rejected: an agent proposed no name above the three kinds, with a limit and a wait each a record of its own; the owner rejected it, because the three share one way of being recorded and waited for, and parting them needs two records made anew.
