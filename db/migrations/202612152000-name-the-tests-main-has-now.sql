-- The table of every test name any CI run reported is named for what it holds, so that a name for `run_tests` is not
-- taken from it by its old name, and the tests main has now are a view of their own.
ALTER TABLE test_names RENAME TO tests_ever_reported;

CREATE VIEW tests_on_main (
    project, -- The project's name, as `nightly_lists` has it.
    workflow, -- The nightly workflow that lists the project's tests, by its file's name.
    unit, -- The unit the test is in, as `tests_ever_reported` has it.
    name -- The test's name in its unit, as `tests_ever_reported` has it.
) AS
-- Each join is a CROSS JOIN so that the tables are read in the order written: the merges are few and the times of their
-- runs are looked for by the work, where a plan that began with the names would read the times of every test of every run.
WITH latest AS (
    SELECT l.project, l.workflow, l.listing, l.run FROM nightly_lists l
    WHERE l.run = (SELECT max(m.run) FROM nightly_lists m WHERE m.project = l.project AND m.workflow = l.workflow)
)
SELECT latest.project, latest.workflow, n.unit, n.name
FROM latest
CROSS JOIN nightly_tests t ON t.listing = latest.listing
CROSS JOIN tests_ever_reported n ON n.test = t.test
UNION
SELECT latest.project, latest.workflow, n.unit, n.name
FROM latest
CROSS JOIN merges g
CROSS JOIN timed r ON r.work = g.work AND r.source = 'full' AND r.run_id > latest.run
CROSS JOIN works w ON w.number = r.work
CROSS JOIN items i ON i.number = w.item AND i.project = latest.project
CROSS JOIN timed_tests tt ON tt.work = r.work AND tt.at = r.at
CROSS JOIN tests_ever_reported n ON n.test = tt.test;
