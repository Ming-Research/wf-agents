-- From version 50 of the schema to version 51: each test of a run of the project's CI is kept with the machine it ran
-- on, so that the check before a merge judges what the tests take by the history of the same machine. The machines are
-- kept by name once, as the tests are. A test kept before has no machine (NULL), which says it was not recorded. The
-- version's one row is replaced last.
CREATE TABLE machines (
    machine INTEGER PRIMARY KEY,
    name TEXT NOT NULL UNIQUE
);
ALTER TABLE timed_tests ADD COLUMN machine INTEGER REFERENCES machines (machine);
UPDATE schema_version SET version = 51;
