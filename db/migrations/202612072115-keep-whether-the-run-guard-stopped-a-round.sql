-- A round that ended keeps whether the run guard stopped it, which the walk reads to abandon the run of a work that
-- never ends whose round it stopped twice. No round kept so far is read as stopped so: the walk then pauses such a work
-- as before, the failure kept with what came back of the round.
ALTER TABLE returned ADD COLUMN guarded INTEGER NOT NULL DEFAULT 0 CHECK (guarded IN (0, 1));
