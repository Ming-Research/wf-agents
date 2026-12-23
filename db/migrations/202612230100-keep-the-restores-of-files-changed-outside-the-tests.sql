-- The engine is to put back the files the round of this number of the run changed outside the project's tests, which
-- is kept before the work's branch is touched: the head of the work the round began on (`began`, NULL where the branch
-- held no change of its own), the commit that holds the agent's version of the files (`agents`, NULL where they could
-- not be looked for) and the files (`files`, JSON; none where they could not be looked for). What came of it is in
-- `restored`; the latest restore of a round with no row there is owed.
CREATE TABLE restores (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    run INTEGER NOT NULL,
    round INTEGER NOT NULL,
    began TEXT,
    agents TEXT,
    files TEXT NOT NULL, -- Hidden from agents.
    PRIMARY KEY (work, at)
);

-- What came of the restore kept at `of_at` in `restores` (`outcome`, JSON): the files were put back, a person changed
-- what the round left, or there was nothing to put back.
CREATE TABLE restored (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    of_at INTEGER NOT NULL,
    outcome TEXT NOT NULL,
    PRIMARY KEY (work, at),
    FOREIGN KEY (work, of_at) REFERENCES restores (work, at)
);
