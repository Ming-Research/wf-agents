-- What the engine said in an observation of a looped session, by the work, the line and the looped session, so that it
-- says each once and none of a work and line while the latest of them is not handled.
CREATE TABLE reported_loops (
    work INTEGER NOT NULL REFERENCES works (number),
    line TEXT NOT NULL,
    session INTEGER NOT NULL,
    observation INTEGER NOT NULL REFERENCES observations (number),
    PRIMARY KEY (observation),
    UNIQUE (work, line, session)
);
