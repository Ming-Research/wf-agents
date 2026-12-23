-- The architect took back the question in this message of the work's item's talk before the owner chose, for this
-- reason: it counts for nothing and no option of it can be chosen. Hidden from agents.
CREATE TABLE item_talk_withdrawals (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    message INTEGER NOT NULL CHECK (message > 0),
    reason TEXT NOT NULL,
    PRIMARY KEY (work, at),
    UNIQUE (work, message)
);
