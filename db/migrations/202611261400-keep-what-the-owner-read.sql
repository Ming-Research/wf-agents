-- The engine keeps what the owner read, in a row of `owner_read` for each version read. A place in the work's order
-- holds the versions read together. Each row names a version by its block and the place of the entry that wrote it,
-- as in `contents`. Versions with no row are unread. The migration creates the table empty.
CREATE TABLE owner_read (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    block TEXT NOT NULL,
    version INTEGER NOT NULL,
    PRIMARY KEY (work, at, block, version)
);
