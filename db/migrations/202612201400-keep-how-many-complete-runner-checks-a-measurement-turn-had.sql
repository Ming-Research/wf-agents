-- A turn on an engine-only machine keeps how many checks of the machine's runners were complete while it was held, so that
-- a turn that was not marked disturbed can be told from one the engine looked at and from one it could not look at. A
-- turn kept before this, and a turn on any other machine, has none.
ALTER TABLE machine_holds ADD COLUMN runner_checks_complete INTEGER CHECK (runner_checks_complete >= 0);
