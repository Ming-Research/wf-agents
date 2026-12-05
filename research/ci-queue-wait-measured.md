# What a CI machine's queue history held when it said a wait of 15 s

The numbers are read from the engine's records on 2026-12-04 (`timed_jobs`, `observations`, `machine_holds`,
`reported_loads`) and are the data of that day, not a measurement of the new rules.

## The question

The engine said that a run of W681 had waited 15 s for a runner of the machine `github`, past a line of 5 s drawn from the
machine's earlier waits. Was that a wait the machine's jobs show, and was the line drawn from enough history?

## What the records hold

- The observation was added at 1796420749594 ms. In the same stretch, the run's 33 jobs on `github` were created at
  711, 725, 727, 732, 736, 741 and 746 s (seconds after 1796420000 s), in seven groups, each group after the one before it
  had run. Each job waited 2 to 4 s for a runner (`queued_millis` 2000 to 4000), by GitHub's own times. No job of the run
  waited more than 4 s.
- The engine counted the run's wait from the first look at which the run was listed as waiting, and it was listed so at
  each look at which no job was under way and one waited. The short waits of the seven groups were one wait of 15 s to it.
  The time of that first look was not kept, so how the looks joined the waits is read from these times and was not
  reproduced.
- The machine's history, which the line was drawn from, held 220 jobs of `github` from 38 readings of 4 works, created
  within 11,666 s (3.2 hours) of each other: waits of 2000 ms 50 times, 3000 ms 149 times, 4000 ms 20 times and 6000 ms
  once. The line of that history is 5 s.
- `14900k` held 178 jobs, created within 4 hours. `machine_holds` held no stretch. 6,681 jobs with no machine named had
  been kept before the machine was kept (761 of them waited more than 60 s); their machine is not known, so they are not
  a history of either machine.
- Only one load observation had been added, the one above (`reported_loads`).

## What follows

- A run's wait was counted in a way the history's values are not: the history counts each job from the time GitHub
  created it to the time it started, and the engine counted from its own first look at the run. Counted as the history
  counts, the run's longest wait was 4 s.
- A history of 220 values drew a line from 4 separate hours: the jobs of one hour met one state of the machine, so the
  count of values says little of how many occasions it came from. 19 values from 19 separate hours is the least that the
  rule asks.

## What would show the rules wrong

A machine whose history has been met over 19 separate hours and a usual wait of whose is still past its line, in an
observation that the architect finds is no fault of the machine. The rule is then to be looked at again with the stored
`timed_jobs` of that machine (the history of waits and the times they were created are kept).
