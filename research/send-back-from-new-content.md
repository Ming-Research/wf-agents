# Counting send-backs from the last new code

Question: how many stops at the limit of send-backs (`limits.runs` = 3) go away where a send-back counts only since the
cell sent back last handed in new content of the work's branch, and does the limit still stop the loops it was made for?

Data: the engine's store on 2027-01-01, every work on the engineer flow, replayed under both counts by
`send-back-from-new-content.py`, whose head says what it counts.

| ended within | sent back | by | stops now | works | stops under the new count | works |
|---|---|---|---|---|---|---|
| 7 days | `I1` | the judges | 116 | 50 | 28 | 18 |
| 7 days | `I1` | the complete check | 1 | 1 | 0 | 0 |
| 7 days | `R1` | the plan's judges | 20 | 10 | 20 | 10 |
| 7 days | `D1` | the plan's judges | 15 | 10 | 9 | 6 |
| 30 days | `I1` | the judges | 177 | 91 | 41 | 26 |
| 30 days | `I1` | the complete check | 12 | 11 | 0 | 0 |
| 30 days | `R1` | the plan's judges | 77 | 46 | 73 | 44 |
| 30 days | `D1` | the plan's judges | 110 | 52 | 103 | 47 |

After every one of the 95 stops of the 7 days that go away, the next thing that happened was that someone let the cell go
on.

The loops the limit was measured on (`send-back-per-judge-measured.md`): works 143, 293, 70 and 214 still stop, and work
401 stops under neither count.

The cost: a work whose code changes each time and never passes is stopped only by the installation's budget of a work.
The longest row of one judge's send-backs, letting go not read, is 33 (work 2393). The complete check runs again only on
new code, so this limit no longer stops it. A plan whose research commits a file each time is no longer stopped either.

What counts as new content is a new commit of the work's own, as the block `head` holds it. So a commit that leaves the
files as they were starts the count anew too: 5 of 3,529 recorded heads of `I1` were such.

The replay reads only what the store keeps of each write, whether it mattered, so it is coarser than the engine, which
also leaves out points the owner ruled on.
