-- The engine keeps each reading it makes of a project's declaration (`wf-agents.toml` on its main), with the text read
-- once for each digest, so that what the engine ran on, and what it said of a declaration it could not use, can be read
-- afterwards.
CREATE TABLE declaration_texts (
    digest TEXT PRIMARY KEY,
    text TEXT NOT NULL
);

CREATE TABLE declaration_readings (
    n INTEGER PRIMARY KEY,
    project TEXT NOT NULL,
    at INTEGER NOT NULL,
    launch INTEGER NOT NULL REFERENCES launches (n),
    commit_id TEXT NOT NULL,
    digest TEXT REFERENCES declaration_texts (digest),
    unusable TEXT,
    observation INTEGER REFERENCES observations (number),
    CHECK (observation IS NULL OR unusable IS NOT NULL)
);
