# A step of a lot's search that runs only what failed, measured against a whole step

#907 makes each step of the search for the first red commit of a lot run only what failed on the lot's last commit: the
tests and checks run by name, by the fast workflow, or the full workflows that were red with nothing of their own to
explain it, each alone. Until then (#845) each step ran the whole check. This file measures, from the engine's records,
what such a step costs against a whole one, before the code is written.

Whom it serves: #907, which goes on to the code only where the result below does not reject it; #909, the measurement
after launch, which reads the real steps by the same queries; and the owner's choice of `lot_most`. Where: `research/`,
with its queries (`lot-search-steps-measured.sql`) and the simulation of `merge-lots-estimated.py`. When it is removed:
once #909 keeps its own numbers.

## The question

How long does a step that runs only what failed take, and how many job-minutes does it use, against a step that runs
the whole check, by the kind of red? What does that give in works merged an hour?

## The comparison

The population: every round of the check before a merge of Whitefoot and of wf-agents, in all the records, whose full
workflows' first runs (`timed`, source `full`, `again` 0) had a job that failed (`timed_jobs.passed` 0). A round is a
work, an asking (`run/<run>/round/<round>`) and the commit it judged. Rounds with a run whose jobs have no times are
left out.

Each round is classed by what the check ran again on it, which is what a step of the search runs:

- **named**: the round ran the fast workflow on the commit it judged (`timed`, source `fast`, the same asking and
  commit): the tests and checks run by name. Its step is that fast run.
- **workflows**: it did not. Its step is the full workflows whose first run had a failed job, run alone: their wall
  time is the longest of them, their job-minutes their sum. For wf-agents, which has one full workflow, this step is
  the whole check.

A whole step is the round's full workflows: their wall time is the longest of them, their job-minutes their sum. A
run's wall time is from its first job's creation to the end of its last job (`timed_jobs`: `created_at`,
`queued_millis`, `millis`); its job-minutes are the sum of its jobs' `millis`.

Not measured: a red of time against the machine's history and one of unreadable results, whose steps stay whole; the run
of a red workflow on main's head that #907 adds before any search, which costs the same in a lot of one as in a lot of
many and is no step.

## What rejects the proposal, stated before the numbers

For each project, with `W` the mean wall seconds of a whole step and `S` the mean wall seconds of a step that runs only
what failed, weighted by the classes' counts:

- **(a) Works an hour.** `python3 research/merge-lots-estimated.py --round-seconds W --step-seconds S` gives, for lots of
  at most 4 and the rates #789 measured (q 7.3 %, r 12.2 %, the column "12-06 and 12-07"), at least 1.05 times the works
  an hour that `--round-seconds W --full-steps` gives.
- **(b) Job-minutes.** The mean job-minutes of a step that runs only what failed, weighted by the classes' counts, is at
  most half the mean job-minutes of a whole step.

The proposal stands for a project where (a) or (b) holds, and is rejected for it where neither does. Where it is rejected
for Whitefoot or for wf-agents, #907 stops before its code and asks the owner whether to build it all, build only the
steps of tests and checks run by name, or close the item.

## The numbers

(Read after the criterion above was committed.)

Read on 12-12 with query S1 of `lot-search-steps-measured.sql`, over every record of the two projects:

| Project | Class | Rounds | Whole step: s / job-min | Step of what failed: s / job-min |
|---|---|---|---|---|
| Whitefoot | named | 7 | 465.9 / 90.0 | 175.6 / 2.6 |
| Whitefoot | workflows | 40 | 455.3 / 76.9 | 370.1 / 34.6 |
| wf-agents | named | 40 | 134.9 / 3.8 | 20.7 / 0.33 |
| wf-agents | workflows | 2 | 113.0 / 4.4 | 113.0 / 4.4 |

Weighted by the classes' counts:

| Project | Rounds | W (s) | S (s) | Whole job-min | Step job-min | Step / whole job-min |
|---|---|---|---|---|---|---|
| Whitefoot | 47 | 456.9 | 341.1 | 78.85 | 29.80 | 0.378 |
| wf-agents | 42 | 133.8 | 25.1 | 3.83 | 0.52 | 0.136 |

What `python3 research/merge-lots-estimated.py` printed for lots of at most 4 (20,000 lots a cell, seed 1), works an
hour / runs of the full workflows a merge, in the column "12-06 and 12-07":

| Project | `--round-seconds W --step-seconds S` | `--round-seconds W --full-steps` | Ratio |
|---|---|---|---|
| Whitefoot | 16.2 / 0.37 | 14.9 / 0.53 | 1.09 |
| wf-agents | 67.8 / 0.37 | 51.0 / 0.53 | 1.33 |

The runs a merge of the first column count no run a step asks for, a full workflow run alone included; the job-minutes
above are the measure of what those steps use.

## What follows

Neither project rejects the proposal: for Whitefoot both (a) (1.09) and (b) (0.378) hold, for wf-agents both (1.33 and
0.136). Whitefoot's reds are mostly of whole workflows (40 of 47 rounds), whose step is about four fifths of a whole
one in time but under half in job-minutes; its 7 named reds take 38 % of the time and 3 % of the job-minutes. Of
wf-agents' reds 40 of 42 are of tests and checks run by name, whose step takes 15 % of a whole one's time.

The step of the workflows class is the first run of the red workflows; where a run again of a workflow passes, the
step is of that run alone and costs the same. Every red round of the records was checked alone, so these numbers say
nothing of how often a lot's reds come only from works together; #909 reads that after launch.
