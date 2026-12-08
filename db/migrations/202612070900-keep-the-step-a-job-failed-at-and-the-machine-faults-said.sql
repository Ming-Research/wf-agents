-- A job of a run says the name of the step that failed it: the new column is NULL for every job kept before, whose step
-- the engine did not keep. What the engine said in an observation of a machine's fault is kept by the machine, the
-- workflow, the job and the step, so that it is not said again while that observation is not handled.
ALTER TABLE timed_jobs ADD COLUMN failed_step TEXT;
CREATE TABLE reported_machine_faults (
    machine TEXT NOT NULL,
    workflow TEXT NOT NULL,
    job TEXT NOT NULL,
    step TEXT NOT NULL,
    observation INTEGER NOT NULL REFERENCES observations (number),
    PRIMARY KEY (observation)
);
