-- A run of a measurement is kept in `timed` with its jobs, and says which measurement it is of: the new column is empty
-- for every run kept before. `machine_holds` held the stretches in which measurements held a machine, which are now
-- worked out from what each measurement's turn came to: a row for each turn asked for. The stretches kept before are not
-- turns of a work and say nothing of how any ended, so the table is made anew without them.
ALTER TABLE timed ADD COLUMN measure TEXT NOT NULL DEFAULT '';
DROP TABLE machine_holds;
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
        how IN ('finished', 'job_failed', 'cancelled', 'over_limit', 'unended', 'stopped', 'failed')
    ),
    unseen INTEGER NOT NULL CHECK (unseen IN (0, 1)),
    PRIMARY KEY (work, asking, measure, again, asked)
);
