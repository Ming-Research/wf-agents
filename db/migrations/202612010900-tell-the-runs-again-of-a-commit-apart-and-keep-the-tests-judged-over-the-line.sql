-- From version 50 of the schema to version 51: a run of the project's CI says which run again of its commit it is, `again`,
-- so that the check before a merge can run the same tests of one commit again more than once and keep each run; and a
-- test of a run says whether the check judged it to have taken longer than the project's limit for one test,
-- `over_line`. A database kept before has runs none of which was run again (0) and tests the check judged none of
-- (0), which is what it recorded. The version's one row is replaced last.
ALTER TABLE timed ADD COLUMN again INTEGER NOT NULL DEFAULT 0;
ALTER TABLE timed_tests ADD COLUMN over_line INTEGER NOT NULL DEFAULT 0 CHECK (over_line IN (0, 1));

UPDATE schema_version SET version = 51;
