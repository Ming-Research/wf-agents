# Shared waits on the work page and time bar

Evidence for #1448. Keep this record while the reasons for choosing how the time bar reads shared waits still apply.

The route tests start the real service loop with a scripted agent and read both the current state and the bar of W4 from the same work response. W2 and W4 belong to the same project. In one case W2 holds the merge turn. In the other, it takes the only agent slot. W2's agent reports that the service is unavailable. The service check succeeds, and W2 tries first. The test reads W4 before the failure, during the outage, during that retry, and after the retry returns. [Route tests](../../crates/web/tests/all/routes/kept.rs)

| Scenario | Work page, in order | Time bar at each read, with repeated cells collapsed |
| --- | --- | --- |
| Merge turn | Turn, service unavailable, shared wait for W2's retry, turn | `q`, `q`, `q`, `q` |
| Agent slot | Slot, service unavailable, shared wait for W2's retry, slot | `s`, `su`, `sus`, `sus` |

Here `q` is the turn, `s` is a slot and `u` is service unavailable. Both route tests reached their bar assertions and failed there. A Chromium probe also rendered the `now` and `bar` captured during the turn case through the production work view. The work line showed “Waiting for the engine” and the block under the pointer said “Waiting for its turn to check and merge”. The browser used the captured fields with a fixture for the surrounding work page. [Route test run](https://github.com/Ming-Research/wf-agents/actions/runs/49809929228) [Route capture](https://github.com/Ming-Research/wf-agents/actions/runs/49806969549) [Chromium run](https://github.com/Ming-Research/wf-agents/actions/runs/49808787862)

The two differences have separate causes. `Now::of` checks the shared wait before the turn or a slot. `time::waited` checks the turn first, including when the engine holds an existing run at rest. For a live summary, `gate_of_waits` holds the other works while the first retry is under way. The historical shared span ends when that retry starts. An existing test expects that historical boundary even when the service first answers later, because the answer while a round runs is kept in memory. [Live summary](../../crates/web/src/works.rs#L4252) [Bar reason](../../crates/driver/src/time.rs#L1585) [Live gate](../../crates/driver/src/lib.rs#L8135) [Historical span](../../crates/driver/src/outage.rs#L1428) [Restart test](../../crates/driver/tests/all/driver/outage.rs#L1040)

The route tests cover the shared wait ending while the scheduling wait continues. They do not cover release of the turn or slot while the shared wait continues, a service answering before its first retry returns, or a restart during that retry.
