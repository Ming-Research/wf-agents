-- The current notice is the latest event of a project. A withdrawal has no text.
-- Hidden from agents: the architect reads its own project through look.
CREATE TABLE project_notices (
    project TEXT NOT NULL,
    revision INTEGER NOT NULL CHECK (revision > 0),
    text TEXT,
    at INTEGER NOT NULL,
    actor TEXT NOT NULL,
    why TEXT NOT NULL,
    PRIMARY KEY (project, revision)
) WITHOUT ROWID;
