-- A job that ended without judging the code, as one cancelled, is kept too: that it was cut off, and the first step it
-- ended in without a verdict, NULL where the host named none.
ALTER TABLE timed_jobs ADD COLUMN cut_off INTEGER NOT NULL DEFAULT 0;
ALTER TABLE timed_jobs ADD COLUMN stopped_step TEXT;
