# The System view

How the System view reads and shows how the engine and its works stand over a span of weeks.

### decision the-system-view-reads-its-span-at-most-once-a-minute
The System view reads its span again at most once a minute as works change, at once as it is shown again or the stream of changes opens again, and nothing while it is hidden.
- replaced: Reading the span again at every change of the items or of any work was on main; the owner changed it, because a read took 132 ms on average and the view made up to 51 in a minute (data: `research/system-read-measured.md`).
