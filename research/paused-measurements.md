# Paused work in the measurement queue

Item #1099 concerns admission to a measurement machine. The incident below
shows a paused work taking a new turn and a repair of a red main waiting behind other measurements.

## The real runs on 12 December 2026

All times are UTC. The engine's `pauses`, `acted`, and `moments` put the architect's pause of W992 at 12:09:29.551
and its resumption at 12:21:34.606. The following NUC turns are from `turns_taken` and `machine_holds`.

| Work and call | Measurement | Asked | Took the turn | Turn ended |
| --- | --- | --- | --- | --- |
| W1020 `call/67` | `test-instructions` | 10:31:29.515 | 10:39:42.024 | |
| W948 `call/82` | `test-instructions` | 10:33:36.801 | 10:47:58.716 | |
| W960 `call/80` | `compute-regression` | 10:33:58.900 | 10:55:45.973 | 11:01:59.435 |
| W992 `call/75` | `cold-build` | 10:37:27.879 | 11:41:54.483 | 12:15:28.665 |
| W992 `call/77` | `rust-build` | 10:37:29.236 | 12:15:28.665 | |

W992's already dispatched `cold-build` finished successfully. GitHub's run was `48970011197`, as `timed` records.
Its next recorded NUC turn belonged to `call/77`, which took the turn as `call/75` gave it up, six minutes after the
pause. The overseer's message 58 reported `call/76` and GitHub run `48973048219`. GitHub's job listing showed that
run's measurement job in progress when read. The engine had yet to keep a `timed` row for it, so the records do not
tie that run number to `call/77`. They do establish which call took the new NUC turn while W992 was paused.

The overseer's message 55 identifies W960 as repairing Whitefoot's red main. Its `call/80` took its turn after W1020
and W948, whose recorded requests came earlier. That slice had already finished before the pause of W992. This shows
the absent repair preference independently of which request the overseer later saw waiting.

## How admission worked during the incident

`GitHub::run_slice` first looked for an already dispatched workflow. For a new self-hosted slice,
`Machines::hold` closed an engine-only machine to other jobs and `Machines::turn_asked` waited for its semaphore in
arrival order. The wait could see withdrawal through `Stop`. It received neither the work's pause nor the architect's
identification of a main repair. Taking and releasing the turn at the same instant in the W992 records shows the
handoff. The code locates the missing eligibility check there. Each later slice requested another turn.

## Cost of checking the queue at admission

Ordinary placement (`Machines::place`) takes the machine's account lock and asks each slice queued for that machine
whether it can still be dispatched, which reads the work's published state; it makes no GitHub request. This is not
work to optimize performance, so no instruction count was measured, and the cost of that walk is a guess. What is
checked is the host's request count: `recovery_stops_at_a_host_fault_and_another_launch_can_clear_the_same_scope` asserts
the calls the failing launch and the launch that clears the machine make.
