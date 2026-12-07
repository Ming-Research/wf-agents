-- What the engine said in an observation of a session that began near its limit, by the work and the line, so that it
-- says it once while the latest of them is not handled.
CREATE TABLE reported_starts (
    work INTEGER NOT NULL REFERENCES works (number),
    line TEXT NOT NULL,
    observation INTEGER NOT NULL REFERENCES observations (number),
    PRIMARY KEY (observation)
);
