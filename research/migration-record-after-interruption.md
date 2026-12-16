# What changes a refused database after an interrupted write?

For the implementer and reviewers of #1357, while opening the store checks the migration record before upgrading.

In [the interrupted opening tests](https://github.com/Ming-Research/wf-agents/actions/runs/49782508669),
the named file recovered and migrated. The numbered file was refused for lack of a migration record, but its main
file differed from the one left during the write. Did the store change anything beyond SQLite's own recovery?

## Comparison

Use only temporary databases. Start with a committed item and the old number. Interrupt a write that changes the
item and replaces the number with an empty record of names. Save the flushed main file and rollback journal in an
isolated test directory. Duplicate that pair before either copy is opened and while there is no writer to either.
The file copy here depends on the test owning both files. It would not give a snapshot of a store in use.

1. Read the first pair through the two read-only store entry points. Require a database error, both files unchanged
   to the byte and no scratch copy. A read cannot decide which record is committed from the main file alone.
2. Read the other pair with an ordinary writable SQLite connection and a query of the tables. Check that it recovers
   exactly the committed rows and tables. Use the files it leaves as the reference for a writable opening.
3. Open the first pair with the store. Before any other connection can recover it, check for refusal on the missing
   record, the same file bytes and directory contents as the reference and no migration backup.
4. Check the named case alongside it. Require one backup of the committed migration names and all names after
   opening. Compare the code before and after SQLite recovery was allowed on writable opening.

Reject a path that classifies the uncommitted changes, recovers on a read-only check, changes more on refusal than
SQLite does on its own or backs up the wrong state. This comparison tests the boundary of recovery. It does not
test concurrent writers or justify reading a live database with file copies.

## Results

The two trials used the same `opening.rs`. In the [first run](https://github.com/Ming-Research/wf-agents/actions/runs/49783793392)
on `0da3ad563d`, the reader used an immutable connection when there was no WAL, even with a rollback journal.
Both tests failed with exit 101. The read of works succeeded on the interrupted conversion, so the test stopped
before it reached the writable opening. The named opening failed on an invalid root page for `slot_notices`.

In the [second run](https://github.com/Ming-Research/wf-agents/actions/runs/49783797722) on `ceb78c15cf`, the
reader let SQLite see the journal. Only a writable opening retried the read on the writable connection when SQLite
reported `SQLITE_READONLY_ROLLBACK`. All five selected tests passed.

- Both read-only checks failed with a database error. Neither changed the pair or left a scratch copy.
- Plain SQLite recovered the original tables and rows. The store refused the interrupted conversion with
  `NoMigrationRecord`. Its directory held the same files with the same bytes as the SQLite reference, with no backup.
- The named opening made one backup with the names recorded before the interruption and finished with all names.
- The separate tests of a clean numbered file, a numbered file with a pending WAL and ordinary refusals passed.

The second run used the production code of `53c79232b2`. It did not run that commit's check for the original
interrupted bytes after writable opening. That check failed in CI 49782508669. The trial compares those bytes
before and after read-only checks and compares against SQLite recovery after writable opening.

## What to protect

SQLite [recovers a hot journal before reading](https://www.sqlite.org/lockingv3.html) (§4.1). It obtains
exclusive access for recovery. A [read-only connection](https://www.sqlite.org/rescode.html#readonly_rollback)
cannot do that recovery. An [immutable connection](https://www.sqlite.org/uri.html) bypasses locking
and change detection. Neither the presence of a journal nor the tables visible in a partially written main file
identify the committed record.

Keep read-only checks read-only. For writable opening, compare the refused files with what SQLite leaves after
recovery. This treats a completed transaction the same whether or not the next write was interrupted. In particular
the uncommitted creation of a migration record cannot authorize an upgrade. Leave recovery and locking to SQLite
on the original. [Separate copies of live files](https://www.sqlite.org/howtocorrupt.html) can span different
transactions, and a decision on a copy would still say nothing about intervening writes to the original.

## Does the name used for opening change what the reader sees?

For the same opening checks, use a file symlink in a separate directory to the interrupted conversion above.
Require each read through the link to return the same error as a direct read, to leave the target files and their
bytes untouched, to make nothing beside the link and to leave scratch empty. Include writable refusal through the
link and the independent recovery comparison.

Compare the branch with ordinary SQLite read-only connections using a single read transaction to check the record.
Check the closed WAL database with no files beside it, the live and pending WAL cases, ordinary refusals, the
interrupted named upgrade and the two ways of naming an interrupted conversion. Reject a reader that returns
uncommitted data, bypasses locking or leaves files or changes that the existing checks forbid. Check the effect
of a writer separately by controlling the order of actions on two connections, without sleeps.

### Results through the link and under a lock

In [the branch trial](https://github.com/Ming-Research/wf-agents/actions/runs/49785919166) on `05381bfedf`,
three of five tests passed. Both reads through the symlink succeeded on the uncommitted conversion. The same
fixture passed when read by its real name. The link and target were in separate directories. The rollback journal
was beside the target. The closed account read and the ordinary refusals passed.

The second failure was independent of the link. Open the reader while there is no journal, take `BEGIN EXCLUSIVE`
on another connection to the same rollback-mode database, then query the reader with a zero busy timeout. The
writer holds its lock until the query returns. The reader returned version 1 while the lock was held. Both
failures had exit code 101. Exposing the existing reader to the integration test was the only change outside the
test in this trial. That public exposure is for the experiment alone.

In [the ordinary read-only trial](https://github.com/Ming-Research/wf-agents/actions/runs/49785923103) on
`29be36265f`, the code used a regular read-only SQLite connection for every file and read each migration record
in a single deferred transaction. Eight of ten tests passed. Both paths to the interrupted conversion passed,
including writable refusal compared with plain SQLite recovery. The reader observed `DatabaseBusy` and read
version 1 after rollback. The named recovery, ordinary numbered refusal, pending WAL, live accounts and the
path with URI characters passed.

The two failures had exit code 101. The ordinary refusal left `store.db-shm` and `store.db-wal` beside the
previously closed file. The closed account read changed the directory listing too, including a new
`store.db-shm`. This breaks the read-only settings check's promise to leave the data directory alone.

### Consequences

Resolving a symlink fixes the location of the check. It does not exclude a writer between the check and the
first query. SQLite's [Unix path resolution](https://www.sqlite.org/howtocorrupt.html) and its
[WAL read requirements](https://www.sqlite.org/wal.html) explain why a resolved path and a normal transaction
solve different parts of this problem. The ordinary read-only trial is evidence against both an immutable
opening on a potentially changing file and the assumption that a read-only SQLite connection leaves no files.

SQLite's [rollback locking protocol](https://www.sqlite.org/lockingv3.html) requires exclusive access to write
the main file in rollback mode. Under [WAL locking](https://www.sqlite.org/walformat.html), a shared lock on
the main file prevents removal of a WAL and mode changes, but does not by itself prevent checkpoints. Any
proposal to take a private image while holding such a lock must take account of a WAL appearing during the copy.
Do not remove SQLite's working files by hand. The two trials did not test a new file-locking implementation.

## Can the file interface do the check under SQLite's own lock?

For the choice to keep the data directory unchanged, try a read-only SQLite VFS over the bundled library's
default file operations. Use the safe Rust interface of `nibkeep-sqlite-vfs`. Compare with the two runs above.
SQLite asks to open the WAL under its shared main-file lock. Before it can create a missing working file, try
capturing the database through SQLite's file interface into a private directory. If a WAL appears during the
copy, reject that image. A WAL without a shared-memory file needs both files in a private directory, and the
image must be discarded if shared memory appears during capture.

Require the direct, symlink, refusal, live and closed cases from CI 49785923103 to pass unchanged. Check the
files left by a pending WAL as well as its bytes. Hold an exclusive lock after opening the reader and before
its first query. Also start a writer at a known point during capture. Check that a writer cannot take exclusive
access to the main file and that a WAL started during capture is detected even after a checkpoint and close.
Use explicit ordering, with no sleeps. Reject a path that trusts the partial image, changes the source, opens
the source as immutable, needs unsafe workspace code or cannot report a failed capture.

### Results with SQLite's shared lock

The engine's lock update in `fa177bc58a` resolved [nibkeep-sqlite-vfs](https://docs.rs/crate/nibkeep-sqlite-vfs/latest)
0.3.0 with the existing `libsqlite3-sys`. The trial used its safe Rust callbacks. SQLite's default VFS still
handled locking. The reader resolved the path, opened it read-only and started a deferred transaction. It did
not open the source as immutable.

The point at which SQLite opens the WAL matters. In [SQLite's pager](https://github.com/sqlite/sqlite/blob/master/src/pager.c),
`pagerOpenWalIfPresent` and `pagerOpenWal` require at least a shared lock on the main file. The trial checked for
the WAL and shared memory in the VFS's `accepts` callback for that WAL, before the default VFS could create it.
With both present it let SQLite read normally. With either missing, it used `RawFile` through SQLite to copy
the main file in 64 KiB chunks, plus the WAL if present, to a private directory. It checked for newly present
working files before returning from that callback. SQLite opened the validated image in the private directory.
An incomplete or invalidated capture was an error.

[The first run](https://github.com/Ming-Research/wf-agents/actions/runs/49789063041) on `27a9cd1795` passed
13 of 15 tests. It passed both interrupted paths, the closed directory comparisons, the lone WAL and all three
locking cases. The two account reads that needed a migrated scratch copy failed with exit 101 and an error
opening a database file. This version still asked the guarded source to run `VACUUM INTO`.

[The second run](https://github.com/Ming-Research/wf-agents/actions/runs/49789549860) on `e9dc3b982e` passed
all 17 selected tests. It held the source read transaction through the read or copy. For a missing migration it
used [SQLite's backup API](https://www.sqlite.org/backup.html) into a separate writable connection in a fresh
scratch directory, required completion, then migrated the scratch copy. This also passed the two work reads.
The changes to the transaction lifetime, destination and copying API were tested together. The experiment
does not isolate which of those changes was necessary for each failure.

- An exclusive writer blocked the first query. A reader that already held a rollback-mode snapshot prevented
  another connection from flushing uncommitted pages. The flush succeeded after release.
- After a chunk was copied, another connection committed a migration name to a new WAL and completed a
  truncating checkpoint. Closing that connection left the WAL present. The reader refused the image and a fresh
  read reported the newly committed unknown name. This distinguishes detecting a change from simply seeing a
  name in part of the captured file.
- A closed pair of main file and WAL without shared memory was refused for its missing migration record.
  Neither the account read nor writable opening left shared memory or a migration backup. Both files kept their
  original bytes.

[The negative control](https://github.com/Ming-Research/wf-agents/actions/runs/49789554466) on `3b938a824e`
omitted the final recheck and let a lone WAL open in place. Both checks failed with exit 101. The first reported
the new unknown name instead of rejecting the changing capture. The second left a new shared-memory file.

These were separate trial commits. The tests used temporary files, two connections in one process and explicit
ordering. They did not exercise another operating system, process crashes during capture or every I/O fault.
The public probe and the callback that schedules the test writer belong to the experiment. Keep production
access private. Scope capture state to one opening and reject any unrelated open error. Drop connections before
removing their private directories. A private copy needs space for the database and any copied WAL, and a
read that needs migrations can also need space for its migrated copy.
