-- A run of the fast workflow says the commit of main its commit stood on, and the seconds each step of its commands took,
-- so that each step is judged by the history of the same step. A database kept before has runs that stood on no known
-- commit of main and said no step.
ALTER TABLE timed ADD COLUMN base_commit TEXT;
ALTER TABLE timed ADD COLUMN base_time INTEGER;
ALTER TABLE timed ADD COLUMN base_work INTEGER;

CREATE TABLE timed_steps (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    command TEXT NOT NULL,
    step TEXT NOT NULL,
    unit TEXT NOT NULL,
    machine INTEGER REFERENCES machines (machine),
    millis INTEGER NOT NULL,
    PRIMARY KEY (work, at, command, step, unit, machine),
    FOREIGN KEY (work, at) REFERENCES timed (work, at)
);

CREATE TABLE reported_slow_steps (
    base TEXT NOT NULL,
    command TEXT NOT NULL,
    step TEXT NOT NULL,
    unit TEXT NOT NULL,
    machine TEXT NOT NULL,
    observation INTEGER NOT NULL REFERENCES observations (number),
    PRIMARY KEY (base, command, step, unit, machine)
);
