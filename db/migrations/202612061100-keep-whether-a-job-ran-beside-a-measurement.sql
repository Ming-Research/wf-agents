-- A turn a measurement held on a machine says whether a job that is none of the measurement's was seen on the machine
-- while it ran: the new column is 0 for every turn kept before, which the engine did not look for. A machine's load
-- observation may now be of the kind `beside`, which the table's check lists, so the table is made anew with the rows it
-- holds.
ALTER TABLE machine_holds ADD COLUMN disturbed INTEGER NOT NULL DEFAULT 0 CHECK (disturbed IN (0, 1));
ALTER TABLE reported_loads RENAME TO reported_loads_before;
CREATE TABLE reported_loads (
    machine TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('queue', 'hold', 'beside')),
    observation INTEGER NOT NULL REFERENCES observations (number),
    PRIMARY KEY (observation)
);
INSERT INTO reported_loads (machine, kind, observation) SELECT machine, kind, observation FROM reported_loads_before;
DROP TABLE reported_loads_before;
