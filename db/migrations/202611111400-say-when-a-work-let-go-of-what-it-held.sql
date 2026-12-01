-- A work that has ended says when what it held outside the engine was let go. No work kept before had let go of
-- anything, so the table is made empty.
CREATE TABLE released (
    work INTEGER PRIMARY KEY REFERENCES works (number),
    at INTEGER NOT NULL
);
