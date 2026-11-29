-- From version 46 of the schema to version 47: the owner may let a work through the pause of everything, which is kept
-- in a new table under the row of the pause it was made under; a file made before holds no work let through. The
-- version's one row is replaced last.
CREATE TABLE let_through (
    pause INTEGER NOT NULL REFERENCES switches (n),
    work INTEGER NOT NULL REFERENCES works (number),
    time INTEGER NOT NULL,
    PRIMARY KEY (pause, work)
);

UPDATE schema_version SET version = 47;
