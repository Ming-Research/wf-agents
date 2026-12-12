-- A turn on a machine that a slice of a measurement took is kept as it is taken, in a table of its own: a turn under way
-- as the engine stopped was lost with the engine's memory, and the engine started again, finding the slice's run on the
-- machine, could not say when the turn was asked for or taken. No turn was kept before, so the table starts with no
-- rows, and a turn lost before it has no `began` in `machine_holds`, as it had none.
CREATE TABLE turns_taken (
    work INTEGER NOT NULL REFERENCES works (number),
    asking TEXT NOT NULL,
    measure TEXT NOT NULL,
    again INTEGER NOT NULL,
    machine TEXT NOT NULL,
    asked INTEGER NOT NULL,
    began INTEGER NOT NULL CHECK (began >= asked),
    cores INTEGER,
    PRIMARY KEY (work, asking, measure, again, asked)
);
