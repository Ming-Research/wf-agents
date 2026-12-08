-- An account added says which agents' program it was added for, `program`, so that the engine uses only the accounts of
-- the program it runs. The table is made anew rather than altered, so that a database migrated to this holds the same
-- table as one made with it, and holds the check that only a row that adds an account has a program.
--
-- Nothing recorded before says which program an account was added for, so each row that adds one is given the program
-- the settings of the engine's launch named when it was added: the latest launch at or before the row's time that kept
-- settings. This assumes that settings write the key `program` at the start of a line, as the sample does; a launch that
-- kept no settings, or settings that write the key another way, give `claude`, the program that ran before any other
-- was registered. An account of a login is `codex` whatever the settings say, since only Codex has logins.
CREATE TABLE accounts_new (
    n INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    what TEXT NOT NULL CHECK (what IN ('Added', 'Removed', 'Taken')),
    time INTEGER NOT NULL,
    taker TEXT NOT NULL DEFAULT 'Owner' CHECK (taker IN ('Owner', 'Engine')),
    left_resets INTEGER,
    kind TEXT CHECK (kind IN ('Token', 'Login')),
    program TEXT CHECK (program <> ''),
    CHECK ((what = 'Added') = (kind IS NOT NULL)),
    CHECK ((what = 'Added') = (program IS NOT NULL))
);
INSERT INTO accounts_new (n, name, what, time, taker, left_resets, kind, program)
SELECT a.n, a.name, a.what, a.time, a.taker, a.left_resets, a.kind,
    CASE
        WHEN a.what <> 'Added' THEN NULL
        WHEN a.kind = 'Login' THEN 'codex'
        WHEN (
            SELECT instr(char(10) || t.text, char(10) || 'program = "codex"') > 0
            FROM launches l JOIN settings_texts t ON t.digest = l.settings
            WHERE l.time <= a.time
            ORDER BY l.time DESC
            LIMIT 1
        ) THEN 'codex'
        ELSE 'claude'
    END
FROM accounts a;
DROP TABLE accounts;
ALTER TABLE accounts_new RENAME TO accounts;
