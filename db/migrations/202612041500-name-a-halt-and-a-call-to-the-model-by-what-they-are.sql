-- A call in the records is a call of a tool and no more. What a run rests at until it has its result, whether a tool it
-- asked for, a limit it reached or a wait of the engine's, is a halt: the tables `called` and `calls` are `halted` and
-- `halts`, and their column `call`, and that of `done`, `held` and `results`, is `halt`. A tool's own tables
-- (`short_of_time`, `short_tests`) keep `call`, for they hold only calls of a tool. The calls to the model that
-- `measured` counts are `model_calls`. Tables and columns are renamed in place: the rows, their order and the keys that
-- hold them are as they were, and the foreign keys that named the old table or column name the new one. The cause
-- `Results`, which a run's start keeps as text, is kept as it was: its key `calls` is read as `halts`.
ALTER TABLE called RENAME TO halted;
ALTER TABLE halted RENAME COLUMN call TO halt;
ALTER TABLE done RENAME COLUMN call TO halt;
ALTER TABLE held RENAME COLUMN call TO halt;
ALTER TABLE calls RENAME TO halts;
ALTER TABLE halts RENAME COLUMN call TO halt;
ALTER TABLE results RENAME COLUMN call TO halt;
ALTER TABLE measured RENAME COLUMN calls TO model_calls;
