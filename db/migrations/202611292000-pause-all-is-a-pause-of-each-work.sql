-- From version 46 of the schema to version 47: Pause all, and the engine's pause of the works going on as it starts, are
-- no longer a pause of the installation but one pause of each work, written in a batch. The table of the batches is
-- added, and each pause may name the batch it was written in; no row is changed, so every pause kept before names none.
-- The rows of the retired switch `everything_paused` stay as what was. The version's one row is replaced last.
CREATE TABLE pause_batches (
    n INTEGER PRIMARY KEY,
    time INTEGER NOT NULL
);

ALTER TABLE pauses ADD COLUMN batch INTEGER REFERENCES pause_batches (n);

UPDATE schema_version SET version = 47;
