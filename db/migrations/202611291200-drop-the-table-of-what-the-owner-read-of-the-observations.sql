-- From version 44 of the schema to version 45: the table `observations_read` is dropped. Nothing wrote a row to it: the
-- page has no mark of an observation read (decision an-observation-says-whether-it-is-handled), and the one route that
-- wrote it was called by nothing. The version's one row is replaced last.
DROP TABLE observations_read;

UPDATE schema_version SET version = 45;
