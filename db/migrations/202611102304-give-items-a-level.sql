-- An item has the level it was given as it was added, and the owner may put it at another, each change kept. An item
-- kept before was given none, and is kept with none.
ALTER TABLE items ADD COLUMN level TEXT;
CREATE TABLE level_changes (
    item INTEGER NOT NULL REFERENCES items (number),
    n INTEGER NOT NULL,
    level TEXT NOT NULL,
    at INTEGER NOT NULL,
    PRIMARY KEY (item, n)
);
