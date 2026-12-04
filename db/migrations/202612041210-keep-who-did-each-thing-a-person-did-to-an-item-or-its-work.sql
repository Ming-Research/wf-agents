-- Who did each thing a person did to a work, kept by the place its moment begins at, and who made each change of an
-- item. Nothing kept before is changed or carried across: what was done before who did it was kept has no row of `acted`
-- and a null `by`, which says only that it is not known.
CREATE TABLE acted (
    work INTEGER NOT NULL REFERENCES works (number),
    place INTEGER NOT NULL,
    by TEXT NOT NULL,
    why TEXT,
    PRIMARY KEY (work, place)
);
ALTER TABLE item_changes ADD COLUMN by TEXT;
