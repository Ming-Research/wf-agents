# Can the four migrations that carry records in Rust run as SQL alone?

For the implementer and reviewers of #1357. Keep this comparison while these migrations have to read earlier records.

The program can start a migration with an empty record of names. That runs the same SQL and row transfers as starting
with the first version number. Removing the conversion from numbers does not by itself retire any transfer.

## Comparison

Use the store tests on a first schema with an empty record of names. Compare the existing transfers with the same
migrations carrying the rows in SQL alone, in the store's own transaction. Use the expected histories and refusals in
the tests to judge both. No installed file is needed.

- In `opening.rs`, check both kinds of writes, choices, Unicode whitespace, missing content and an unfinished run.
  The three refusals must identify the missing record and leave the file and its copy as they were.
- In `mains.rs`, check the marks in order, including the effect of cancelling and reopening, changing dependencies,
  reaching another dependent through a third item and losing such a path to a cancellation.
- In `versions.rs`, check the outlines a work used, the text inside a reply template, read and missing replies,
  and the place and baseline of the follow.
- In `talk_edges.rs`, check the messages and their places after the rest of each work, and the other records.
- Try invalid changes, outlines and a talk with no work at their respective migrations. Check the reason for each
  refusal and that rolling back undoes the whole batch, including any names it recorded.

Reject a version that loses or reorders records, changes which databases open, hides what failed or leaves a partial
migration. For versions that meet those conditions, compare which rules have to be maintained twice and what the
store has to know about individual migrations. This is a check of behaviour, not a timing comparison.

## Results on the named schema

In [the Rust run](https://github.com/Ming-Research/wf-agents/actions/runs/49772839358) on `2f30bb21bb`, all eleven
transfer tests passed. A separate broken-table test passed too. The refusal of a numbered file failed as expected
(exit 101). Both the read of works and the opening succeeded while the conversion was still present.

[The SQL run](https://github.com/Ming-Research/wf-agents/actions/runs/49772845029) on `5bc79d1077` ran the same
eleven transfer tests with the calls after the SQL removed. Ten passed. That includes the main dependencies chosen
over paths with and without a cancellation, the first unread answer under different templates, the messages in order,
the writes and all three diagnostics for missing data in the writes. The SQL used recursive queries for reachability,
JSON operations for item changes and outlines, an explicit list of whitespace characters and temporary triggers to
report missing or invalid rows.

In `a_bad_change_outline_or_talk_stops_the_migrations_and_leaves_every_table_and_name_as_it_was`, the comparisons of
all tables after rollback passed. The final check failed (exit 101). All three errors named the table, but each was a
`Fault::Database`. The Rust reader returns a `Fault::Value` with the table and the reason. The SQL for the bad title,
for example, identified the change and item but omitted the type error. The opening reports the error as text
(`crates/wf-agents/src/running.rs` and `crates/service/src/words.rs`). The distinction alone does not show that SQL
would open a file Rust refuses.

## Do both versions reject the same values?

Try a negative pull request number in an item's initial continuation and in a later change. The number in
`Continues::Pull` is unsigned. Use the same test on each version, from before the table of reads through the
initial marking of main dependencies. Require each case to stop and identify the table, regardless of error type.

The [Rust run](https://github.com/Ming-Research/wf-agents/actions/runs/49773452439) on `c8aff19ce7` passed.
The [SQL run](https://github.com/Ming-Research/wf-agents/actions/runs/49773456665) on `5ed2bda4f7` failed
(exit 101). It accepted both `items.continues = 'pull:-1'` and `{"Continues":{"Pull":-1}}` in `item_changes.change`.
These probes used a transaction per case and rolled it back. They stopped before the migration following the one
that marks main dependencies. They say nothing about opening an installed database.

The Rust migration reads the items and their changes as the store does, with no maker column yet. That includes
`Continues::from_kept` and deserializing `ItemChange` in `crates/store/src/items.rs`. The SQL trial selected the
dependencies without parsing the initial continuation and checked that the changed pull number was an integer.
Checking its sign would fix one case. To preserve the reader's contract, SQL would also need the other checks on
stored values, including those the dependency calculation does not use. It would keep a second implementation of
the store's choice in `crates/store/src/mains.rs` and of whitespace handling in `crates/decide/src/records.rs`.

## Is the transfer still needed when there is no numbered file?

Use the original migration files and the named first schema. Compare omitting the Rust calls with calling the
existing readers directly for the four names, after their SQL and before recording each name. Check the same
histories and the rollback cases. Reject omission if a write, a main dependency, a follow or a message is wrong.
Reject direct calls if any of the histories or errors changes.

[Omitting the calls](https://github.com/Ming-Research/wf-agents/actions/runs/49774109546) on `c763e8d5e9` failed
all five cases (exit 101 each). The schema comparison found no `place` column on `item_talk`. An item that others
depended on lacked a main dependency. Two cases stopped during setup because `writes_before_18` and
`owner_read_before_41` were still present, before they could compare replies or messages. All three invalid records
went through. Omitting the calls leaves the name recorded even when a migration has only made the destination table.

[Calling the readers directly](https://github.com/Ming-Research/wf-agents/actions/runs/49774113894) on
`f720b0e968` passed all eleven transfer cases. Both trials used the tests and migration files of `2f30bb21bb`.
The second removed the step table and matched each of the four full names after its SQL ran. It left the public
callback field unused and the number conversion in place to isolate the transfers. It did not test removal of that
field or refusal of numbered files.

## Conclusion

Remove the number conversion and the general callback interface. Keep the four calls private to execution of their
named migrations. This still ties four names to Rust code. The tests exercise the data each call must carry, and
new migrations need only their SQL files. The alternatives tested here either left incomplete tables or duplicated
the readers and missed invalid records. No trial required a minimum set of names in the database.
