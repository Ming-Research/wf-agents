CREATE TABLE account_usage_ceiling_edits (
    n INTEGER PRIMARY KEY,
    account INTEGER NOT NULL REFERENCES accounts(n),
    window TEXT NOT NULL CHECK (window <> ''),
    percent REAL CHECK (percent >= 0 AND percent <= 100)
) STRICT;

CREATE TABLE account_usage_ceilings (
    account INTEGER NOT NULL REFERENCES accounts(n),
    window TEXT NOT NULL CHECK (window <> ''),
    edit INTEGER NOT NULL REFERENCES account_usage_ceiling_edits(n),
    reading TEXT,
    PRIMARY KEY (account, window)
) STRICT;

ALTER TABLE accounts ADD COLUMN left_ceiling TEXT;
