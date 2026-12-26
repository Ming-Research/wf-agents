-- The engine says once, in an observation, that the local main of a checkout stays behind through failing updates.
CREATE TABLE reported_behind_checkouts (
    checkout TEXT NOT NULL,
    head TEXT NOT NULL,
    observation INTEGER NOT NULL REFERENCES observations (number),
    PRIMARY KEY (checkout, head)
);
