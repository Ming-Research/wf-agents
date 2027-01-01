-- Each machine shares the engine's sample clock. Keep its name once, even on pages before it first reported.
CREATE TABLE build_machines (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL UNIQUE
);

-- CPU and disk wait are hundredths of a percent, load is in hundredths and rates are bytes per second.
CREATE TABLE machine_samples (
    machine INTEGER NOT NULL REFERENCES build_machines (id),
    time INTEGER NOT NULL REFERENCES load_samples (time),
    cpu INTEGER NOT NULL,
    peak_cpu INTEGER NOT NULL CHECK (peak_cpu BETWEEN cpu AND 10000),
    load INTEGER NOT NULL,
    threads INTEGER NOT NULL CHECK (threads > 0),
    used INTEGER NOT NULL,
    total INTEGER NOT NULL CHECK (total > 0),
    stalled INTEGER NOT NULL CHECK (stalled IN (0, 1)),
    wait INTEGER NOT NULL,
    peak_wait INTEGER NOT NULL CHECK (peak_wait BETWEEN wait AND 10000),
    read_rate INTEGER NOT NULL,
    write_rate INTEGER NOT NULL,
    free INTEGER NOT NULL,
    readings INTEGER NOT NULL CHECK (readings > 0),
    PRIMARY KEY (machine, time)
) WITHOUT ROWID;
