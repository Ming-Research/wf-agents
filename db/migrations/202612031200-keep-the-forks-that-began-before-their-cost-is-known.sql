-- A fork of a round's session that began, before its program was started: the run and the round whose session it is
-- forked from, and its number among the forks of that round, by which the files it keeps are named. A fork whose end
-- no `forked` entry of its round follows is one the engine ended before it recorded it, and its cost is recorded as
-- the engine starts again. A fork kept before this was kept has none.
CREATE TABLE fork_began (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    run INTEGER NOT NULL,
    round INTEGER NOT NULL,
    n INTEGER NOT NULL,
    PRIMARY KEY (work, at)
);
