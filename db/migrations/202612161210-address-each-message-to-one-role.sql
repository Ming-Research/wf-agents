-- Before a message had an address, the only possible receiver was the other side.
ALTER TABLE item_talk RENAME TO earlier_talk;

CREATE TABLE item_talk (
    item INTEGER NOT NULL REFERENCES items (number),
    n INTEGER NOT NULL,
    at INTEGER NOT NULL,
    who TEXT NOT NULL CHECK (who IN ('Owner', 'Architect') OR (substr(who,1,5) = 'Line:' AND length(trim(substr(who,6))) > 0)),
    after INTEGER NOT NULL,
    text TEXT NOT NULL,
    place INTEGER NOT NULL,
    recipient TEXT NOT NULL CHECK (recipient IN ('Owner', 'Architect') OR (substr(recipient,1,5) = 'Line:' AND length(trim(substr(recipient,6))) > 0)),
    question TEXT CHECK (question IS NULL OR (who = 'Architect' AND recipient = 'Owner' AND text = '' AND after = 0)),
    CHECK (who != recipient),
    PRIMARY KEY (item, n),
    UNIQUE (item, place)
);

INSERT INTO item_talk (item, n, at, who, after, text, place, recipient, question)
SELECT item, n, at, who, after, text, place, CASE who WHEN 'Owner' THEN 'Architect' WHEN 'Architect' THEN 'Owner' END, question
FROM earlier_talk;

DROP TABLE earlier_talk;
CREATE INDEX item_talk_read ON item_talk (item, who, recipient, after);
-- Count only the unanswered suffix sent to the selected role.
CREATE INDEX item_talk_sent ON item_talk (item, who, recipient, n, at);
