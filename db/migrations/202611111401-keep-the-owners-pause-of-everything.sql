-- The owner's pause of every work is kept, so that it holds across a stop of the engine. A database made before has
-- none, and the works it holds go on as they did: each held back by its own pause alone.
CREATE TABLE everything_paused (
    n INTEGER PRIMARY KEY,
    paused INTEGER NOT NULL CHECK (paused IN (0, 1)),
    time INTEGER NOT NULL
);
