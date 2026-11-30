-- From version 47 of the schema to version 48: an observation the engine added, for a work that had ended and so had no
-- pause to say what was refused it, says which work it was added for, in `engine_work`: that is what says it was the
-- engine's, and not an architect's or a run's. Every observation kept so far is none of the engine's, so the column is
-- null for each; a row of an architect's shape (no run, round or `n`, with its own text) is the only one that may hold
-- it. The version's one row is replaced last.
ALTER TABLE observations ADD COLUMN engine_work INTEGER REFERENCES works (number)
    CHECK (engine_work IS NULL OR work IS NULL);

UPDATE schema_version SET version = 48;
