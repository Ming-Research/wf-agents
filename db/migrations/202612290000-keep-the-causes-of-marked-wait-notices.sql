-- A marked question's awaited event and the queueing of its notice, recorded in the architect's work.
-- The item, question version and remark identify the exact mark in the work of that item.
-- Hidden from agents.
CREATE TABLE wait_wakes (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    item INTEGER NOT NULL REFERENCES items (number),
    version INTEGER NOT NULL,
    remark INTEGER NOT NULL,
    change TEXT NOT NULL,
    PRIMARY KEY (work, at)
);
