-- The names of the questions a run's cell waits for once it has finished, as `db/schema.sql` says of `finished`. No
-- run finished before the column was there left one, so its row holds null.
ALTER TABLE finished ADD COLUMN waits_for_questions TEXT;
