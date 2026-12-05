-- A measurement runs in slices, each a run of its workflow kept in `timed` with its jobs: `slice` says which slice of
-- the measurement's runs a run is, from 0, so that the slices of one measurement are runs of their own. It is 0 for
-- every other run, and for every run kept before, a measurement's one run then being its first slice.
ALTER TABLE timed ADD COLUMN slice INTEGER NOT NULL DEFAULT 0;
