# What running a project's fast checks on the NUC would cost, against the 14900K

Whom it serves: decisions `the-engine-places-each-run-on-a-machine-its-workflow-may-run-on` and
`a-measurement-times-while-no-other-job-runs-on-its-machine`, whose choices of what runs on which machine rest on it,
the declaration `wf-agents.toml` (`ci.fast.runners`, `ci.measure.rust-build.runners`) and whoever next adds a machine to a
declaration's list. It is kept until a second machine is put on the fast workflow's list, which this replaces.

Each claim says how it is known: (read) from the engine's own records, by the query given; (given) a measurement the item
that asked for the pick gave as its background, made on 2026-12-05 on the two machines, which this work did not repeat.

## The machines

| | 14900K | NUC |
|---|---|---|
| Processor | the owner's build machine, 8 runners | i7-6770HQ, 4 cores, 8 threads, 32 GB; 2 runners, label `nuc` |
| Operating system | Ubuntu 26.04 | Ubuntu 26.04 |

## Single-thread seconds, the same code and the same request on both (given)

The measurement `rust-build`, on commit d8e20be8a, the request of `research/carry-lower-crate-measured.md`, case (i), on
one core (the NUC's core 2), the machine quiet, 5 rounds each:

| | NUC, median (range) | 14900K |
|---|---|---|
| The whole rebuild after a change of the lowest crate | 25.06 s (25.00 to 25.16) | 12.23 s |
| One request of the fast check, total | 8.18 s (8.17 to 8.23) | 4.08 s |

The NUC takes about twice the single-thread time of the 14900K, and the spread of its 5 rounds is under 1% where the
machine is quiet. A work whose first run lands on the NUC also builds from nothing there, since the NUC has no main
build or work builds (`work-builds.yml` runs on the 14900K only): the first build took about 145 s on 8 threads.

## What a fast job waits for a runner on the 14900K (read)

The jobs of runs of `fast.yml` on the 14900K, created in the 14 days before 2026-12-05, by the query

```sql
SELECT count(*), round(avg(j.queued_millis)/1000.0, 2), max(j.queued_millis)/1000.0
FROM timed_jobs j JOIN timed t ON t.work = j.work AND t.at = j.at
WHERE t.workflow = 'fast.yml' AND j.machine = '14900k' AND j.queued_millis IS NOT NULL
  AND j.created_at > (strftime('%s','now') - 14*86400) * 1000
```

gave 418 jobs, an average wait of 1.95 s and a median of 2 s; 417 of the 418 waited 8 s or less and one waited 67 s. The
full workflow's 64 jobs on the same machine waited 1.78 s on average and 3 s at the most. The plan of this change
was made on 413 jobs with an average of 1 s and the longest at 8 s, read at an earlier time; why the later read differs
by 5 jobs and the one of 67 s was not looked into (guess: the 14 days moved on by some hours).

## What follows

A fast job that spilled to the NUC to save a wait would save at most the wait it had, a median of 2 s and 8 s or less in
417 of 418 jobs, and would take twice as long to run: 8.18 s against 4.08 s, 4.1 s more on each request, and, for the
first run of each work there, about 145 s more to build from nothing. Spilling takes longer than waiting in all but the
rare long wait (one in 418 here), so the fast workflow is declared on the 14900K alone (`ci.fast.runners`), and the NUC takes
measurements, which are asked for one at a time and want a machine with nothing else on it. Where the waits on the
14900K grow, which the engine's own history of the machine's waits says (`a-ci-machines-load-is-judged-from-the-engines-own-waits-and-jobs`),
the NUC is added to the list, after main's build and the clean-up of merged works' directories are made for it.
