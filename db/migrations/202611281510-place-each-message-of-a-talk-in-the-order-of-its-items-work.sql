-- From version 42 of the schema to version 43: each message of an item's talk is an entry of the item's work, at a
-- place of its own in the order of what happened to the work, so that what is new to the owner in the item and the
-- place the owner clears up to read it as they read every other entry; and a follow may be kept because the owner said
-- something in the item's talk (`talked`). The SQL makes the talk's table anew with `place` beside the one kept before,
-- and the store step of this migration (`tables::place_the_talks_messages`) carries each message across, after the
-- latest entry of its item's work, in the order of their numbers, and puts the new table in the old one's place. The
-- upgrade follows no item for a message kept before. The follows are carried across whole to a table that takes the new
-- cause. The version's one row is replaced last, here.
CREATE TABLE item_talk_placed (
    item INTEGER NOT NULL REFERENCES items (number),
    n INTEGER NOT NULL,
    at INTEGER NOT NULL,
    who TEXT NOT NULL CHECK (who IN ('Owner', 'Architect')),
    after INTEGER NOT NULL,
    text TEXT NOT NULL,
    place INTEGER NOT NULL,
    PRIMARY KEY (item, n),
    UNIQUE (item, place)
);

CREATE TABLE follows_new (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    followed INTEGER NOT NULL CHECK (followed IN (0, 1)),
    cause TEXT NOT NULL CHECK (cause IN ('added', 'asked', 'upgraded', 'talked')),
    why TEXT,
    baseline INTEGER,
    PRIMARY KEY (work, at)
);
INSERT INTO follows_new (work, at, followed, cause, why, baseline)
    SELECT work, at, followed, cause, why, baseline FROM follows;
DROP TABLE follows;
ALTER TABLE follows_new RENAME TO follows;

UPDATE schema_version SET version = 43;
