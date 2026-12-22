-- The table of the dependencies an item was added with is named for what it holds, so that the current ones are not
-- read from it, and the dependencies that hold now are a view under its old name.
ALTER TABLE depends RENAME TO depends_when_added;

CREATE VIEW depends (
    item, -- The item that depends.
    on_item -- The item it depends on.
) AS
-- What was said of each pair of items, in turn: the rows as each item was added as change 0, then each change that
-- made or ended a dependency. SQLite takes `holds` from the row that holds the single `max` of the pair.
WITH said AS (
    SELECT item, on_item, 0 AS n, 1 AS holds FROM depends_when_added
    UNION ALL
    SELECT item, coalesce(json_extract(change, '$.DependsOn'), json_extract(change, '$.NoLongerDependsOn')), n,
        json_extract(change, '$.DependsOn') IS NOT NULL
    FROM item_changes
    WHERE change LIKE '{"DependsOn":%' OR change LIKE '{"NoLongerDependsOn":%'
), latest AS (
    SELECT item, on_item, max(n) AS n, holds FROM said GROUP BY item, on_item
)
SELECT item, on_item FROM latest WHERE holds;
