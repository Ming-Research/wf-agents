-- A batch of the tool `act` may close pull requests of its project's repository: the batch is kept with what its call's
-- result says of it and each pull request it closes, and the call waits for the host. A database made before had no
-- such batch, so both tables start empty and no row kept before reads otherwise.
CREATE TABLE pull_closings (
    work INTEGER NOT NULL,
    call INTEGER NOT NULL,
    project TEXT NOT NULL,
    made TEXT NOT NULL,
    at INTEGER NOT NULL,
    PRIMARY KEY (work, call),
    FOREIGN KEY (work, call) REFERENCES halted (work, halt)
);

CREATE TABLE pull_closes (
    work INTEGER NOT NULL,
    call INTEGER NOT NULL,
    n INTEGER NOT NULL,
    pull INTEGER NOT NULL,
    said TEXT NOT NULL,
    PRIMARY KEY (work, call, n),
    UNIQUE (work, call, pull),
    FOREIGN KEY (work, call) REFERENCES pull_closings (work, call)
);
