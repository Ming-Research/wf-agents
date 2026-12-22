# Work faults on the item and in the waiting list

Evidence for #1447, for the engineer and reviewers checking work fault reporting.

- Observation O1666 in W377 reported that the driver could hold a work for missing round information and the item
  page could give the cause as repeated decisions. The regression in `crates/web/tests/all/routes/broken.rs` opens a
  real SQLite store whose historical flow outline lacks the cell a kept round ran at. The unmodified engine serves an
  item with the repeated-decision reason. Its attention response has the startup observation and lacks a `fault` line
  for that work. The test fails on both assertions. [CI run 49806549288](https://github.com/Ming-Research/wf-agents/actions/runs/49806549288)
- Probe commit `dda4d7b90376daa5ec27231ecf643247777aba07` temporarily lowered the decision bound to one pass. A scripted
  round failed with a passing cause. The real engine reached its bound on the next decision and held the work. The
  work route reported the repeated-decision reason and the attention route returned an empty list. The probe exercises
  reporting when the bound is reached. Whether an ordinary work reaches the production bound remains unverified.
  [CI run 49807111666](https://github.com/Ming-Research/wf-agents/actions/runs/49807111666)
- Chromium rendered the first run's captured `now` object in the item window and showed the repeated-decision reason.
  The browser probe used the captured value and the route tests ran the service separately. The probe changes were
  reverted. [CI run 49807111666](https://github.com/Ming-Research/wf-agents/actions/runs/49807111666)
- The missing-time regression omits the first work's moments at the storage interface, as the driver test for W377's
  case does. The item and attention routes both gave a `broken` state saying that the entry at place 6 had no time.
  The summary was marked unreadable. The startup observation was present. This reproduces loss of the driver's
  missing-round-time reason when the page cannot read the rest of the summary. In the same run the missing-cell
  regression also checked that the startup observation was present.
  [CI run 49809105286](https://github.com/Ming-Research/wf-agents/actions/runs/49809105286)

After the fix, the same startup tests reported a fault and the driver's cause in both reads. The `look` test also
reported the known cause with the round time missing. [CI run 49813417923](https://github.com/Ming-Research/wf-agents/actions/runs/49813417923)

The probe on `59c6b9d34e54fe5fbd7d030ef5e715dbaf724158` used the lowered bound again. The work and attention routes
gave the same reason even though the last saved time did not change, and querying attention with the new mark gave
no second fault line. Chromium rendered the missing-time reason with the item marked unreadable. The probe and its
lowered bound were reverted. [CI run 49813412402](https://github.com/Ming-Research/wf-agents/actions/runs/49813412402)
