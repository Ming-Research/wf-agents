-- What the architect waits for before it can answer the version of the question its remark is on; NULL where the
-- remark says none, and for every remark kept before.
ALTER TABLE remarks ADD COLUMN awaits TEXT;
