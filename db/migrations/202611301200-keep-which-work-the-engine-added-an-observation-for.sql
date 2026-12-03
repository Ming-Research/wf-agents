-- An observation the engine added, for a work that had ended or whose records it could not read as it started, and so
-- had no pause to say what happened to it, says which work it was added for, in `engine_work`: that is what says it was
-- the engine's, and not an architect's or a run's. Every observation kept so far is none of the engine's, so the column
-- is null for each; a row of an architect's shape (no run, round or `n`, with its own text) is the only one that may
-- hold it.
ALTER TABLE observations ADD COLUMN engine_work INTEGER REFERENCES works (number)
    CHECK (engine_work IS NULL OR work IS NULL);
