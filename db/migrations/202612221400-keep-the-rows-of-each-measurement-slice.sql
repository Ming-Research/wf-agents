-- The rows of each slice of a measurement the engine judged, so that an agent reads each round's values with a query and
-- another rule can be tried on them.
CREATE TABLE measurement_columns (
    list INTEGER PRIMARY KEY,
    names TEXT NOT NULL UNIQUE
);

CREATE TABLE measurement_slices (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    columns INTEGER NOT NULL REFERENCES measurement_columns (list),
    reference TEXT,
    twin TEXT,
    too_long_ms INTEGER,
    metrics TEXT,
    PRIMARY KEY (work, at),
    FOREIGN KEY (work, at) REFERENCES timed (work, at)
);

CREATE TABLE measurement_rows (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    line INTEGER NOT NULL,
    side TEXT NOT NULL,
    round INTEGER NOT NULL,
    piece TEXT NOT NULL,
    took REAL NOT NULL,
    cells TEXT NOT NULL,
    PRIMARY KEY (work, at, line),
    FOREIGN KEY (work, at) REFERENCES measurement_slices (work, at)
);
