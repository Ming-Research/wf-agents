-- An observation that says the windows read of an account's usage did not show the usage limit the account's check met
-- keeps the account, so that the engine says it once while it is not handled.
CREATE TABLE reported_unlike_usages (
    account TEXT NOT NULL,
    observation INTEGER NOT NULL REFERENCES observations (number),
    PRIMARY KEY (observation)
);
