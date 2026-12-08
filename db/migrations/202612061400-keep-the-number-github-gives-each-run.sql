-- A run of the project's CI read under several askings, as the rounds of one check read the runs of the round before them,
-- is one run: `run_id` is the number GitHub gives it, which tells a run from every other. It is null for a host's command,
-- which is no run of GitHub's, for a reading of main, and for every run kept before, which no other asking read again.
ALTER TABLE timed ADD COLUMN run_id INTEGER;
