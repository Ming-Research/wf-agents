-- The engine keeps each launch, the settings text it read, the flow versions it installed and how it ended where it
-- said, which a new database has and a database migrated from before it lacked; and each thing that happened to a work
-- keeps the launch that took it. A moment kept so far was taken by a launch no one noted, so its launch is null.
-- The text of the installation's settings (`install.toml`) as the engine read it as it started, once for each text, by
-- its digest (SHA-1, in hexadecimal). It holds the paths of this machine, so agents are not given it: the owner and the
-- assistant read it from the store's file, and an agent sees which launches ran with the same text by `launches.settings`.
CREATE TABLE settings_texts (
    digest TEXT PRIMARY KEY,
    text TEXT NOT NULL -- Hidden from agents.
);

-- The engine ran on this store from `time`, `n` counting from one in the order of the starts: one row for each start
-- that got as far as running, with the program as it names itself (`program`: its version and the commit it was built
-- from, as `wf-agents --version` says them, `unknown` where the build was given none) and the digest of the settings
-- text it read (`settings`, a row of `settings_texts`; null for an engine that ran on a script, which reads no
-- settings). A start refused before the store was opened (a settings file that does not read, a data directory another
-- engine holds) is in no row: the engine's log says it. It is the installation's, not a work's.
CREATE TABLE launches (
    n INTEGER PRIMARY KEY,
    time INTEGER NOT NULL,
    program TEXT NOT NULL,
    settings TEXT REFERENCES settings_texts (digest)
);

-- The version of each flow the launch installed, by the flow's name: a row of `flows`.
CREATE TABLE launch_flows (
    launch INTEGER NOT NULL REFERENCES launches (n),
    name TEXT NOT NULL,
    version TEXT NOT NULL REFERENCES flows (version),
    PRIMARY KEY (launch, name)
);

-- How a launch ended, where the engine could say: `Stopped` (the stop the owner asked for, which `stops` says was asked,
-- ended it), `Signal` (the program was sent TERM, INT or HUP; `why` names it), `Fault` (the engine's loop failed, or
-- the engine could not go on from the store, which `why` says) or `Server` (the server of the pages ended first). A
-- launch that has no row here and is followed by a later launch ended without saying how: it was killed, the machine
-- lost power, or it failed past saying so. The latest launch with no row may be running.
CREATE TABLE launch_ends (
    launch INTEGER PRIMARY KEY REFERENCES launches (n),
    time INTEGER NOT NULL,
    how TEXT NOT NULL CHECK (how IN ('Stopped', 'Signal', 'Fault', 'Server')),
    why TEXT NOT NULL
);

ALTER TABLE moments ADD COLUMN launch INTEGER REFERENCES launches (n);
