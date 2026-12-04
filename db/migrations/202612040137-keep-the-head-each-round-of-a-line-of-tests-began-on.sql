-- The engine keeps the head of the work each round of a line that changes only the project's tests began on, in the new
-- table `began_on`, before the round's program is started. A round kept before has no row: what it changed is counted
-- from the latest head the records hold, as it was.

-- A round of a line that changes only the project's tests began on this head of the work (`head`, whole; NULL where the
-- branch held no change of its own), which its carrier read and the engine kept before the round's program was started:
-- what the round changed is counted from it. A round kept before this was kept has none.
CREATE TABLE began_on (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    run INTEGER NOT NULL,
    round INTEGER NOT NULL,
    head TEXT,
    PRIMARY KEY (work, at),
    UNIQUE (work, run, round)
);
