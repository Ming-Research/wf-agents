-- A machine's load observation may now be of the kind `requests`: the fast requests of a project took more of the
-- machine than the project's own history, or one request was longer than its earlier ones, which the table's check
-- lists, so the table is made anew with the rows it holds.
ALTER TABLE reported_loads RENAME TO reported_loads_before;
CREATE TABLE reported_loads (
    machine TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('queue', 'hold', 'beside', 'requests')),
    observation INTEGER NOT NULL REFERENCES observations (number),
    PRIMARY KEY (observation)
);
INSERT INTO reported_loads (machine, kind, observation) SELECT machine, kind, observation FROM reported_loads_before;
DROP TABLE reported_loads_before;
