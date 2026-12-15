# Draft publication and cleanup

A Chromium probe closed the document that published a revision before a competing publication displaced it. A new
draft store recovered the current text, but both the displaced text and an unpublished text record remained. The
current pointer alone gives the new store no way to tell the two records apart.
[Chromium run](https://github.com/Ming-Research/wf-agents/actions/runs/49012356537)

Does publishing a text and its revision as one storage entry keep the cost of an edit small? Compare the two publication
paths, including their reads, writes and cleanup. One reads the current pointer and writes twice. The other takes a
snapshot of the storage names to find the latest revision and writes once. Use the same browser, text length and
counts of pre-existing keys. Sample 512 keys and stress with 4,096 keys.
Reject the proposed scan if the 95th percentile of the batch averages is over 1 millisecond per edit at 512 keys,
or over 4 milliseconds at 4,096 keys. This samples the storage work done synchronously by the input handler. It does
not measure rendering or the time between typing a character and seeing it.

The Chromium probe on `f9bc6cad2` sampled 20 batches of 12 edits for each path after a warm-up, alternating the
path that went first. It divides each batch's elapsed time by 12. The median, P95 and maximum summarize those 20
batch averages in milliseconds per edit. The test reports the readings as its error message.
[Timing run](https://github.com/Ming-Research/wf-agents/actions/runs/49012777186)

| Other keys | Pointer median | Pointer p95 | Pointer max | Scan median | Scan p95 | Scan max |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 512 | 0.008 | 0.008 | 0.017 | 0.067 | 0.092 | 0.108 |
| 4,096 | 0.008 | 0.017 | 0.025 | 0.450 | 0.500 | 0.500 |

The follow-up probe calls the draft store's edit method directly. It uses the same warm-up, batches, text and counts
of other keys, with one CI run for each implementation. It times publishing a new revision and retiring the earlier
one. [Pointer store](https://github.com/Ming-Research/wf-agents/actions/runs/49013849009)
[Single-write store](https://github.com/Ming-Research/wf-agents/actions/runs/49014108997)

| Other keys | Pointer median | Pointer P95 | Pointer max | Single-write median | Single-write P95 | Single-write max |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 512 | 0.008 | 0.033 | 0.042 | 0.050 | 0.067 | 0.092 |
| 4,096 | 0.008 | 0.050 | 0.050 | 0.308 | 0.358 | 0.367 |

The single-write store spends more time publishing an edit as the number of keys grows. Both measured P95 values
are below the corresponding 1 ms and 4 ms limits. A new document can reclaim displaced drafts without relying
on a storage event arriving before another document closes.

## What a draft edit reads as other keys grow

A field's open and edit take one snapshot of the origin's key names and then read, write and remove only that field's
records. `localStorage` has no read by key prefix, so the snapshot is the one step that grows with the number of keys the
origin holds. A field the owner sent or deleted all the text of leaves a marker, and a marker kept for ever would make that
number grow with every box the owner ever used. Markers therefore carry the time the field was emptied, and the first
use of the store in a page removes every field whose latest record is a marker older than a day, with the older records
of that field. A late
publication below an accepted revision can only come from another tab's write that reaches storage after the
emptying, which is a matter of milliseconds, so a day is far longer than needed. After the sweep the keys the draft
store holds are the owner's unsent drafts, the markers of the last day and the quotes.

The follow-up probe above measured the snapshot path at 0.358 ms (P95) with 4,096 other keys. The same probe on the
final store, with the tagged values and the once-a-page sweep, read as below (milliseconds per edit, the same 20 batches
of 12 edits after a warm-up of 5 batches), under the 1 ms and 4 ms limits.
[Final store](https://github.com/Ming-Research/wf-agents/actions/runs/49482408882)

| Other keys | Median | P95 | Max |
| ---: | ---: | ---: | ---: |
| 512 | 0.058 | 0.075 | 0.083 |
| 4,096 | 0.442 | 0.450 | 0.458 |

Two tests keep the bound: one counts the
`getItem`, `setItem` and `removeItem` calls of opening and editing one field with 512 and with 4,096 unrelated keys and
unsent drafts of other fields in storage and requires the same counts, and one shows the sweep removes an old marker and its field's older records and
keeps a young marker and unsent text.

A transaction in IndexedDB could read a field by key range, but its reads come back asynchronously: a restored draft would
appear after the box is drawn, or the owner would type before it came, and no tool here shows whether a tab discarded
just after an edit keeps it. `localStorage` keeps the write at the edit, which is what the principle on typed words asks.
