-- A run of the project's CI may be a reading of main that no work asked for: the steps a nightly workflow measured at a
-- commit of main. `timed` is made anew so that `work` and `at` may be null, with a number of its own for each run
-- (`reading`) that its steps name it by, and the project a reading of main is of. Each run kept before is carried
-- across whole, with its jobs, tests and steps, the runs taking the numbers in the order of the works and their places.
-- The tables that name `timed` are taken away while it is made anew, and made again.
CREATE TEMP TABLE kept_timed AS SELECT * FROM timed;
CREATE TEMP TABLE kept_timed_jobs AS SELECT * FROM timed_jobs;
CREATE TEMP TABLE kept_timed_tests AS SELECT * FROM timed_tests;
CREATE TEMP TABLE kept_timed_steps AS SELECT * FROM timed_steps;
DROP TABLE timed_steps;
DROP TABLE timed_tests;
DROP TABLE timed_jobs;
DROP TABLE timed;
CREATE TABLE timed (
    reading INTEGER PRIMARY KEY,
    work INTEGER REFERENCES works (number),
    at INTEGER,
    project TEXT,
    asking TEXT NOT NULL,
    source TEXT NOT NULL,
    commit_id TEXT NOT NULL,
    workflow TEXT NOT NULL,
    again INTEGER NOT NULL DEFAULT 0,
    base_commit TEXT,
    base_time INTEGER,
    base_work INTEGER,
    UNIQUE (work, at),
    UNIQUE (project, workflow, asking, commit_id),
    CHECK (
        (work IS NOT NULL AND at IS NOT NULL AND project IS NULL AND source <> 'nightly')
        OR (work IS NULL AND at IS NULL AND project IS NOT NULL AND source = 'nightly'
            AND base_commit = commit_id AND base_time IS NOT NULL)
    )
);
INSERT INTO timed (work, at, asking, source, commit_id, workflow, again, base_commit, base_time, base_work)
SELECT work, at, asking, source, commit_id, workflow, again, base_commit, base_time, base_work
FROM kept_timed ORDER BY work, at;
CREATE TABLE timed_jobs (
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
INSERT INTO timed_jobs (work, at, name, millis, queued_millis, passed, named_check)
SELECT work, at, name, millis, queued_millis, passed, named_check FROM kept_timed_jobs;
CREATE TABLE timed_tests (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    test INTEGER NOT NULL REFERENCES test_names (test),
    passed INTEGER NOT NULL,
    millis INTEGER,
    machine INTEGER REFERENCES machines (machine),
    over_line INTEGER NOT NULL DEFAULT 0 CHECK (over_line IN (0, 1)),
    PRIMARY KEY (work, at, test),
    FOREIGN KEY (work, at) REFERENCES timed (work, at)
);
INSERT INTO timed_tests (work, at, test, passed, millis, machine, over_line)
SELECT work, at, test, passed, millis, machine, over_line FROM kept_timed_tests;
CREATE TABLE timed_steps (
    reading INTEGER NOT NULL REFERENCES timed (reading),
    command TEXT NOT NULL,
    step TEXT NOT NULL,
    unit TEXT NOT NULL,
    machine INTEGER REFERENCES machines (machine),
    millis INTEGER NOT NULL,
    PRIMARY KEY (reading, command, step, unit, machine)
);
INSERT INTO timed_steps (reading, command, step, unit, machine, millis)
SELECT t.reading, s.command, s.step, s.unit, s.machine, s.millis
FROM kept_timed_steps s JOIN timed t ON t.work = s.work AND t.at = s.at;
DROP TABLE kept_timed_steps;
DROP TABLE kept_timed_tests;
DROP TABLE kept_timed_jobs;
DROP TABLE kept_timed;
