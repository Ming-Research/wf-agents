-- What the engine asks the owner as a run finishes, the question a test of an answer names, is kept with the version of
-- the question it is, in the words the test gave then: no return holds it. A database made before had no such question,
-- so the table starts empty and no row kept before reads otherwise.
CREATE TABLE asked_at_finish (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    question TEXT NOT NULL, -- Hidden from agents.
    PRIMARY KEY (work, at),
    FOREIGN KEY (work, at) REFERENCES questions (work, at)
);
