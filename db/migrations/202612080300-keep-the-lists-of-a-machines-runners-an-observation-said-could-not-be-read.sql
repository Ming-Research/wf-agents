-- An observation that says lists of a machine's runners could not be read keeps which lists it named, by their kind and
-- name, so that the engine says it once while it is not handled, and again once it is handled only for a list it did
-- not name.
CREATE TABLE reported_runner_layers (
    machine TEXT NOT NULL,
    layer TEXT NOT NULL CHECK (layer IN ('repository', 'organisation')),
    name TEXT NOT NULL,
    observation INTEGER NOT NULL REFERENCES observations (number),
    PRIMARY KEY (observation, layer, name)
);
