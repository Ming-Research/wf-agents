ALTER TABLE returned ADD COLUMN failure TEXT;
ALTER TABLE returned ADD COLUMN obstacle TEXT;
ALTER TABLE returned ADD COLUMN stopped_after_ms INTEGER CHECK (stopped_after_ms >= 0);
