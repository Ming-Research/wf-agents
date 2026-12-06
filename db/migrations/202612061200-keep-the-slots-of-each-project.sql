-- Each project has slots of its own: a row of the slots set names the project whose slots it says. A row kept before
-- names none (NULL), which says the one number every project shared then, the slots of every project together, until
-- the rows of the projects that the engine keeps as it next starts.
ALTER TABLE slots_set ADD COLUMN project TEXT;
