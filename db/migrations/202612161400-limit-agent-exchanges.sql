ALTER TABLE written ADD COLUMN message_sender TEXT;
ALTER TABLE written ADD COLUMN message_recipient TEXT CHECK ((message_sender IS NULL AND message_recipient IS NULL) OR (message_sender IS NOT NULL AND message_recipient IS NOT NULL AND message_sender <> message_recipient));

-- The owner or overseer let a stopped exchange of agent messages continue. The version identifies
-- the first pending message on this work. The act at this place names the actor and any reason.
CREATE TABLE exchange_releases (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    sender TEXT NOT NULL,
    recipient TEXT NOT NULL,
    version INTEGER NOT NULL CHECK (version < at),
    PRIMARY KEY (work, at),
    UNIQUE (work, version),
    FOREIGN KEY (work, version) REFERENCES written (work, at)
);
