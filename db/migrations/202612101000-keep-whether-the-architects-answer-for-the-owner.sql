-- The switch of the installation that lets the architects answer the questions put to the owner is kept among the
-- switches, so that the name check of the table allows it. The table is made anew rather than altered, so that a
-- database migrated to this holds the same table as one made with it. Each row is carried across whole, and the new
-- switch has no row: it stands off until the owner turns it on.
CREATE TABLE switches_new (
    n INTEGER PRIMARY KEY,
    switch TEXT NOT NULL CHECK (switch IN ('keep_warm', 'moving_on', 'architect_answers', 'everything_paused')),
    is_on INTEGER NOT NULL CHECK (is_on IN (0, 1)),
    by TEXT NOT NULL CHECK (by IN ('Owner', 'Engine')),
    time INTEGER NOT NULL
);
INSERT INTO switches_new (n, switch, is_on, by, time) SELECT n, switch, is_on, by, time FROM switches;
DROP TABLE switches;
ALTER TABLE switches_new RENAME TO switches;
