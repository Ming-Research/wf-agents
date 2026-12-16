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
