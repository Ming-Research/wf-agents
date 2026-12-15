-- Whether a tool-only finish waits for verified progress and the dispositions kept with its results.
-- Hidden from agents.
CREATE TABLE call_progress (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    evidence TEXT NOT NULL,
    PRIMARY KEY (work, at)
);

ALTER TABLE pull_closings ADD COLUMN progress TEXT;
