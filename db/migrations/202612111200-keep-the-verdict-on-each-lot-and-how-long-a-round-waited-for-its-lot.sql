-- What a verdict on the lot a work was checked in came to, kept as the work's round of the check took its share of it:
-- the run of the check (`run`), the lot's works in order (`works`, their numbers joined by single spaces), the work's own
-- commit (`commit_id`, whole), the lot's last commit, which the host judged in full (`judged`, whole), how it came out
-- for the lot (`passed`; `held` where what failed fails on main as well; `failed` where a commit of the lot failed
-- first), the work whose commit was the first that failed (`red`, only where it came out `failed`), and how many
-- commits before the last were judged to find it (`steps`). A work checked alone is a lot of one.
CREATE TABLE lot_checks (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    run INTEGER NOT NULL,
    works TEXT NOT NULL,
    commit_id TEXT NOT NULL,
    judged TEXT NOT NULL,
    outcome TEXT NOT NULL CHECK (outcome IN ('passed', 'held', 'failed')),
    red INTEGER,
    steps INTEGER NOT NULL,
    PRIMARY KEY (work, at),
    CHECK ((outcome = 'failed') = (red IS NOT NULL)),
    FOREIGN KEY (work, run) REFERENCES started (work, run)
);

-- How long a round of a run, the first round being one, waited for the other works of the lot its work merges with, in
-- milliseconds: the history of the round's cell takes the round's time without it, as the round's limit did. A round
-- that waited for none has no row.
CREATE TABLE waited (
    work INTEGER NOT NULL,
    run INTEGER NOT NULL,
    round INTEGER NOT NULL,
    millis INTEGER NOT NULL,
    PRIMARY KEY (work, run, round),
    FOREIGN KEY (work, run) REFERENCES started (work, run)
);

-- The rows of a work in the order the store kept them, the order of their row numbers, so that the one kept last is
-- found as one row (`work::Keyed`).
CREATE INDEX waited_in_order ON waited (work);
