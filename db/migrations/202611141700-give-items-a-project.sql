-- An item belongs to the project it was added to, by the name the installation's settings give it. An item kept before
-- belonged to the one project the installation had, which had no name, and is kept with none.
ALTER TABLE items ADD COLUMN project TEXT;
