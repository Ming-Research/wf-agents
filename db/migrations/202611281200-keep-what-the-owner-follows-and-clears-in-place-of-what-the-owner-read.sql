-- From version 39 of the schema to version 40: the engine keeps whether the owner follows an item, each place the owner
-- cleared what was new in it, and the channel a request came by, in place of the versions the owner read. The table
-- `owner_read` is put aside, the store step of this migration (`tables::follow_what_has_unread_replies`) follows each
-- work whose cells replied with something the owner had not read, from just before the earliest such reply, and takes
-- the table out; a work that has no such reply is not followed. The version's one row is replaced last, here.
ALTER TABLE owner_read RENAME TO owner_read_before_40;

-- The work's item came to be followed (1) or ceased to be (0), as of this place in the work's order; the latest row says
-- which it is, and none that it is not followed. `cause` is why it came to be followed: `added` (it was added by the
-- command line), `asked` (someone asked for it, with `why` where they gave a reason) or `upgraded` (it was followed as
-- the store was brought to this version, for a reply the owner had not read). `baseline` is the place after which what
-- is written is new to the owner while the row stands, if no clear is later; NULL where nothing is read.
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

-- The channel the request came by that made the entry at this place of the work: `Page`, the owner's page, or
-- `CommandLine`, which the architect and the owner's assistant use. Kept for a person's write, a cancel and a reopen,
-- which are new to the owner only where they came by the command line. An entry of another kind has no row.
CREATE TABLE channels (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    channel TEXT NOT NULL CHECK (channel IN ('Page', 'CommandLine')),
    PRIMARY KEY (work, at)
);

UPDATE schema_version SET version = 40;
