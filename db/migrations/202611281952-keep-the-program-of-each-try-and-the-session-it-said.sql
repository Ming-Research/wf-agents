-- From version 43 of the schema to version 44: each try records the agents' program it ran with, every try kept before
-- having run with `claude`; and the store keeps the session id the program of a try said, in the new table
-- `said_sessions`. The version's one row is replaced last.
ALTER TABLE ran ADD COLUMN program TEXT NOT NULL DEFAULT 'claude';

-- The agents' program of a try of a round of a run, the round's first being one and the try's first in its round
-- being one, said the session it ran in by `id`, the program's own: a program that names the sessions it begins says
-- so, and the line's next round goes on in the session under that id.
CREATE TABLE said_sessions (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    run INTEGER NOT NULL,
    round INTEGER NOT NULL,
    attempt INTEGER NOT NULL,
    id TEXT NOT NULL,
    PRIMARY KEY (work, at),
    FOREIGN KEY (work, run) REFERENCES started (work, run)
);

UPDATE schema_version SET version = 44;
