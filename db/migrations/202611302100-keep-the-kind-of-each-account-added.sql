-- From version 50 of the schema to version 51: an account added says what its credential is, `kind`: `Token`, a token or
-- an API key kept in the login keychain, or `Login`, a login directory in the data directory. Every account added before
-- is a token. The table is made anew rather than altered, so that a database brought to version 51 holds the same table
-- as one made with it, and holds the check that only a row that adds an account has a kind. The version's one row is
-- replaced last.
CREATE TABLE accounts_new (
    n INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    what TEXT NOT NULL CHECK (what IN ('Added', 'Removed', 'Taken')),
    time INTEGER NOT NULL,
    taker TEXT NOT NULL DEFAULT 'Owner' CHECK (taker IN ('Owner', 'Engine')),
    left_resets INTEGER,
    kind TEXT CHECK (kind IN ('Token', 'Login')),
    CHECK ((what = 'Added') = (kind IS NOT NULL))
);
INSERT INTO accounts_new (n, name, what, time, taker, left_resets, kind)
SELECT n, name, what, time, taker, left_resets, CASE WHEN what = 'Added' THEN 'Token' END
FROM accounts;
DROP TABLE accounts;
ALTER TABLE accounts_new RENAME TO accounts;

UPDATE schema_version SET version = 51;
