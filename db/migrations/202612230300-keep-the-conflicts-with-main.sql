-- Main could not be merged into the work's branch as the run started: main's head that did not merge (`main`, whole)
-- and the files in conflict (`files`, JSON). Kept once for each run.
CREATE TABLE main_conflicts (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    run INTEGER NOT NULL,
    main TEXT NOT NULL,
    files TEXT NOT NULL,
    PRIMARY KEY (work, at),
    UNIQUE (work, run)
);
