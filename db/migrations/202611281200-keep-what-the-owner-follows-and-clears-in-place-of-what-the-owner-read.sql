-- From version 40 of the schema to version 41: the engine keeps whether the owner follows an item, each place the owner
-- cleared what was new in it, in place of the versions the owner read. The table
-- `owner_read` is put aside, the store step of this migration (`tables::follow_what_has_unread_replies`) follows each
-- work whose cells replied with something the owner had not read, from just before the earliest such reply, and takes
-- the table out; a work that has no such reply is not followed. The version's one row is replaced last, here.
ALTER TABLE owner_read RENAME TO owner_read_before_41;

-- The work's item came to be followed (1) or ceased to be (0), as of this place in the work's order; the latest row
-- says which it is, and none that it is not followed. `cause` is why it came to be followed: `added` (it was added
-- with the follow option, which the command line sets), `asked` (someone asked for it, with `why` where they gave a
-- reason) or `upgraded` (it was followed as the store was brought to this version, for a reply the owner had not
-- read). `baseline` is the place after which what is written is new to the owner while the row stands, if no clear is
-- later; NULL where nothing is read.
CREATE TABLE follows (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    followed INTEGER NOT NULL CHECK (followed IN (0, 1)),
    cause TEXT NOT NULL CHECK (cause IN ('added', 'asked', 'upgraded')),
    why TEXT,
    baseline INTEGER,
    PRIMARY KEY (work, at)
);

-- The owner cleared what was new in the work's item at this place in the work's order: all that was written up to the
-- place `upto` is read. What is new in a followed item is what stands after the latest `upto` and the baseline of the
-- latest follow.
CREATE TABLE clears (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    upto INTEGER NOT NULL,
    PRIMARY KEY (work, at)
);

UPDATE schema_version SET version = 41;
