-- A reading of a nightly workflow may now say it is `Off` (the owner turned it off by hand on GitHub) or `NotDue` (it
-- has no run yet, and its first scheduled run is not due), so that the name check of the table allows them. The table is
-- made anew rather than altered, so that a database migrated to this holds the same table as one made with it. Each row
-- is carried across whole, with the state it had.
CREATE TABLE nightly_reads_new (
    n INTEGER PRIMARY KEY,
    project TEXT NOT NULL,
    workflow TEXT NOT NULL,
    read_at INTEGER NOT NULL,
    state TEXT NOT NULL CHECK (state IN ('Passed', 'Failed', 'NotRun', 'CadenceUnknown', 'Unreadable', 'Off', 'NotDue')),
    run INTEGER,
    url TEXT,
    head TEXT,
    at INTEGER,
    why TEXT, -- Hidden from agents.
    held INTEGER NOT NULL CHECK (held IN (0, 1)),
    found TEXT -- Hidden from agents.
);
INSERT INTO nightly_reads_new (n, project, workflow, read_at, state, run, url, head, at, why, held, found)
    SELECT n, project, workflow, read_at, state, run, url, head, at, why, held, found FROM nightly_reads;
DROP TABLE nightly_reads;
ALTER TABLE nightly_reads_new RENAME TO nightly_reads;
