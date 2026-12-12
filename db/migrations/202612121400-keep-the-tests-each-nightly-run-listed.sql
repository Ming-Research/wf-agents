-- The engine keeps the tests of each whole run of a nightly workflow that the project says lists its tests, with how
-- long each took and the machine it ran on, so that the names main has now are told from those the records still hold,
-- and the times of the tests of the nightly groups, which run nowhere else most nights, are kept. The times of a test
-- are looked for by its number, which the times of the runs of the works had no index for.
CREATE INDEX timed_tests_by_test ON timed_tests (test, work, at);
CREATE TABLE nightly_lists (
    listing INTEGER PRIMARY KEY,
    project TEXT NOT NULL,
    workflow TEXT NOT NULL,
    run INTEGER NOT NULL,
    head TEXT NOT NULL,
    run_at INTEGER,
    UNIQUE (project, workflow, run)
);
CREATE TABLE nightly_tests (
    listing INTEGER NOT NULL REFERENCES nightly_lists (listing),
    test INTEGER NOT NULL REFERENCES test_names (test),
    outcome TEXT NOT NULL CHECK (outcome IN ('passed', 'failed', 'skipped')),
    millis INTEGER,
    machine INTEGER REFERENCES machines (machine),
    PRIMARY KEY (listing, test)
);
CREATE INDEX nightly_tests_by_test ON nightly_tests (test, listing);
