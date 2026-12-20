# Reading other items' conclusions

## Recorded review

O1903 reports that Whitefoot's plan review of #456 used SQL to read the conclusions of #352 and #451. The `started`,
`rounds`, `returned` and `finished` rows of W456 show four consecutive P1 runs, 35, 39, 42 and 47, that each returned
tool requests in their only round and dealt with nothing. Each return recorded a limit of three. The `halted` rows
put calls 43–46 in run 42 and calls 48–51 in run 47. The observation identifies the SQL and its chunk sizes. The
`let_go` row at position 309 releases P1, and run 52 writes `plan_ok = no` at position 317. The release was at
2026-12-04 05:38:16 UTC, according to `moments`.

The `contents` rows and their writes give these sources. The version number counts the conclusion's versions in
order. The position counts entries in the whole work's record.

| Item | Conclusion version | Record position | Bytes | Writer's run | Written UTC |
| --- | ---: | ---: | ---: | --- | --- |
| #352 | 4 | 167 | 60,674 | W352 R1 run 19 | 2026-11-26 10:16:58 |
| #352 | 5 | 177 | 72,290 | W352 R1 run 20 | 2026-11-26 10:32:22 |
| #451 | 2 | 55 | 36,565 | W451 R1 run 10 | 2026-11-26 12:19:28 |

The two versions used in the review total 97,239 bytes. Version 5 of #352 was already in the store when that review
ran. The dependency changes of #456 in `item_changes` include #451. The initial `depends` rows and the changes give
no dependency on #352. Both items belong to Whitefoot. The `query` tool also read them from this work in wf-agents.

The `basis` rows for all four review runs name the plan written at position 215, and `filled` for run 35 records
that the reviewer received its three blocks. The plan calls positions 167, 177 and 55 versions. It also calls the
longer #352 text the final version that exceeded the query limit, and cites §4.7 of #451. Of the five #352 versions,
only version 5 exceeds 65,536 bytes. Of the two #451 versions, only version 2 contains §4.7. These clues can be
checked against the directory's sizes and the text. The recorded position 167 in the plan alone does not identify
version 4 in a directory numbered by block. A corrected citation or other evidence of the intended text is needed.

## Current entry points

- In W1565, `version` refused `{"block":"conclusion","version":1}` because the cell was not given that block.
  `conversation` refused `{"before":0,"item":352}`. It reads messages and its cross-item form belongs to the
  architect within its project.
- The engineer's `flow.toml` gives its agents `query`, `version` and `conversation` among its tools. The architect's
  `flow.toml` also gives `look`. Its `text` view already gives an item's block by version number with the writer,
  write time and byte count. The text limit is 49,152 bytes and the request limit is 98,304 bytes. A cut supplies
  the exact version and next byte. The plan review's generated return form has no item field for `version`.
- A W1565 `query` on the real `contents` row for #352 version 5 refused even a one-character `substr` because the
  stored value is over 65,536 bytes. The engine's `part` read all three listed versions in 4,000-character pieces.
  A query summing their lengths returned 8, 9 and 5 nonempty pieces respectively. The largest single-piece JSON
  results calculated from the actual pieces were 9,115, 9,556 and 9,291 bytes. Once the rows have been found, the
  original pair would fit one return of 13 queries at about 98,136 bytes. With version 5 of #352, 14 such queries
  would give about 109,807 bytes, so that batching would need two returns under the 100,000-byte results limit.
  This checked coverage and payload size from the stored text. The tool returned the counts for this check.
- Launch 53 on December 19 recorded commit `4469a2476cf1c1361ac0044fcb6e3f4576db1fbd`. Git shows PR840's
  `2e41d53ca5440dc446e7b4964635c9149eec6826` is an ancestor. The current call rule counts a return of repeated
  requests. A return containing a new `query` or `version` request breaks that streak. The record of the old run
  still shows its old decision. The original P1 session was not rerun.

## Checks

The [baseline CI run](https://github.com/Ming-Research/wf-agents/actions/runs/50583307826) passed the tests for
following the `look` continuation and dispatching `look` through the service. The
[call-limit CI run](https://github.com/Ming-Research/wf-agents/actions/runs/50583523967) confirmed that new requests
break the streak and identical ones still stop it. The [review form regression](https://github.com/Ming-Research/wf-agents/actions/runs/50584096725)
failed with exit code 101 because the engineer's review form does not carry `item_text`.

An `item_text` directory round could list both blocks' version histories of five and two entries. Once the reviewer
knows the block versions, one body round could give the first page of #352 version 4 and all of #451 version 2, and
another could give the rest of #352. The same split fits #352 version 5. These are estimates from the stored lengths
and configured bounds. Resolving an old citation may require evidence beyond the directory.

`crates/carry/src/tools.rs` trims the end of ordinary tool results as it gives them. `crates/context/src/message.rs`
trims them again as it writes the message. The result in the service's work record is therefore insufficient to
check exact delivery. The `item_text` body needs a closing delimiter after its exact bytes, with the delimiter and
header included in the result limit. The delivery test assembles the body from the reviewer's rendered messages.

## Reading the tool instructions

The fork of W456 P1 run 47 round 1 answered in `plan_review`. It used the tool instructions with a supplied directory
and continuation to write both directory requests. It distinguished #352 version 5 and #451 version 2 from the
older citation. It could place position 167 at version 4 from the SQL results already in its session, and said the
plan and directory alone did not establish that mapping. When given the writer's confirmation of the 60,674-byte
text, it requested #352 version 4 and #451 version 2. It copied the item, block, version and offset in the supplied
continuation and explained that a new write would leave that continuation on version 4.

The fork tried the instructions with supplied results. The carrier test checks the real request and message path
with generated text and a stand-in reviewer. After installation, use the first real review that needs another item's
long conclusion to check the tool requests and their messages. Look for a pinned block version, an unchanged
continuation when one is offered, and the final text reaching the reviewer without SQL. An old citation still needs
confirmation where the plan gives no clue that identifies its exact version.
