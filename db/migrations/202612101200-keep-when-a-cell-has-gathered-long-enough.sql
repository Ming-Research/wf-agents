-- The engine keeps, in the new table `gathered`, each time it found the gathering of a cell that gathers long enough.
-- No cell gathered before, so the table starts empty.

-- The engine found a cell's gathering long enough at this place: the cell gathers new versions of some data it
-- watches before it runs, as its file says, and the earliest of them had waited as long as the file says. What the cell
-- gathered before this place then runs it. A version that brings the cell's count up, or anything else new to the
-- cell, runs it with no row here.
CREATE TABLE gathered (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    cell TEXT NOT NULL,
    PRIMARY KEY (work, at)
);
