-- Each round the owner or the overseer asked to end, at the place of their act: who asked, and why, are the row of
-- `acted` at the same place. The round is stopped, and fails for it.
CREATE TABLE end_asked (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    run INTEGER NOT NULL,
    round INTEGER NOT NULL,
    PRIMARY KEY (work, at),
    FOREIGN KEY (work, run) REFERENCES started (work, run)
);
