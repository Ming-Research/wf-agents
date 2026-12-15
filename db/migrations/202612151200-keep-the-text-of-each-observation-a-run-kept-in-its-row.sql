-- The text of an observation a run kept is kept in the observation's own row, as an architect's is, so that a query
-- reads it: it was only in the return the run came back with (`back`), which agents may not read. The table of the
-- observations is made anew so that its check no longer holds the text of a run's null, and each row is carried across
-- whole, with its number, and with the text its return holds. A row whose return has no such text stops the migration,
-- with the file as it was.
--
-- Nine tables name the observations, and have rows that do. The check of their keys is put off to the end of the
-- transaction, so that the table can be dropped and made again under its name with the rows they name carried across
-- in between: a row left out would fail the commit.
PRAGMA defer_foreign_keys = ON;
CREATE TEMP TABLE kept_observations AS
SELECT o.number, o.work, o.run, o.round, o.n,
       COALESCE(o.text, json_extract(b.back, '$.Returned.said.observations[' || (o.n - 1) || ']')) AS text,
       o.project, o.reported_by, o.added_at, o.title, o.engine_work
FROM observations o
LEFT JOIN back b ON b.work = o.work AND b.run = o.run AND b.round = o.round;
DROP TABLE observations;
CREATE TABLE observations (
    number INTEGER PRIMARY KEY,
    work INTEGER,
    run INTEGER,
    round INTEGER,
    n INTEGER,
    text TEXT NOT NULL,
    project TEXT,
    reported_by TEXT,
    added_at INTEGER,
    title TEXT,
    engine_work INTEGER REFERENCES works (number) CHECK (engine_work IS NULL OR work IS NULL),
    UNIQUE (work, run, round, n),
    FOREIGN KEY (work, run, round) REFERENCES back (work, run, round),
    CHECK (
        (work IS NOT NULL AND run IS NOT NULL AND round IS NOT NULL AND n IS NOT NULL
            AND project IS NULL AND reported_by IS NULL AND added_at IS NULL AND title IS NULL)
        OR (work IS NULL AND run IS NULL AND round IS NULL AND n IS NULL
            AND project IS NOT NULL AND reported_by IS NOT NULL AND added_at IS NOT NULL)
    )
);
INSERT INTO observations (number, work, run, round, n, text, project, reported_by, added_at, title, engine_work)
SELECT number, work, run, round, n, text, project, reported_by, added_at, title, engine_work
FROM kept_observations
ORDER BY number;
DROP TABLE kept_observations;
-- Made after the rows are carried across, so that the trigger does not add them to `current_observations` again.
CREATE INDEX observations_of_work ON observations (work);
CREATE TRIGGER index_added_observation AFTER INSERT ON observations
BEGIN
    INSERT INTO current_observations (observation) VALUES (NEW.number);
END;
