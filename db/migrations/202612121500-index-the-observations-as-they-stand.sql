-- Build the observation read index from the records kept before it.

CREATE INDEX works_by_item ON works (item);

-- The live observation keys for page reads, with the latest recorded title change and item that took it in.
-- Rebuilt from the observations and their changes. Hidden from agents.
CREATE TABLE current_observations (
    observation INTEGER PRIMARY KEY REFERENCES observations (number),
    title_change INTEGER,
    taken_in_by INTEGER REFERENCES items (number),
    FOREIGN KEY (observation, title_change) REFERENCES observation_changes (observation, n)
);

-- The tags a live observation carries, kept for selection by observation and for browsing by tag. Hidden from agents.
CREATE TABLE current_observation_tags (
    observation INTEGER NOT NULL REFERENCES current_observations (observation),
    tag TEXT NOT NULL,
    PRIMARY KEY (observation, tag)
);

CREATE INDEX current_observation_tags_by_tag ON current_observation_tags (tag, observation);

INSERT INTO current_observations (observation, title_change, taken_in_by)
SELECT o.number, latest.title_change, json_extract(taken.change, '$.TakenIn')
FROM observations o
LEFT JOIN (
    SELECT observation,
           max(CASE WHEN json_type(change, '$.Titled') = 'text' THEN n END) AS title_change,
           max(CASE WHEN json_type(change, '$.TakenIn') = 'integer' THEN n END) AS taken_change,
           max(change = '"Deleted"') AS gone
    FROM observation_changes
    GROUP BY observation
) latest ON latest.observation = o.number
LEFT JOIN observation_changes taken ON taken.observation = o.number AND taken.n = latest.taken_change
WHERE latest.gone IS NULL OR latest.gone = 0;

INSERT INTO current_observation_tags (observation, tag)
WITH mentions (observation, tag, n, carries) AS (
    SELECT observation, tag, 0, 1 FROM observation_tagged
    UNION ALL
    SELECT observation, coalesce(json_extract(change, '$.Tagged'), json_extract(change, '$.Untagged')),
           n, json_type(change, '$.Tagged') = 'text'
    FROM observation_changes
    WHERE json_type(change, '$.Tagged') = 'text' OR json_type(change, '$.Untagged') = 'text'
), latest AS (
    SELECT observation, tag, carries,
           row_number() OVER (PARTITION BY observation, tag ORDER BY n DESC) AS place
    FROM mentions
)
SELECT latest.observation, latest.tag FROM latest
JOIN current_observations live ON live.observation = latest.observation
WHERE latest.place = 1 AND latest.carries = 1;

CREATE TRIGGER index_added_observation AFTER INSERT ON observations
BEGIN
    INSERT INTO current_observations (observation) VALUES (NEW.number);
END;

CREATE TRIGGER index_added_observation_tag AFTER INSERT ON observation_tagged
BEGIN
    INSERT INTO current_observation_tags (observation, tag) VALUES (NEW.observation, NEW.tag);
END;

CREATE TRIGGER index_observation_change AFTER INSERT ON observation_changes
BEGIN
    UPDATE current_observations SET title_change = NEW.n
    WHERE observation = NEW.observation AND json_type(NEW.change, '$.Titled') = 'text';

    UPDATE current_observations SET taken_in_by = json_extract(NEW.change, '$.TakenIn')
    WHERE observation = NEW.observation AND json_type(NEW.change, '$.TakenIn') = 'integer';

    INSERT INTO current_observation_tags (observation, tag)
    SELECT NEW.observation, json_extract(NEW.change, '$.Tagged')
    WHERE json_type(NEW.change, '$.Tagged') = 'text';

    DELETE FROM current_observation_tags
    WHERE observation = NEW.observation
      AND (NEW.change = '"Deleted"' OR tag = json_extract(NEW.change, '$.Untagged'));

    DELETE FROM current_observations
    WHERE observation = NEW.observation AND NEW.change = '"Deleted"';
END;
