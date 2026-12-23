# The store

Where the records of the works are kept, and how the store's tables change.

### decision tables-only-added-to
Rows are only added to the tables the deciding code is given, each row in its place in the order of what happened; there is no general store of events beside them.
- replaced: Tables whose rows each transaction set to the current state, with a record of the changes beside them, was on main; the owner changed it, because the deciding code is given a work's records as they were at one moment, and tables that are only added to give that with no copy kept.
- rejected: an agent proposed a log of every event that is only added to, with snapshots now and then and the current state in memory; the owner rejected it, because the SQL would take a detour for nothing, when one transaction gives the state, its acts and its history together.

### decision a-save-writes-what-comes-after-where-the-store-ends
A save reads only where each table of the work ends in the store, and writes what comes after; outside tests no entry changes once added, which store tests check by loading after each save.
- replaced: Reading the whole stored work at each save and comparing it entry by entry with the one in memory was on main; the owner changed it, because no path the engine takes at every step is to read the work's whole history (principle what-grows-is-read-in-bounded-parts).

### decision account-ceiling-edits-and-readings-share-the-store
The store appends ceiling edits and keeps private rows for each window's active edit and latest reading, and for provider limits left standing by a clear, in the database that holds account moves.
- rejected: an agent proposed keeping the ceilings, readings and move reasons in a separate file; the architect rejected it for the owner, because a single transaction and backup keep the edit, the reading and the resulting move together.

### decision migrations-are-found-by-name-and-the-store-records-which-were-done
The build lists `db/migrations` by name and the store records each migration done by name, does the missing ones in name order and refuses an unknown name.
- replaced: A hand-written list of migrations and a version number, a migration taken by its number, was on main; the owner changed it, because two works that each add one took the same number and the one merged second had to renumber, merge main and run CI again.

### decision store-checks-leave-no-new-files-beside-the-database
Store checks read a snapshot under SQLite's locks and use a private copy when SQLite would create working files beside the database.
- rejected: an agent proposed ordinary SQLite read-only connections; the architect rejected it for the owner, because they left WAL and shared-memory files beside a closed database (data: `research/migration-record-after-interruption.md`).

### decision each-thing-taken-for-a-work-names-its-launch
Each thing the engine takes for a work is kept with a time, its launch and the application of settings in force, a round's own report with the one it was given under; what was kept before names none.
- rejected: an agent proposed a column on the table of tries; the owner rejected it, because the costs and returns of a round that one launch began and the next ended would be read wrongly, and each further table would need a column of its own.
- rejected: an agent proposed no column, working out the launch from the time of the row; the owner rejected it, because every reader would write the join itself, a clock set back would join wrongly, and a repair of wrongly recorded costs would rest on that guess.

### decision a-run-rests-at-a-halt
A run rests at a halt until it has its result, whether of a tool, a limit or the engine's wait: names that hold every kind say `halt`, `call` is a tool's alone, and `model_calls` the model's.
- replaced: `call` as the name of everything a run rests at, in the records, the flow's words and `let-go --call`, was on main; the owner changed it, because one word named a tool, a limit, the engine's wait and the model's calls.
- rejected: an agent proposed `rest` for it; the owner rejected it, because noun and verb take one form, and the word fills the code in other senses, most of them "the rest of", so a search for it finds little.
- rejected: an agent proposed `stop` for it; the owner rejected it, because the store has `stops` (the engine stopped) and a work can be stopping, so one word would name two things.
- rejected: an agent proposed no name above the three kinds, with a limit and a wait each a record of its own; the owner rejected it, because the three share one way of being recorded and waited for, and parting them needs two records made anew.

### decision each-verdict-on-a-lot-is-kept-a-row-per-work
The engine keeps a row of `lot_checks` for each work of each verdict on a lot: the works in order, the work's commit, the commit judged, how it came out, the red work and the steps.
- rejected: an agent proposed no table, reading lots from the datum `lot` and the other tables; the owner rejected it, because the share of red lots and the steps of a search would be read by parsing text and working back from commits, and the page would have nothing sure of which work went red.

### decision a-step-keeps-the-job-that-reported-it-and-the-jobs-result-is-read-from-the-readings-jobs
A step keeps the name of the job that reported it, and that job's result is read from its reading's jobs; only a reading of main, which has none, keeps the result on the step.
- rejected: an agent proposed keeping the job's result on every step, for a fast reading as for a nightly one; the architect rejected it for the owner, because a fast reading's job result would be kept twice, once on its jobs and once on each step.

### decision a-save-is-checkpointed-beside-the-loop-and-test-times-keep-their-index-by-test
A connection beside the engine's loop checkpoints what saves leave in the log; a run's tests are written in order of their numbers, and test times keep their index by test.
- rejected: an agent proposed dropping the index by test; the architect rejected it for the owner, because one test's history then reads the whole table (44 ms at 1.5 million rows for 0.05), and a query of many tests may pass 5 s (data: `research/timed-tests-index-measured.md`).
- replaced: The loop's own commit checkpointing the log was on main; the architect changed it for the owner, because a full run's save stalled the loop while the index's pages were moved (data: `research/engine-loop-stalls-measured.md`).

### decision a-long-text-is-held-only-until-it-is-saved
The engine holds a version's text, a long result or a handed-in text only until it is saved, then reads it from its row when used; one that cannot be read is said to be so, never empty.
- replaced: Every work's version texts, call results and handed-in texts held in memory while the engine ran was on main; the architect changed it for the owner, because they grow with history, mostly of ended works.

### decision an-ended-works-records-are-held-only-while-read
Of a work that ended the engine holds what the passes over every work read; its records are read from the store when that work is read or changed, and let go of after.
- replaced: Holding every work whole in memory while the engine ran was on main; the architect changed it for the owner, because that memory grew with all history, mostly of ended works.
- rejected: an agent proposed keeping ended works whole in memory with their records packed tighter; the architect rejected it for the owner, because memory would still grow clearly with history.

### decision works-branches-are-kept-in-the-private-backup-repository
Each hourly backup step keeps under `refs/kept/` of the private backup repository what GitHub projects' work branches and kept heads hold and main lacks, deleting and overwriting nothing there.
- rejected: an agent proposed pushing a work's branch to the project's own GitHub repository as it is cancelled; the architect rejected it for the owner, because unreviewed, abandoned code would show there, hard to take back, and works going on would stay on the machine alone.
