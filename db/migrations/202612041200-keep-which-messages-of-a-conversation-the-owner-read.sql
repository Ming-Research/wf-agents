-- The engine keeps, for each message of an item's conversation (a cell's reply to the owner's words, a message of the
-- architect in the item's talk), each time the owner marked it read or unread, in the new table `read_marks`; and for
-- each clear which of the item's text it reached, in the new column `reaches` of `clears`: a clear kept before reads as
-- reaching everything, and none written now reaches more than the sections of the item's card. A follow may be kept
-- because the owner said something to one of the work's cells (`said`); the follows are carried across whole to a table
-- that takes the new cause.
ALTER TABLE clears ADD COLUMN reaches TEXT NOT NULL DEFAULT 'everything' CHECK (reaches IN ('everything', 'sections'));

CREATE TABLE read_marks (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('reply', 'talk')),
    block TEXT,
    reply_at INTEGER,
    talk INTEGER,
    read INTEGER NOT NULL CHECK (read IN (0, 1)),
    PRIMARY KEY (work, at),
    CHECK (
        (kind = 'reply' AND block IS NOT NULL AND reply_at IS NOT NULL AND talk IS NULL)
        OR (kind = 'talk' AND talk IS NOT NULL AND block IS NULL AND reply_at IS NULL)
    )
);

CREATE TABLE follows_new (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    followed INTEGER NOT NULL CHECK (followed IN (0, 1)),
    cause TEXT NOT NULL CHECK (cause IN ('added', 'asked', 'upgraded', 'talked', 'said')),
    why TEXT,
    baseline INTEGER,
    PRIMARY KEY (work, at)
);
INSERT INTO follows_new (work, at, followed, cause, why, baseline)
    SELECT work, at, followed, cause, why, baseline FROM follows;
DROP TABLE follows;
ALTER TABLE follows_new RENAME TO follows;
