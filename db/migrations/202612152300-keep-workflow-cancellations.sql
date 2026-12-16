-- The intent saved before cancelling the first attempt of a run started by a tool call's push, and GitHub's answer.
-- Hidden from agents.
CREATE TABLE workflow_cancellations (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    call INTEGER NOT NULL,
    repository TEXT NOT NULL,
    run INTEGER NOT NULL,
    answered INTEGER NOT NULL CHECK (answered IN (0, 1)),
    state TEXT NOT NULL,
    PRIMARY KEY (work, at),
    UNIQUE (work, call, repository, run, answered),
    FOREIGN KEY (work, call) REFERENCES halted (work, halt)
);
