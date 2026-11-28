-- From version 41 of the schema to version 42: the engine keeps the end of an item by a merge outside the engine, as
-- its own table, beside `cancelled`. The version's one row is replaced last, here.

-- The work's item was ended as merged by pull request `pull` on the host of the project's repository, which was merged
-- outside the engine, with why where whoever ended it said. A row stays: an item so ended is never reopened.
CREATE TABLE merged_outside (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    pull INTEGER NOT NULL,
    why TEXT,
    PRIMARY KEY (work, at)
);

UPDATE schema_version SET version = 42;
