-- From version 50 of the schema to version 51: a test of a run is kept whether or not the results give it a time, and a
-- job of a run is kept with whether it passed and whether its name was a check the project's fast workflow runs by
-- name, so that what failed on main is seen whatever the results left out; and each merge the engine makes is kept with
-- the commit the check judged and the commit it landed, so that what the check found holds of main's new head. SQLite
-- cannot take away `NOT NULL` from a column, so `timed_jobs` and `timed_tests` are made anew and each row is carried
-- across: a job kept before has no conclusion (NULL, not known) and is no named check (0), a test kept before keeps its
-- time. The version's one row is replaced last, here.
CREATE TABLE timed_jobs_new (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    name TEXT NOT NULL,
    millis INTEGER,
    queued_millis INTEGER,
    passed INTEGER,
    named_check INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (work, at, name),
    FOREIGN KEY (work, at) REFERENCES timed (work, at)
);
INSERT INTO timed_jobs_new (work, at, name, millis, queued_millis)
    SELECT work, at, name, millis, queued_millis FROM timed_jobs;
DROP TABLE timed_jobs;
ALTER TABLE timed_jobs_new RENAME TO timed_jobs;

CREATE TABLE timed_tests_new (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    test INTEGER NOT NULL REFERENCES test_names (test),
    passed INTEGER NOT NULL,
    millis INTEGER,
    PRIMARY KEY (work, at, test),
    FOREIGN KEY (work, at) REFERENCES timed (work, at)
);
INSERT INTO timed_tests_new (work, at, test, passed, millis)
    SELECT work, at, test, passed, millis FROM timed_tests;
DROP TABLE timed_tests;
ALTER TABLE timed_tests_new RENAME TO timed_tests;

CREATE TABLE merges (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    checked TEXT NOT NULL,
    commit_id TEXT NOT NULL,
    PRIMARY KEY (work, at)
);

UPDATE schema_version SET version = 51;
