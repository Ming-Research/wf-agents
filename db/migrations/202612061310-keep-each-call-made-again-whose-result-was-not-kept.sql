-- A call of a tool whose file says its results are not kept (`kept = false`) keeps no result in `results`. Where the
-- engine lost its result before a round was given it, the call is made again, and each time is kept here.
CREATE TABLE made_again (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    halt INTEGER NOT NULL,
    PRIMARY KEY (work, at),
    FOREIGN KEY (work, halt) REFERENCES halted (work, halt)
);
