-- A finished run says the block written from outside the work, a new version of which what it wrote waits for, where
-- the engine's own act says one. A run kept before says none, and waits for nothing.
ALTER TABLE finished ADD COLUMN waits_for TEXT;
