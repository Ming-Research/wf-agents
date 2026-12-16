CREATE TABLE slot_notices (
    work INTEGER NOT NULL,
    notice INTEGER NOT NULL,
    phase INTEGER NOT NULL CHECK (phase IN (0, 1, 2)),
    candidates TEXT,
    usable INTEGER,
    PRIMARY KEY (work, notice, phase),
    FOREIGN KEY (work, notice) REFERENCES written (work, at),
    CHECK ((phase = 0 AND candidates IS NOT NULL AND usable IS NOT NULL AND usable > 0)
        OR (phase <> 0 AND candidates IS NULL AND usable IS NULL))
);
