-- The tool each call asked for and the call that first asked its request are kept beside the halt, whose request stays
-- hidden from agents, and what came of each answer to a `query`, so that agents can see which tools a run asked for,
-- whether it repeated itself and whether its queries failed.
CREATE TABLE tool_calls (
    work INTEGER NOT NULL,
    halt INTEGER NOT NULL,
    tool TEXT,
    first_asked INTEGER,
    PRIMARY KEY (work, halt),
    FOREIGN KEY (work, halt) REFERENCES halted (work, halt)
);

CREATE INDEX tool_calls_in_order ON tool_calls (work);

CREATE TABLE query_outcomes (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    halt INTEGER NOT NULL,
    failed INTEGER NOT NULL CHECK (failed IN (0, 1)),
    reads TEXT NOT NULL,
    PRIMARY KEY (work, at),
    FOREIGN KEY (work, halt) REFERENCES halted (work, halt)
);

-- The calls kept before: their tools are read from their halts, a name that is no tool's name left out. A call that the
-- limit of calls kept as a new request was judged as these calls are, so it first asked itself; the others stay unjudged.
INSERT INTO tool_calls (work, halt, tool, first_asked)
SELECT asked.work, asked.halt,
    CASE WHEN length(asked.name) BETWEEN 1 AND 32 AND asked.name NOT GLOB '*[^a-z_]*' THEN asked.name END,
    new.halt
FROM (SELECT work, halt, rowid AS kept, json_extract(what, '$.Asked.Tool.name') AS name FROM halts) AS asked
LEFT JOIN (
    SELECT DISTINCT progress.work AS work, listed.value AS halt
    FROM call_progress AS progress, json_each(progress.evidence, '$.NewRequests.halts') AS listed
) AS new ON new.work = asked.work AND new.halt = asked.halt
WHERE asked.name IS NOT NULL
ORDER BY asked.kept;
