-- A try keeps whether its program compacted the session before the first call to the model, as its stream said, which a
-- round's miss of the prompt cache is told apart by. A try kept before is kept with 0: the stream did not say, and the
-- size of its first prompt is all that tells it.
ALTER TABLE measured ADD COLUMN compacted_first INTEGER NOT NULL DEFAULT 0;
