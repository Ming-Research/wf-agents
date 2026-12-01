-- The pull request the host of a work's repository found the work checked through is kept with the work. A work kept
-- before has none kept.
CREATE TABLE pulls (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    number INTEGER NOT NULL,
    url TEXT NOT NULL,
    PRIMARY KEY (work, at)
);
