# The fast-request load reports, replayed

A replay on the engine's records, read on 2026-12-26 (UTC), of the 15 observations the engine added from 2026-12-24 on
under the title "The fast checks of … are slow on the machine …". It asks which of them the proposed rule would still
add. It is a calculation on kept figures, not a run of the engine.

## The rule replayed

- A request report is keyed by project, machine, the checks the request named and its longest job. An hour report is
  keyed by project, machine and the job whose time summed over the hour is largest. The jobs of one matrix count as one
  job, by their name without the trailing " (…)".
- A report keeps the value, the line and the median it was judged by. While it stands, the same key is reported again
  only for a value past `value + line - median`. An hour is also reported again where the number of its requests, or
  their median run, is past its own line and the standing report did not say so.
- A request report stands until 19 hours that had a request naming the same checks have passed in a row with no value of
  the key past the line kept. An hour report counts the hours in which the project made requests.

## What it gives

| Observation | Project | Kind | Checks named | Job of the key | Value | Line / median | Result |
|---|---|---|---|---|---|---|---|
| O6694 | Whitefoot | request | none | tests | 12 min | 5 / 2 min | added |
| O6815 | wf-agents | request | none | test | 4 min | 2 min / 62 s | added |
| O6836 | Whitefoot | request | proof, static | proof | 82 min | 42 / 11 min | added, stands to 113 min |
| O6844 | Whitefoot | request | proof, static | proof | 49 min | 43 / 11 min | left out |
| O6867 | Whitefoot | request | none | tests | 6 min | 5 / 2 min | left out (O6694 stands) |
| O6874 | Whitefoot | request | proof | proof | 48 min | 44 / 3 min | added, stands to 89 min |
| O6882 | Whitefoot | request | proof, static | proof | 45 min | 45 / 12 min | left out |
| O6917 | Whitefoot | request | proof | proof | 51 min | 45 / 3 min | left out |
| O6932 | wf-agents | request | lint | lint | 4 min | 3 min / 76 s | added |
| O7017 | Whitefoot | hour | | Lean part | 1848 min | 1823 / about 670 min | added, stands to about 3000 min |
| O7019 | Whitefoot | hour | | Lean part | 2358 min | | left out |
| O7024 | Whitefoot | request and hour | proof | proof, Lean part | 52 min, 2411 min | | both left out |
| O7025 | Whitefoot | hour | | Lean part | 1824 min | | left out |
| O7027 | Whitefoot | hour | | Lean part | 2117 min | | left out |
| O7033 | Whitefoot | hour | | Lean part | 2638 min | | left out |

6 are added and 9 left out. The text of each of the six hour reports says that neither the number of requests nor their
median run was past its line.

## How the figures were had

- The values and lines of the requests are those the observations say.
- The hours' totals were summed from `timed_jobs` of the fast runs. The last two hours give 2411 and 2638 min, as
  O7024 and O7033 say. The median of the earlier hours, which no observation says, was worked out over the hours that
  the newest 5,000 requests cover.
- The job of each hour was summed from the requests that had ended when the observation was added. In all six,
  `Lean part` is first (1088 to 1673 min) and `proof` second (465 to 871 min). Taken one by one, the six jobs of the
  matrix would each be smaller than `proof`, and `proof` would be named as where the time went.
- The checks of each request were told by which of its jobs ran a named check (`timed_jobs.named_check`), as a query
  may not read the call itself. The medians agree: about 11 min for `proof, static` and 3 min for `proof` alone.
- Whether O6694 still stood at O6867 was checked by hour, over the requests naming no check, taking a request's longest
  job for its run time: the longest run of hours with no `tests` request past 5 min was 11, under 19.

## Why a report does not end on the median

A rise of a step ends once the median of later values is back near the earlier one (decision
`a-slower-step-is-said-once-to-the-project-whose-runs-were-slower`). One long request does not move a median: for O6836
the median of the `proof` requests stays near 11 min, under the halfway mark of 46 min, so the report would end at once
and O6874 would be added again.
