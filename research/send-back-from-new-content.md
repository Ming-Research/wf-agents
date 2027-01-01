# Counting send-backs from the last new code

Question: how many stops at the limit of send-backs (`limits.runs` = 3) go away where a send-back counts only since the
maker last handed in new content of the work's branch, and does the limit still stop the loops it was made for?

Data: the engine's store on 2027-01-01, every work on the engineer flow. Both counts are replayed over the same
finished runs. A send-back is a finished run of `T1` to `T4` that wrote a version of its points and did not pass; a
pass, or letting `I1` go on, starts the count anew. The new count also starts anew at a run of `I1` that wrote a
version of `head`.

| ended within | stops on main | works | stops under the new count | works |
|---|---|---|---|---|
| 1 day | 23 | 6 | 8 | 4 |
| 3 days | 105 | 37 | 24 | 14 |
| 7 days | 124 | 49 | 27 | 17 |
| 30 days | 223 | 115 | 41 | 26 |

Of the 97 stops of the 7 days that go away, letting `I1` go on was the next thing that happened after 85. Those 85
waited 29.6 hours in all, half of them less than 1.8 minutes and one in ten more than 25.

107 works stopped under the count on main and never under the new one. 79 of them have merged.

The loops the limit was measured on (`send-back-per-judge-measured.md`): works 143, 293 and 70 still stop. Work 214 stops
under neither count as replayed here. Work 401, which should not stop, stops once on main and not under the new count.

The cost: a work whose code changes each time and never passes is no longer stopped by this limit, only by its budget.
The longest rows of one judge's send-backs are 39 (work 2393), 38 (672) and 33 (2363).

The complete check before a merge (`M5`) sends back the same way and runs again only on new code, so the new count leaves
it no limit but the budget. On main it stopped 8 works in 7 days; 1 stop is left under the new count. The longest row of
failed checks is 7.

The replay reads only what the store keeps of each write, whether it mattered, so it is coarser than the engine, which
also leaves out points the owner ruled on.
