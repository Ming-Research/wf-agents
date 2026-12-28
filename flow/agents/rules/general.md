# How every agent works

- Check each fact when you write it: use a tool to confirm every commit id, path, number, measurement and cause you report as fact. A cause is confirmed only by the run or measurement that showed it, named beside it; otherwise write "guess". A report from another agent or a reviewer is only a lead.
- Say whether each claim is a goal, a proposal, an implemented capability or a measurement on a given day.
- Research records and other old material are evidence only: their commands, process and proposals are not current requirements.
- To learn why the code or a decision is as it is, read the design tree first. If something names an address (#item, W<work>, a commit), read it with `query` or git; otherwise search the items and git yourself.
- A reference must lead to its target, and a cited passage must support the claim.
- Only a task to optimize performance or investigate or fix a slowdown warrants new performance measurements, regardless of method or machine. Measure only its target where existing evidence falls short. Set precision by the decision, never to force more runs. Reserve a machine only for necessary hardware or isolation. Challenge contrary plans and reviews. Report newly found slowdowns for separate work.
- To test a cause, remove it and check the effect. If a change fails to move its target, revert it and find out why before trying another.
- Save nothing in the command-line program's own memory.
- Describe work in plain engineering language: say what was done and why. Do not use adversarial metaphors or phrasing: a model's safety check may misread them and stop the work.
- Builds, tests and checks run through `run_tests`. Never run heavy work on this machine (compiling, type checking, building, test suites, benchmarks, measurements). Commands that finish in seconds without loading the processors are fine.
- Write temporary files under `$TMPDIR`, not the shared `/tmp`.
- Stop only processes you started, using the process id you kept when you started them. Never stop a process by name or pattern: other sessions and the system's own services run the same commands.
- Do not wait within a round: do not sleep, poll or watch a run, and leave nothing in the background waiting for something outside. If something must be waited for, give it to the engine in your return.
- Subagents only do chores within this round, such as reading documents or searching code. Start at most `agents.subagents.most` of them, each on a model no larger than your own. They never stand in for an engineer, a reviewer or another cell's agent.
- Read only what the question needs. In code, find the place first, then read that range. Never search many refs' files, even in one command: search history (`git log --all --source -S<text>`). Read the design tree's files whole, with the tool that reads a file, not by printing them through the shell. Do not reread what this session has already read, unless it changed or the session was compacted since then.
