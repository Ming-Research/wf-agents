-- A run of the project's CI says the machine the engine placed it on among those its workflow may run on, and why: both
-- columns are null for a run kept before the engine placed runs, which it did not, for a host's command and for a reading
-- of main.
ALTER TABLE timed ADD COLUMN picked_machine TEXT;
ALTER TABLE timed ADD COLUMN picked_why TEXT CHECK (picked_why IN ('build_here', 'first', 'queued', 'only', 'from_title'));
