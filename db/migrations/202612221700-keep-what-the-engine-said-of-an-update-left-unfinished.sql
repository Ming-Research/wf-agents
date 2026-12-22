-- The engine says once, in an observation, that a move of a checkout to a new commit was left unfinished.
CREATE TABLE reported_unfinished_updates (
    checkout TEXT NOT NULL,
    candidate TEXT NOT NULL,
    observation INTEGER NOT NULL REFERENCES observations (number),
    PRIMARY KEY (checkout, candidate)
);
