-- From version 44 of the schema to version 45: the switches of the installation, whether the sessions of works that wait
-- are kept warm, whether the engine may move to another account at a usage limit and whether every work is paused, are
-- kept in one table, and the three tables that kept one each are taken out. Each row of them is carried across whole, in
-- the order of its time, and where two have the same time, of the switch (the order they are named in) and then of the
-- place the row had; each keeps its latest row as its state. Every row of the first two was the owner's, as only the
-- owner switched them; a pause of everything keeps who set it. The version's one row is replaced last.
CREATE TABLE switches (
    n INTEGER PRIMARY KEY,
    switch TEXT NOT NULL CHECK (switch IN ('keep_warm', 'moving_on', 'everything_paused')),
    is_on INTEGER NOT NULL CHECK (is_on IN (0, 1)),
    by TEXT NOT NULL CHECK (by IN ('Owner', 'Engine')),
    time INTEGER NOT NULL
);

INSERT INTO switches (n, switch, is_on, by, time)
SELECT row_number() OVER (ORDER BY time, source, old_n), switch, is_on, who, time
FROM (
    SELECT 'keep_warm' AS switch, warm AS is_on, 'Owner' AS who, time, 1 AS source, n AS old_n FROM keep_warm
    UNION ALL
    SELECT 'moving_on', moving, 'Owner', time, 2, n FROM moving_on
    UNION ALL
    SELECT 'everything_paused', paused, pauser, time, 3, n FROM everything_paused
);

DROP TABLE keep_warm;
DROP TABLE moving_on;
DROP TABLE everything_paused;

UPDATE schema_version SET version = 45;
