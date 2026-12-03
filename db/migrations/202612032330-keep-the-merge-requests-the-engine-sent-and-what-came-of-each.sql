-- The engine keeps each merge request it sends for a work's pull request before the request is sent, and each answer it
-- learns for certain of whether a request landed, in the new tables `merge_sent` and `merge_settled`. A work that sent
-- a request before has no row: it is not known to have sent one.

-- A merge request the engine sent to the host of the project's repository for the work's pull request (`pull`, its number
-- on the host), asking to merge the commit the check before the merge judged (`checked`, whole). It is kept before the
-- request is sent, and what came of it is in `merge_settled` once the engine knows for certain.
CREATE TABLE merge_sent (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    pull INTEGER NOT NULL,
    checked TEXT NOT NULL,
    PRIMARY KEY (work, at)
);

-- The engine learned for certain whether the merge request kept at `sent` in `merge_sent` landed on main: `landed` is 1
-- where the host answered that it merged, or a later read of the pull request found it merged, and 0 where the host
-- refused the request, or a later read found the pull request open or closed. A request with no row here is not known
-- to have landed or not.
CREATE TABLE merge_settled (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    sent INTEGER NOT NULL,
    landed INTEGER NOT NULL CHECK (landed IN (0, 1)),
    PRIMARY KEY (work, at),
    FOREIGN KEY (work, sent) REFERENCES merge_sent (work, at)
);
