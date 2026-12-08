-- Where each table of a work ends in the store is found as one row of an index, so that a save reads of what the store
-- holds only that, and writes what comes after it: a work that never ends grows for as long as it runs, and is saved
-- after each thing that happens to it. The tables kept by place find it by their key; these find it by these indexes.
CREATE INDEX contents_by_version ON contents (work, version);
CREATE INDEX given_in_order ON given (work);
CREATE INDEX back_in_order ON back (work);
CREATE INDEX halts_in_order ON halts (work);
CREATE INDEX results_in_order ON results (work);
CREATE INDEX spent_in_order ON spent (work);
CREATE INDEX observations_of_work ON observations (work);
