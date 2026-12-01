-- A round that ended keeps the line the history of its run's cell gave, as it ended, for the most runs of the cell in a
-- row, each asking for calls and dealing with nothing, that are usual: `calls_allowed`, with how many rows of runs gave
-- it in `calls_samples` and whether they are the flow's in `calls_whole_flow`. Every round kept so far was judged by
-- the limit of calls of its flow alone, so the three columns are null for each.
ALTER TABLE returned ADD COLUMN calls_allowed INTEGER CHECK (calls_allowed IS NULL OR calls_allowed >= 1);
ALTER TABLE returned ADD COLUMN calls_samples INTEGER CHECK ((calls_samples IS NULL) = (calls_allowed IS NULL));
ALTER TABLE returned ADD COLUMN calls_whole_flow INTEGER CHECK ((calls_whole_flow IS NULL) = (calls_allowed IS NULL)
    AND (calls_whole_flow IS NULL OR calls_whole_flow IN (0, 1)));
