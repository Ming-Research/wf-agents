-- Each stop of the engine keeps what the owner chose for the works going on when the engine starts again: `Held` or
-- `GoOn`. A stop kept before the choice existed was held, as every start held the works, so the rows already there read
-- as `Held`.
ALTER TABLE stops ADD COLUMN works TEXT NOT NULL DEFAULT 'Held' CHECK (works IN ('Held', 'GoOn'));
