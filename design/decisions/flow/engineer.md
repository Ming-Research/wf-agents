# The engineer's flow

What the engineer's flow is from its start to its end: its cells and their order, and what is true of all of them.

### decision the-cells-are-laid-out-from-what-each-solves
The flow's order is S1, R0, R1, R2, D1, D2, P1, P2, Q1, Q2, I1, I2, I3, T1, T2, T3, T4, D3, T5, M1, M2, M3, M4, M5, M6, M7, and each agent cell's file opens with the problem it is there to solve.
- replaced: The old engineer's flow, of about twenty-five cells, was on main; the owner changed it, because in the new design the cells were to be laid out from the problem each one solves, since copying the old cells would bring their problems back.
- rejected: an agent proposed mapping the old cells onto thirteen new ones; the owner rejected it, because what he wants is the problems solved, by a layout that follows the new design, not the old cells copied.

### decision weight-is-decided-in-the-work
How heavy a work runs is decided during the work: R1 says in `deep_needed` whether deep research is needed, and T2 in `needs_testing` whether adversarial testing is; the item carries no mark of it.
- replaced: A light or a full route, which the architect marked when it made the item, was on main; the owner changed it, because the route should follow how hard the task really turns out to be, judged as the work is done, and almost no item was marked, so all ran the heavy way.
- rejected: the owner proposed two separate light flows, one for a bug fix and one for a small settled feature; the owner rejected it, because a light route kept in the engineer's flow must be as good as it can be, and chosen by the task's real difficulty.
- rejected: the owner proposed that a simple fix made in the research go straight to the reviews; the owner rejected it, because a way out to the reviews would bring the implementation's checks into the research, and simple works lose their time elsewhere.

### decision opinions-are-inputs
What a judging or doubting cell says about a cell's work goes into their dialogue, and that cell answers by running again; no separate cell fixes what was objected to or checks the fix.
- replaced: A cell that fixed what the review found, and another that checked the fix, was on main; the owner changed it, because a fix is an increment: the old chart handled it badly, and the new one runs it as the implementation running again on what changed.

### decision an-accepted-unchanged-work-ends-with-its-evidence
The engine completes a permitted evidence-only submission once reviews, existing decisions and the Git checks pass, preserving its conclusion and releasing dependents.
- rejected: an agent proposed an extra confirmation for every eligible conclusion; the architect rejected it for the owner, because the work and its dependents would wait for that confirmation.
