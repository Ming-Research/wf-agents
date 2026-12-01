-- An item may name a branch or a pull request its work continues, from whose head the work starts. An item kept before
-- continues nothing, and is kept with none.
ALTER TABLE items ADD COLUMN continues TEXT;
