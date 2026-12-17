ALTER TABLE item_talk ADD COLUMN question TEXT CHECK (question IS NULL OR (who = 'Architect' AND text = '' AND after = 0));

CREATE TABLE item_talk_answers (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    message INTEGER NOT NULL CHECK (message > 0),
    version INTEGER NOT NULL CHECK (version > 0),
    option INTEGER NOT NULL CHECK (option > 0),
    PRIMARY KEY (work, at),
    UNIQUE (work, message, version)
);
