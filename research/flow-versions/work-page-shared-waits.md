# Shared waits on the work page and time bar

Evidence for #1448. Keep this record while the reasons for choosing how the time bar reads shared waits still apply.

The [route tests](../../crates/web/tests/all/routes/kept.rs) start the real service loop with a scripted agent and
read both the current state and the bar of W4 from the same work response. W2 and W4 belong to the same project.
In one case W2 holds the merge turn. In the other, it takes the only agent slot. W2's agent reports that the
service is unavailable. The service check succeeds, and W2 tries first. The test reads W4 before the failure,
during the outage, during that retry, and after the retry returns.

| Scenario | Work page, in order | Time bar at each read, with repeated cells collapsed |
| --- | --- | --- |
| Merge turn | Turn, service unavailable, shared wait for W2's retry, turn | `q`, `q`, `q`, `q` |
| Agent slot | Slot, service unavailable, shared wait for W2's retry, slot | `s`, `su`, `sus`, `sus` |

Here `q` is the turn, `s` is a slot and `u` is service unavailable. Both tests in the
[route run](https://github.com/Ming-Research/wf-agents/actions/runs/49809929228) failed at their bar assertions.
The [Chromium probe](https://github.com/Ming-Research/wf-agents/actions/runs/49808787862) passed by finding
the disagreement. The Rust test in that job failed. The probe rendered the
[captured fields](https://github.com/Ming-Research/wf-agents/actions/runs/49806969549) `now` and `bar` from
the turn case through the production work view, with a fixture for the surrounding work page.
The work line showed “Waiting for the engine” and the block under the pointer said
“Waiting for its turn to check and merge”.

The following analysis traces the code on [main at the time of the
read](https://github.com/Ming-Research/wf-agents/commit/ad27276a804b6cd22911c5b56a9353816cc9970e).
The cases beyond the route reads are deductions from that code.

## Which wait applies

[The work line](../../crates/web/src/works.rs) gives a stop and then a shared hold precedence over the turn and
the slots. In [the bar](../../crates/driver/src/time.rs), moving the arm for the outside up in `waited` would
still miss a new run. The walk returns a wait for the turn alone. [`would_begin`](../../crates/driver/src/owner.rs)
admits only a run about to start or continue. The owner reader already adds the two single waits to that set.
For a run at rest the bar tests the turn before the service. [The engine](../../crates/engine/src/held.rs)
checks the run's next step to tell whether the turn holds a round.

The slot example also has a release in the other direction. [A round takes a slot](../../crates/decide/src/room.rs)
only while it runs. In the one-slot script the failed round gives the slot up, then the retry takes it again.
Seeing a slot wait before and after the outage does not establish continuous occupancy. For a release strictly
inside a shared wait, let a different work hold the resource. Give the failure to another project using the same
service. While the hold stands, let the holder finish its round and yield its slot, or finish and give up the turn.
The waiting work can now reach `Run`, but [the shared hold still prevents the
start](../../crates/engine/src/handle.rs). Once released, a work with both resources free can run directly.
If the turn still belongs to another work, [its place in line](../../crates/driver/src/turn.rs) survives the overlap.

## Can the existing records give the end?

Consider two ordinary works sharing one slot. The first fails, a check succeeds, and the first work retries.
Keep the times of the failure, retry start and successful return fixed. Give the retry an early answer in one
history and a later answer in the other, both before the return. In between, the second work waits for the slot
in the first history and for the service in the second.

The [service loop](../../crates/service/src/lib.rs) takes the answer at its clock time. In the
[driver](../../crates/driver/src/lib.rs), `answered_in_scope` adds the round's identity to an in-memory set.
In this example the retry stays busy, `look` starts nothing and `fill` has no slot to give away.
With no other changes, `step_following` saves neither work. The [store](../../db/schema.sql) has no time of this
answer. The `received` flag in `measured` says whether the program took the message. The `first_read` column
counts tokens. Neither dates a service reply. Both histories can therefore have identical round records and
moments. Even the next start of a different work would give only an upper bound on when the service let it through.

| Event after the failure | What the other work can report from the live rule | Where a rule based on rounds alone loses information |
| --- | --- | --- |
| The check succeeds while no round can go first | The scheduling wait can show until a retry actually begins. | Neither the check nor that gap has to leave a round. |
| One retry starts and returns successfully without an earlier answer | The shared hold lasts through the retry up to the return. | The start ends the retrying work's own wait only. |
| The service answers the retry early | Any remaining scheduling wait shows from the answer. | Using the return extends the hold. |
| The retry fails again without an answer | A shared failure keeps the hold, possibly with a new cause. A failure local to the work can let another try first. | Treating every end as success cuts a continuing wait. |
| A check clears an account limit | The affected rounds can go at once. | A return under that account can come later. |
| The driver reopens during a retry | It decides again without the previous launch's checks or early answers. | An answer before the restart may have released other works for a time. The new decision cannot date that release. |

These cases follow from [`Outage::holds_now`, `standing` and `came_back`](../../crates/driver/src/outage.rs).
The old history reader uses the next service start for agents and acts, and a qualifying return for a named
account limit. The [restart test](../../crates/driver/tests/all/driver/outage.rs) reads the retrying work and
checks the common span against the start too. Its own time running is correct even when the common span is short.
The [service restart cases](../../crates/service/tests/all/works/shared_wait.rs) require a fresh check.

## What to keep

The proposal is to keep changes in what the service actually held, once for each affected scope. Keep the cause
where it changes, and the release even when no work moves. Recording checks and answers instead would preserve
more detail, but a historical reader would have to repeat which evidence counted under the launch's rules.
A live correction alone loses the distinction between the two histories at the next start.

There is a second consequence of an answer that starts no work. In [`Service::tell`](../../crates/service/src/lib.rs),
an answer makes the service check for changes to limits and main. If neither changes, the answer alone sends no
notice. An [item read](../../crates/web/src/items_cache.rs) compares the current outages with the previous ones.
A hold that begins and ends between reads can leave those equal. The history needs to reach readers even in
these cases.

Read each interval from its start up to, but excluding, its end. A pause of the waiting work cuts its displayed
wait at [pause and resume](../../crates/driver/tests/all/driver/turn.rs). A recorded stop cuts an eligible wait
from [the first request to the next start](../../crates/driver/tests/all/driver/stopping.rs). Neither moves
the service's own edges. Keep what ran and explicit holds of a call ahead of these waits.
Use the same intervals for the bar and [System](../../crates/web/src/system/part.rs). Leave the
[stretches saved when a work ended](../../crates/work/src/time.rs) intact. Where a past gap cannot be attributed,
the [page already has a mark for unknown](../../client/src/works/words.ts).

## When the current cause began

The following cases follow from the code at [578d1304](https://github.com/Ming-Research/wf-agents/commit/578d1304404919a808ae3bbef6c0ccc913b6d931).
They are examples for tests. The route runs above did not exercise them.

| What happened | What a reader can date |
| --- | --- |
| At 10:00 a round finds the service unavailable. At 10:02 a check finds the network down. At 10:04 another check says the same. | The outage began at 10:00. The network has held rounds since 10:02. The latest check was at 10:04. |
| At 10:06 a check finds the service well. No round can begin until 10:07. The service answers that round at 10:08. | Between 10:06 and 10:07 no shared cause holds the rounds. The first retry holds other eligible works from 10:07 up to 10:08. |

In [the driver](../../crates/driver/src/outage.rs), `outage_in` dates `since` from the first contributing failure.
`began` identifies the wait for the checks. [The page](../../client/src/works/words.ts) can pair the latest
cause with the first failure's time. Even the latest check's time would give the wrong start in the first
example. The [attention line](../../crates/driver/src/attention.rs) uses the original time, and its
[fingerprint](../../crates/web/src/attention.rs) deliberately ignores the progress of the checks.
Keep those meanings separate from the start of the current cause.

For the time covered by the new records, the change that applies at a time gives both the cause and its start.
The same lookup at the latest committed change gives the current reading. A slice needs the state in force at
its left edge and only the changes inside it, including changes of which account applies. A release ends the
preceding hold even when no work moves. The order of the committed changes distinguishes changes at one time
and tells the item cache about a whole wait between reads.

The old [history reader](../../crates/driver/src/outage.rs) joins every service's and account's stretches into
one list in `Outside::join`. [Saving an ended work](../../crates/driver/src/lib.rs) copies that list in
`keep_times`. Borrowing the index for just the work's span avoids both copies for covered time. This is a
property to check by counting the entries visited with and without an older prefix. No speed was measured.

## From a change to the open work page

These are code paths to exercise in CI. The earlier browser probe replayed one response and tested no subscription.

- [The service](../../crates/service/src/lib.rs) can send a change for its own state, but the message the
  [web route](../../crates/web/src/works.rs) gives the page has no engine flag.
  [The items reader](../../client/src/works/source.ts) and [System](../../client/src/system/SystemView.tsx)
  look for a change of items or a list of works that grew. [The work screen](../../client/src/works/WorkView.tsx)
  gets the open panel's item from that reader. An answer with no new work moment needs the items indication.
  A test that asks for a fresh response itself misses this part of the path.
- [The work line](../../client/src/console/ItemWindow.tsx) reads `stateParts`. In the
  [catalogue](../../client/src/works/words.ts), a slot and the agents' service both name the engine.
  [The track](../../client/src/console/track.tsx) joins adjacent equal marks. One `u` block can therefore
  cover both a failure and a retry after a successful check. Its title has to describe the whole block.
  The line can name the current phase and the work going first. No elapsed time in a slot wait has to be
  visible on the bar yet at the instant the service answers.

## Which work needs the owner

[The driver](../../crates/driver/src/lib.rs) keeps a pinned account's check separately. The current
owner reader takes the default account's `cannot_run` even where the work line selects a pin's own wait.
Use the same applicable account for both. A check that finds the command line working ends the request
for owner action even if the other rounds must still wait for the first reply.
[Checking a delivered wait](../../crates/driver/src/watched/check.rs) also calls the owner reader, but
[`named_waits`](../../crates/driver/src/watched.rs) excludes `Ends::Outside`. A shared cause produces no
such reference. Test that exclusion separately from the work's actual owner count.

## Ordering a release when the clock goes back

[The service clock](../../crates/service/src/clock.rs) reads wall time. A hold at 10:02 followed by a release
at 10:01 would look open by insertion order and held at 10:03 by wall time. Both
[work moments](../../crates/work/src/lib.rs) and [turn changes](../../crates/driver/src/turn.rs) already
bound a new time by the preceding boundary. Apply the same rule to the shared changes, also respecting the
recorded time of a work event that caused the change. Keep insertion order at the resulting equal time.
In this example the release wins at 10:02 and the hold has no elapsed duration. Reopening must recover the
same ordering. Where [historical account selection](../../crates/driver/src/accounts.rs) cannot determine
which account applied, a wait that depends on that choice remains unknown.
