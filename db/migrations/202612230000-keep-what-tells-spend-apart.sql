-- What tells spend apart is kept: how long the written tokens of a call are kept in the cache, what a ping and a fork
-- ran on, and how the windows of an account's usage stood over time. What was kept before says none of it: NULL.
ALTER TABLE spent ADD COLUMN cache_written_long_tokens INTEGER;
ALTER TABLE pinged ADD COLUMN cache_written_long_tokens INTEGER;
ALTER TABLE forked ADD COLUMN cache_written_long_tokens INTEGER;
ALTER TABLE fork_paid ADD COLUMN cache_written_long_tokens INTEGER;
ALTER TABLE pinged ADD COLUMN program TEXT;
ALTER TABLE pinged ADD COLUMN model TEXT;
ALTER TABLE pinged ADD COLUMN account TEXT;
ALTER TABLE forked ADD COLUMN program TEXT;
ALTER TABLE forked ADD COLUMN model TEXT;
ALTER TABLE forked ADD COLUMN account TEXT;
ALTER TABLE fork_paid ADD COLUMN program TEXT;
ALTER TABLE fork_paid ADD COLUMN model TEXT;
ALTER TABLE fork_paid ADD COLUMN account TEXT;

CREATE TABLE account_readings (
    n INTEGER PRIMARY KEY,
    account INTEGER NOT NULL REFERENCES accounts (n),
    window TEXT NOT NULL CHECK (window <> ''),
    time INTEGER NOT NULL,
    utilization REAL,
    resets INTEGER,
    length INTEGER,
    refused INTEGER NOT NULL
) STRICT;
CREATE INDEX account_readings_of_a_window ON account_readings (account, window, n);
CREATE INDEX account_readings_by_time ON account_readings (time);
