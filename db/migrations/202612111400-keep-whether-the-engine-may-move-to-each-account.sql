-- An account is marked open or closed to moves, which says whether the engine may take it at a usage limit: two more
-- things done to an account, `OpenedToMoves` and `ClosedToMoves`, beside those it had. Every account added before is
-- open to moves, as the engine moved among all of them. The table is made anew rather than altered, so that a database
-- migrated to this holds the same table as one made with it, and holds the check on what is done.
CREATE TABLE accounts_new (
    n INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    what TEXT NOT NULL CHECK (what IN ('Added', 'Removed', 'Taken', 'OpenedToMoves', 'ClosedToMoves')),
    time INTEGER NOT NULL,
    taker TEXT NOT NULL DEFAULT 'Owner' CHECK (taker IN ('Owner', 'Engine')),
    left_resets INTEGER,
    kind TEXT CHECK (kind IN ('Token', 'Login')),
    program TEXT CHECK (program <> ''),
    CHECK ((what = 'Added') = (kind IS NOT NULL)),
    CHECK ((what = 'Added') = (program IS NOT NULL))
);
INSERT INTO accounts_new (n, name, what, time, taker, left_resets, kind, program)
SELECT n, name, what, time, taker, left_resets, kind, program FROM accounts;
DROP TABLE accounts;
ALTER TABLE accounts_new RENAME TO accounts;
