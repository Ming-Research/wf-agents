-- A write is kept with the cell it is said to, where it is said to one, as the owner's entry of the record of what is
-- said is. A write kept before is said to none.
ALTER TABLE written ADD COLUMN said_to TEXT;
