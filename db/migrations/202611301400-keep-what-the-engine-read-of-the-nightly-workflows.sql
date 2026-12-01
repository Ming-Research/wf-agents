-- What the engine read of the nightly workflows of the projects on main is kept in a table of its own, the
-- installation's, which a new database has and a database migrated from before it lacked.
CREATE TABLE nightly_reads (
    n INTEGER PRIMARY KEY,
    project TEXT NOT NULL,
    workflow TEXT NOT NULL,
    read_at INTEGER NOT NULL,
    state TEXT NOT NULL CHECK (state IN ('Passed', 'Failed', 'NotRun', 'CadenceUnknown', 'Unreadable')),
    run INTEGER,
    url TEXT,
    head TEXT,
    at INTEGER,
    why TEXT, -- Hidden from agents.
    held INTEGER NOT NULL CHECK (held IN (0, 1)),
    found TEXT -- Hidden from agents.
);
