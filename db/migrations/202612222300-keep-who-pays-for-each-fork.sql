-- A fork one work asks of another's round is paid for by the asking work: the fork's rows keep who pays, and the payer
-- keeps what it paid. Forks kept before name no payer and count on the work forked, as they did.
ALTER TABLE fork_began ADD COLUMN payer INTEGER REFERENCES works (number);
ALTER TABLE forked ADD COLUMN payer INTEGER REFERENCES works (number);

CREATE TABLE fork_paid (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    forked_work INTEGER NOT NULL REFERENCES works (number),
    run INTEGER NOT NULL,
    round INTEGER NOT NULL,
    usd_micros INTEGER NOT NULL,
    unpriced INTEGER NOT NULL DEFAULT 0,
    uncached_tokens INTEGER NOT NULL,
    cache_written_tokens INTEGER,
    cached_tokens INTEGER NOT NULL,
    output_tokens INTEGER NOT NULL,
    PRIMARY KEY (work, at)
);
