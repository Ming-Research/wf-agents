-- Each step of a run keeps the job that reported it, and what the project said of how the step ended, so that the seconds
-- of a step that stopped are not judged as what the step takes; a step of a reading of main, which has no jobs of its own,
-- keeps the result of its job too. A step kept before this has none of the three: its job result is worked out from the
-- jobs of the run it was kept with, where they were kept.
ALTER TABLE timed_steps ADD COLUMN job TEXT;
ALTER TABLE timed_steps ADD COLUMN job_passed INTEGER CHECK (job_passed IN (0, 1));
ALTER TABLE timed_steps ADD COLUMN status TEXT CHECK (status IN ('ok', 'failed'));
