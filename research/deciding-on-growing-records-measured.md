# What one decision of the walk costs as a work's records grow, and what a narrow reading would cost

For: the plan of item #724 ("read only the records a decision uses") and its reviews, who judge whether the deciding
code may keep, in memory, a way to find the records it reads, in place of reading all of them each time.
Kept: until the reading of the records by the deciding code changes again, git keeping it.

## Questions, comparisons and rejecting results, written on 2026-12-06 before any measurement

The work measured is one that does not end: a flow of ten cells in a chain and a merge whose word is never given. A
person writes the request, each cell runs once in turn (a start, a round, its end and a finish that writes one block),
and the same happens again, 41 entries each time. The records are built at about 1,000, 4,000, 16,000 and 64,000
entries. Every time is read by a scratch test in the project's fast CI, in its test profile, which does not optimise
the project's own crates: the engine's release build is faster, so the ratios between sizes are the result, and each
time is an upper bound. Each time is the median of the repeats the table names.

1. Does one decision (`decide_in`) on the whole records cost more than in proportion to the entries? The entries grow 4
   times from 4,000 to 16,000. A cost in proportion gives a ratio of 4, a cost in their square 16. The claim "more than
   in proportion" is rejected if the ratio is 5 or less.
2. Where does the time go: the check of the records (`check`), the reading of the runs (`read_runs`), the reading of
   the versions (`read_versions`), or the walk over the cells (`decide_on`)? Exploratory: no criterion.
3. Would a way to find the records, built anew in one pass at each decision, be enough, with nothing kept between
   decisions? Compared: (B) one pass over the records that builds maps by run, by cell and by block, with the version
   each cell consumed of each block; (C) on those maps already built, the reads one walk over the cells makes: of each
   cell and each block that runs it, the version consumed, the versions after it and who wrote them, and whether a run
   is open. (C) is a stand-in for the walk's reads, not the walk: it is checked to name the same cell as `decide_in`
   in the two states measured.
   - "A narrow reading is bounded" is rejected if (C) at 64,000 entries takes more than twice what it takes at 1,000.
   - "Keeping the maps between decisions is worth a kept structure" is rejected if (B) at 64,000 entries takes less
     than 10 times (C) at 64,000 entries: then building anew each time costs about the same, and nothing is kept.
4. What else the engine reads whole for one thing that happens, beside the decision: `told`, `view` and a copy of the
   records (`Records::clone`, which `stuck_blocks` makes, and `Records::before`, which `told` makes). Exploratory.

Asked of the owner's store through the `query` tool, on the same day:

5. How large are the works: the entries of the largest, and how many entries a day the most active add.
6. On every finished run of every work: is the version a cell consumed of a block the version its latest finished run
   that dealt with the block was told of? It is, at every place of a work, exactly where the versions told to a cell's
   finished runs that dealt with a block never go down in the order the runs finished. The claim is rejected by one run
   told an earlier version than a run of the same cell that finished before it, both having dealt with the block.
7. Are the records orderly, as a narrow reading that stops early needs: no run finishes before it starts, no round of
   a run lies outside its run, no run starts from a version written after its start, and no two runs of one cell are
   open at once? Each is rejected by one row.
