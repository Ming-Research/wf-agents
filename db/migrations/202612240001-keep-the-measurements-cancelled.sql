-- Each measurement of a call of `run_tests` that the owner or the overseer cancelled, by its place among those the
-- request names: who cancelled it, and why, are the row of `acted` at the same place.
CREATE TABLE measure_cancelled (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    call INTEGER NOT NULL,
    place INTEGER NOT NULL,
    PRIMARY KEY (work, at),
    FOREIGN KEY (work, call) REFERENCES halted (work, halt)
);
