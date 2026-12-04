-- The engine keeps, once for each minute it runs, how much of the processor its process used, how long its loop was busy
-- and, for each route of the owner's pages, how many requests were answered, failed or given up and how long they took.
-- What the engine measured of its own load over one stretch of about a minute, that ended at `time` (milliseconds since
-- the start of 1970, by the engine's loop). `span_ms` is how long the stretch was by a clock that does not jump, so
-- that a stretch that covers more than a minute (one whose processor could not be read is covered by the next) is
-- told from the rest; `cpu_ms` is the processor time the engine's own process used in it (the programs it runs are not
-- counted); `loop_busy_ms` is how long the engine's loop took what came to it in the stretch, and `loop_longest_ms` the
-- longest it took one thing. `requests`, `failures`, `aborted` and `total_ms` are the sums over every route of the same
-- columns of the sample's rows in `request_samples`, written with them in one transaction: a day's request figures are
-- read from them, and a read of eight weeks summing the rows of the routes took 191 ms where summing these took 25 ms.
-- A minute the engine did not run has no row: it is not recorded, and is not zero. `launch` is the launch of the engine
-- that measured it. It is the installation's, not a work's.
CREATE TABLE load_samples (
    time INTEGER PRIMARY KEY,
    launch INTEGER NOT NULL REFERENCES launches (n),
    span_ms INTEGER NOT NULL CHECK (span_ms > 0),
    cpu_ms INTEGER NOT NULL,
    loop_busy_ms INTEGER NOT NULL,
    loop_longest_ms INTEGER NOT NULL,
    requests INTEGER NOT NULL,
    failures INTEGER NOT NULL CHECK (failures <= requests),
    aborted INTEGER NOT NULL,
    total_ms INTEGER NOT NULL
);

-- A way into the owner's pages that the engine counts the requests of: the method and the route as its table gives it
-- (`/api/v1/works/{work}`, not the address asked for), once for each pair.
CREATE TABLE request_routes (
    id INTEGER PRIMARY KEY,
    method TEXT NOT NULL,
    route TEXT NOT NULL,
    UNIQUE (method, route)
);

-- What the pages asked of one route in the stretch of the sample at `time`: `requests` is how many were answered,
-- `failures` how many of those were answered with a fault of the engine's (5xx), `total_ms` how long they took in all
-- from the engine taking the request to giving the answer, and `max_ms` the longest of them. `aborted` is how many were
-- given up before an answer was given, as one whose handler failed or whose page closed the connection, and they
-- are in no other count. A route no one asked in the stretch has no row.
CREATE TABLE request_samples (
    time INTEGER NOT NULL REFERENCES load_samples (time),
    route INTEGER NOT NULL REFERENCES request_routes (id),
    requests INTEGER NOT NULL,
    failures INTEGER NOT NULL CHECK (failures <= requests),
    aborted INTEGER NOT NULL,
    total_ms INTEGER NOT NULL,
    max_ms INTEGER NOT NULL,
    PRIMARY KEY (time, route)
);
