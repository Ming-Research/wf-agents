-- From version 39 of the schema to version 40: the talk between the owner and the architect in each item is kept, a
-- message at a time. A database kept before has none. The version's one row is changed last.
CREATE TABLE item_talk (
    item INTEGER NOT NULL REFERENCES items (number),
    n INTEGER NOT NULL,
    at INTEGER NOT NULL,
    who TEXT NOT NULL CHECK (who IN ('Owner', 'Architect')),
    after INTEGER NOT NULL,
    text TEXT NOT NULL,
    PRIMARY KEY (item, n)
);
UPDATE schema_version SET version = 40;
