-- A pause a person made for the owner to decide is kept as such, so that the owner's count of what waits on them has it
-- and an architect's act does not let it on. The pauses kept before it was kept wait on no one in this way.
ALTER TABLE pauses ADD COLUMN waits_on_owner INTEGER NOT NULL DEFAULT 0 CHECK (waits_on_owner IN (0, 1));
