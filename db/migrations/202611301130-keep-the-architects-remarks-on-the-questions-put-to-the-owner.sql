-- The architect's remarks on the questions put to the owner are kept, each an entry of the question's work that names
-- the version of the question it is on. A database kept before has none.
CREATE TABLE remarks (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    question TEXT NOT NULL,
    version INTEGER NOT NULL,
    text TEXT NOT NULL,
    PRIMARY KEY (work, at),
    FOREIGN KEY (work, version) REFERENCES questions (work, at)
);
