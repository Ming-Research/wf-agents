# How many requests of each tool one return asked, measured on 2026-12-07

Whom it serves: the bound of each tool's requests in one return (`requests` in each file of `flow/agents/tools/`),
which is set above what returns asked, so that no return a cell needs is sent back for it. It is kept until the bounds
are set again, which reads the store again with the same query.

Files, both in `research/`:

- `requests-per-return-measured.md` (this report);
- `requests-per-return-measured.sql`: the query, run read only on the engine's store of the owner's installation, over
  every work it held on 2026-12-07. A call is counted with the return of its run read last before it: the latest
  `returned` of the same work and run at or before the call's place.

## The numbers (measured)

The query was run by the owner's assistant, read only, on 2026-12-07; this work did not run it, and gives its result as
the assistant reported it.

| Tool | The most requests one return asked | Returns that asked more than 2 | Returns that asked more than 8 |
|---|---|---|---|
| `run_tests` | 36 | 687 | 74 |
| `query` | 28 | not reported | 16 |
| `version` | 3 | not reported | 0 |
| `fork` | 1 | 0 | 0 |

`look` and `act`, the architect's tools, were not yet used by a work in that store.

## What was set from them

- `run_tests` 40, `query` 32, `version` 8 and `fork` 4: each above the most any return asked, with room, so that the
  bound only stops a return that asks far more than any did.
- `act` 1: one batch makes every act of a return, as a return held one batch before.
- `look` 1: one request already holds ten views and up to 96 KB, half of the 192 KB past which a round's message
  leaves out the results the store keeps no text of (`flow/agents/message/results.toml`); results the store keeps are
  never left out, and can take a round's results past 192 KB.
