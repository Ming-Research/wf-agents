-- A kind of thing the engine's loop takes, once for each: what happened to a work, by the name of the event, with the
-- tool a result is of (`Done run_tests`) or the kind of run a record of the CI is of (`Timed Fast`); a read of the
-- works, by the name the compiler gave the function that read; and anything else by its own name.
CREATE TABLE loop_kinds (
    id INTEGER PRIMARY KEY,
    kind TEXT NOT NULL UNIQUE
);

-- What the engine's loop spent on one kind of thing in the stretch of the sample at `time`: `things` is how many it
-- took, `total_ms` how long they took in all and `max_ms` the longest of them. The row of a sample with the largest
-- `max_ms` is of the thing that took the loop longest in the stretch (`load_samples.loop_longest_ms`), and `total_ms`
-- over the sample's rows adds to `loop_busy_ms`, short of it by under a millisecond a row, as each is cut to whole
-- milliseconds. Which work a thing was of is found by the sample's time in `moments`. A kind the loop took nothing of
-- has no row. A sample kept before this table has none either: what its time went to is not recorded, and is not zero.
CREATE TABLE loop_samples (
    time INTEGER NOT NULL REFERENCES load_samples (time),
    kind INTEGER NOT NULL REFERENCES loop_kinds (id),
    things INTEGER NOT NULL CHECK (things > 0),
    total_ms INTEGER NOT NULL,
    max_ms INTEGER NOT NULL CHECK (max_ms <= total_ms),
    PRIMARY KEY (time, kind)
);
