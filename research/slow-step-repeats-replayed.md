# Repeated reports of one slower step, replayed (2026-12-23)

Question: which reports of a slower step were repeats, and does "say it again only past the level already said" drop
them and still say a further rise? Rejected if the replay of the rule on main does not give the reports the engine
made, or if the new rule says one step's one rise more than once or misses a further rise of a steady step.

Data: the engine's own records of Whitefoot's runs, two steps: `test-fast-state` (command `static`) and `proof-runs`
(command `proof`). One query per step (the `query` tool), its whole result saved and given to
`slow-step-repeats-replayed.py`:

```sql
WITH x AS (SELECT s.machine m, t.base_commit b, t.base_time bt, s.millis ms, t.run_id r, s.status,
    COALESCE(s.job_passed, j.passed) jp, s.reading rd
  FROM timed_steps s JOIN timed t ON t.reading = s.reading LEFT JOIN works w ON w.number = t.work
  LEFT JOIN items i ON i.number = w.item
  LEFT JOIN timed_jobs j ON j.work = t.work AND j.at = t.at AND j.name = s.job
  WHERE s.step = 'proof-runs' AND s.machine IS NOT NULL AND t.base_commit IS NOT NULL
    AND t.source IN ('fast', 'first', 'nightly') AND COALESCE(t.project, i.project) = 'Whitefoot'
  GROUP BY s.machine, t.base_commit, COALESCE(t.run_id, s.reading))
SELECT m, group_concat(substr(b, 1, 8) || ' ' || bt || ' ' || ms || ' ' || rd || ' ' || IFNULL(r, 0) || ' ' ||
    IFNULL(status, '-') || IFNULL(jp, '-'), ';') g, count(*) n
FROM (SELECT * FROM x ORDER BY bt, rd) GROUP BY m
```

The other reported steps were read the same way, grouped also by command, step and unit, and for wf-agents' steps by
`rd / 6000` so that no value passes the query's limit. The replay takes the runs in the order they were kept and judges
after each, as the engine does. It takes the newest 200 commits of the steps loaded, not of the whole project, so it
differs from the engine where a step stood on few of them. With `--unknown` it counts the runs whose job's result was
not kept, as the engine did before it judged by the job, which is how the older reports were made.

The new rule: a thing said of a step (its base commit and machine) stays in force while the machine judged has 19
commits before that base. Its rise is what the commits since the base take on the machine it was said of over those
before, read as the last section says (the table below was first replayed with the larger of the first 2 and the first
19 medians, and the counts are the same). It is over once 19 commits since its base have a median nearer
the level before than the level said. While one is in force, a step is said only where its trailing two commits or more
pass the old level times the largest rise, plus the old line's distance from the old median.

| step | rule on main | new rule | dropped |
| --- | --- | --- | --- |
| Whitefoot `test-fast-state` | 4 | 1 | O6525, O6575, O6583 |
| Whitefoot `proof-runs` | 6 | 1 | O6498, O6501, O6509, O6510, O6537 |
| Whitefoot `proof-conformance` (`--unknown`) | 4 | 3 | the one of base fea16d7e |
| Whitefoot `proof-syntax` (`--unknown`) | 3 | 2 | the one of base fea16d7e |
| Whitefoot `proof-theorems` (`--unknown`) | 4 | 3 | the one of base fea16d7e |
| Whitefoot `proof-coverage` (`--unknown`) | 2 | 2 | none |
| wf-agents `own`, rust (`--unknown`) | 4 | 3 | the one of base 363781fa |
| wf-agents `preparing` (`--unknown`) | 2 | 2 | none |
| wf-agents `format`, lint (`--unknown`) | 1 | 1 | none |

- The dropped `proof-*` reports of fea16d7e stood a few hours after larger reports of the same steps (f6077935), and
  their machine took its usual time again by the next commit. Whether they were a cause of their own is not known.
- The dropped `own` report (363781fa) came after `own` had gone back to 27 ms, so it was a separate event; fewer than
  19 commits had passed on a machine since the first, so it was not yet taken as over. This is the rule's cost.
- Not reproduced by the rule on main as it is now: `page` `own` (O4920, O5644, O5661, O5739) and `compiling` of
  `program program` (O5674, O5675), made before the 500 ms floor; O2243 and O2470 of `format`, made by the line of the
  medians alone; and one `proof-syntax` report (O5769).

A simulation (40 commits at 10 s, then 80 at 12 s, two machines, A with 2% noise, B with 2%, 8% or 12%, 40 seeds):
seeds with a second report were 40, 13 and 3 by the rule on main, and 2, 0 and 0 by the new rule.

On `test-fast-state` and `proof-runs`, three added commits at 1.1, 1.2 and 1.35 times the latest runs: `proof-runs` is
said once more each time; `test-fast-state`, which swings from 2.9 s to 4.9 s between runs of one commit, not at all.
19 commits back at the old level and then slow again: with `--unknown`, `proof-runs` is said again; without it, it is
not. There the thing said is over, so the rule on main judges, and its line does not pass the slow level again: 15 and
16 of 134 commits of the two processors looked at are slow, past the top one in twenty that a line sets aside (lines
46.9 s and 30.9 s against 41.3 s and 26.9 s). The rule on main has the same limit.

`proof-runs` is one rise, from about 22.7 s to 27.2 s on one processor, seen on four processors from three base
commits within 45 minutes of each other. Whitefoot traced it to its item #1834.

A repeat made after the replay's data: O6591 (`proof-syntax`, base 7e2cdfb4, processor 8370C, 5.332 s to 6.127 s,
line 5.674 s) after O5769 (the same base, processor 6975P-C, 3.410 s to 3.860 s), which had been handled and deleted.
By the new rule, from the two observations' figures, the bound is 5.332 x 3.860/3.410 + (5.674 - 5.332) = 6.378 s, so
O6591 is not said.

## How the level said is read (2026-12-24)

The new rule above reads a rise's size as the larger of the median of the first 2 and of the first 19 commits since its
base. A further rise that follows within a few commits is then part of those 19, raises the level said, and is never
said (test `a_further_rise_soon_after_the_first_is_said_as_one_long_after_it_is`, red on this rule). Two other readings
were replayed with the same data and simulation: the first 2 commits alone, and the first 19 commits that are not past
the median of the first 2 by more than the history's swing (the line less the median), never below that median.

| level read from | reports on the recorded runs | simulation: seeds with a repeat of 40, B's noise 2%, 8%, 12% | a further rise soon after |
| --- | --- | --- | --- |
| larger of first 2 and first 19 | the table above | 2, 0, 0 | missed |
| first 2 | the same | 6, 6, 6 | said |
| first 19 within the swing of the first 2 | the same | 4, 2, 2 | said (replayed on the test's values) |

The third reading was taken, and the script holds it: a missed rise hides a slower step, where a repeat costs a few
rounds. The other figures of this file that name the first reading (the simulation's 2, 0, 0) are the first reading's.

"The same": every step's count of reports, with and without `--unknown`, and the added rises after `test-fast-state`
and `proof-runs`, equal those of the first reading.
