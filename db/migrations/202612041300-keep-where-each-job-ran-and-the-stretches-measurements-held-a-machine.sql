-- Where each job of a run ran: the machine as the projects declare its runner, the runner GitHub names and when the host
-- created the job. Each job kept before has none of the three, which is no machine and no runner known.
ALTER TABLE timed_jobs ADD COLUMN machine TEXT;
ALTER TABLE timed_jobs ADD COLUMN runner TEXT;
ALTER TABLE timed_jobs ADD COLUMN created_at INTEGER;
-- The stretches in which measurements held a machine or waited for it, which the engine saw begin and end, and what the
-- engine said of a machine's load that went past its own history.
CREATE TABLE machine_holds (
    machine TEXT NOT NULL,
    began INTEGER NOT NULL,
    ended INTEGER NOT NULL,
    PRIMARY KEY (machine, began)
);
CREATE TABLE reported_loads (
    machine TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('queue', 'hold')),
    observation INTEGER NOT NULL REFERENCES observations (number),
    PRIMARY KEY (observation)
);
