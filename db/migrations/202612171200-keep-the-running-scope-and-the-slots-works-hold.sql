CREATE TABLE run_scope (
    n INTEGER PRIMARY KEY,
    time INTEGER NOT NULL,
    item INTEGER REFERENCES items (number),
    open INTEGER NOT NULL CHECK (open IN (0, 1)),
    by TEXT,
    CHECK (item IS NOT NULL OR open = 0)
);

CREATE TABLE slot_holds (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    holds INTEGER NOT NULL CHECK (holds IN (0, 1)),
    PRIMARY KEY (work, at)
);
