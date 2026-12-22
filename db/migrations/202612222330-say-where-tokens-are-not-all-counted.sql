-- What a round, a keep-warm ping and a fork took, and what a work paid for a fork of another's, says whether some count of its tokens is not known, `uncounted`: the
-- agents' program did not give it, and nothing else it gave makes it known. It is apart from `unpriced`, which says a
-- cost is not known: the program may tell a cost whose tokens it did not. What was kept before is 0, as it was read.
ALTER TABLE spent ADD COLUMN uncounted INTEGER NOT NULL DEFAULT 0;
ALTER TABLE pinged ADD COLUMN uncounted INTEGER NOT NULL DEFAULT 0;
ALTER TABLE forked ADD COLUMN uncounted INTEGER NOT NULL DEFAULT 0;
ALTER TABLE fork_paid ADD COLUMN uncounted INTEGER NOT NULL DEFAULT 0;
