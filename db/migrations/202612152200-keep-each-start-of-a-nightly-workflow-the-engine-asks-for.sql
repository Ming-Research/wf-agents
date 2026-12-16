-- Each start of a nightly workflow that the engine asked GitHub for is kept in a table of its own, the installation's,
-- which a new database has and a database migrated from before it lacked.
CREATE TABLE nightly_starts (
    n INTEGER PRIMARY KEY,
    project TEXT NOT NULL,
    workflow TEXT NOT NULL,
    after_run INTEGER NOT NULL,
    at INTEGER NOT NULL,
    answer TEXT NOT NULL CHECK (answer IN ('asked', 'accepted', 'failed')),
    why TEXT, -- Hidden from agents.
    CHECK ((answer = 'failed') = (why IS NOT NULL))
);
