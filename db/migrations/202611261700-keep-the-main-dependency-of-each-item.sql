-- The store keeps the main dependency of each item some item depends on, in the new table `mains`. After this SQL,
-- `mains::mark` chooses each initial dependency using the same rules as later writes, including cancellation, project
-- and paths through other dependents. The owner's page draws the item whole under the one its main dependency names.
-- A null `item` means nothing depends on it any more. The latest row
-- of an item says which, and a row is kept each time that changes, by the store itself as each write leaves the items
-- (module `mains` of the crate `store`): an item some item depends on has exactly one main dependency, and an item
-- nothing depends on none. `at` is null for a row marked as the store first kept main dependencies.
CREATE TABLE mains (
    n INTEGER PRIMARY KEY,
    on_item INTEGER NOT NULL REFERENCES items (number),
    item INTEGER REFERENCES items (number),
    at INTEGER
);
