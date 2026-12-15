CREATE TABLE measurement_recoveries (
    n INTEGER PRIMARY KEY,
    project TEXT NOT NULL,
    branch TEXT NOT NULL,
    workflow TEXT NOT NULL,
    machine TEXT NOT NULL,
    since INTEGER,
    work INTEGER NOT NULL,
    halt INTEGER NOT NULL,
    cleared INTEGER NOT NULL CHECK (cleared IN (0, 1))
);
CREATE INDEX measurement_recoveries_by_target ON measurement_recoveries (project, branch, workflow, machine, n);
