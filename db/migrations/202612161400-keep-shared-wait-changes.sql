CREATE TABLE shared_waits (
    n INTEGER PRIMARY KEY,
    launch INTEGER NOT NULL REFERENCES launches (n),
    time INTEGER NOT NULL,
    scope TEXT NOT NULL CHECK (scope IN ('Coverage', 'Agents', 'Host', 'Account')),
    account TEXT,
    state TEXT NOT NULL CHECK (state IN ('Open', 'Default', 'Held', 'Recovering')),
    cause TEXT CHECK (cause IN ('UsageLimit', 'CannotRun', 'Offline', 'Unavailable')),
    CHECK ((scope = 'Account') = (account IS NOT NULL)),
    CHECK (state <> 'Default' OR scope = 'Account'),
    CHECK ((state IN ('Held', 'Recovering')) = (cause IS NOT NULL)),
    CHECK (scope <> 'Coverage' OR state = 'Open')
);
