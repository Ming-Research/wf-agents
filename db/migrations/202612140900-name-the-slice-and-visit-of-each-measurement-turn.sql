-- The old records have a time but no slice or visit. Keep them with the legacy defaults.
ALTER TABLE machine_holds RENAME TO machine_holds_before_slices;
CREATE TABLE machine_holds (
    work INTEGER NOT NULL REFERENCES works (number),
    asking TEXT NOT NULL,
    measure TEXT NOT NULL,
    again INTEGER NOT NULL,
    machine TEXT NOT NULL,
    asked INTEGER NOT NULL,
    began INTEGER,
    ended INTEGER NOT NULL,
    cores INTEGER,
    how TEXT NOT NULL CHECK (
        how IN ('finished', 'job_failed', 'cancelled', 'over_limit', 'unended', 'stopped', 'paused', 'failed')
    ),
    unseen INTEGER NOT NULL CHECK (unseen IN (0, 1)),
    disturbed INTEGER NOT NULL DEFAULT 0 CHECK (disturbed IN (0, 1)),
    slice INTEGER NOT NULL DEFAULT -1 CHECK (slice >= -1),
    visit INTEGER NOT NULL DEFAULT 0 CHECK (visit >= 0),
    PRIMARY KEY (work, asking, measure, again, slice, asked, visit)
);
INSERT INTO machine_holds (work, asking, measure, again, machine, asked, began, ended, cores, how, unseen, disturbed)
SELECT work, asking, measure, again, machine, asked, began, ended, cores, how, unseen, disturbed
FROM machine_holds_before_slices;
DROP TABLE machine_holds_before_slices;

ALTER TABLE turns_taken RENAME TO turns_taken_before_slices;
CREATE TABLE turns_taken (
    work INTEGER NOT NULL REFERENCES works (number),
    asking TEXT NOT NULL,
    measure TEXT NOT NULL,
    again INTEGER NOT NULL,
    machine TEXT NOT NULL,
    asked INTEGER NOT NULL,
    began INTEGER NOT NULL CHECK (began >= asked),
    cores INTEGER,
    slice INTEGER NOT NULL DEFAULT -1 CHECK (slice >= -1),
    visit INTEGER NOT NULL DEFAULT 0 CHECK (visit >= 0),
    PRIMARY KEY (work, asking, measure, again, slice, asked, visit)
);
INSERT INTO turns_taken (work, asking, measure, again, machine, asked, began, cores)
SELECT work, asking, measure, again, machine, asked, began, cores FROM turns_taken_before_slices;
DROP TABLE turns_taken_before_slices;
