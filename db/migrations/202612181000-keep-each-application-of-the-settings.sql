CREATE TABLE settings_applied (
    n INTEGER PRIMARY KEY,
    launch INTEGER NOT NULL REFERENCES launches (n),
    time INTEGER NOT NULL,
    settings TEXT NOT NULL REFERENCES settings_texts (digest)
);

ALTER TABLE moments ADD COLUMN applied INTEGER REFERENCES settings_applied (n);
