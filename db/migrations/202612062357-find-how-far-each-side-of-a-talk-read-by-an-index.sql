-- How far each side of an item's talk had read, the furthest of its messages, is found by an index, so that what is
-- answered is worked out without reading every message of the talk: the talk of a project's root grows for as long as
-- the project runs, and `wait` reads how each talk stands at each loop.
CREATE INDEX item_talk_read ON item_talk (item, who, after);
