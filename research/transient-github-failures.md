# GitHub failures that pass by themselves, counted in the engine's records on 2026-11-29

Item #597. Whom it serves: whoever changes how the engine tells a failure of GitHub that passes by itself from a refusal
(`push_fault` in `crates/carry/src/host/github.rs` and `read_json` in `crates/carry/src/host/github/gh.rs`), and the
reviews that judge it. It is kept until those rules change, and then replaced by the numbers of that change.

This is exploratory: the comparison and the result that would reject the proposal were not written down before the
counting. Each claim says how it is known: (measured) in the store on the day, (inferred) from measurements.

## What was counted, and how

The store is read only, with the engine's own tables: `results` (the result of each call of `run_tests`, one a call),
`called` (the run a call was made in) and `pauses`. The unit is a result, that is a call. The counts are of the results
that say the words; each ran as `select count(*) from results where result like '%<words>%'`.

## Counts (measured)

| Failure | Results | Notes |
|---|---|---|
| `is not JSON: EOF while parsing` in GitHub's answer | 4 | each a look at the runs of a workflow, status 200, body cut in a string; none an empty body |
| a push refused, `on GitHub was refused` | 86 | the rows below are the reasons git gave; a result may hold more than one, so they add to more than 86, and every one of the 86 is in at least one row |
| `[remote rejected] ... (failed)` | 77 | 51 runs of the agents (a work's round); 42 of those runs had one such call, 9 had two or more (35 calls, the largest 11 in one round) |
| `(Internal Server Error)` | 3 | |
| `remote: error: unable to write file ...` | 5 | every one on a line that begins `remote:` |
| `Operation too slow` | 1 | beside `RPC failed` and `unexpected disconnect`, both of which the engine already reads as the network's |
| `(missing necessary objects)` | 3 | |
| `(fatal error in commit_refs_rules ...)` | 1 | |
| `refusing to allow an OAuth App ... without workflow scope` | 6 | a refusal GitHub names |
| pauses of a work for a push `(failed)` | 2 | the other `(failed)` results reached the agent as a result of the check |

## Did asking again pass (measured, rough)

For each result that says one of these words, the same work made a later call whose result was not a refused push or a
rate limit: `(failed)` 77 of 77, `(Internal Server Error)` 3 of 3, `remote: error: unable to write file` 5 of 5,
`Operation too slow` 1 of 1, and also `missing necessary objects` 3 of 3 and `commit_refs_rules` 1 of 1. It is not the
same commit compared one by one: a later call may have run another commit, so this is weak evidence that asking again
passes. The engine waits only on the first four kinds, which GitHub says nothing of or calls its own fault; the last two
are too few, and GitHub does not call either a fault.

## Is it the engine's own pushes at once (measured)

The calls of `run_tests` of one return of an agent run together, and the GitHub host does not take the repository's lock
for them, so a return that asks for several makes several pushes at once. Failure rate by how many calls a return made:

| Calls in a return | Returns | Calls | `(failed)` | Rate |
|---|---|---|---|---|
| 1 | 2058 | 2058 | 27 | 1.3% |
| 2 or 3 | 837 | 1816 | 22 | 1.2% |
| 4 or more | 248 | 1546 | 27 | 1.7% |

Pushing more at once does not raise the rate; 4 of the 248 returns of 4 or more had four or more calls refused. What the data
cannot say is whether those four were the engine's pushes at once or GitHub failing at that moment for all.
