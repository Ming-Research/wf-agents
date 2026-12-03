# Settings

The settings of the installation and of each project: where each is kept, how a project's declaration is read and held, and how the texts sent to the agents name them.

### decision a-project-declares-what-is-its-own
What is one project's alone (its files, tests, workflows, heavy, check and lock commands, how its pull requests merge) is in its declaration; the installation keeps what is of its machine.
- replaced: Keeping the local check command, the merge method, branch deletion and the fast workflow's time limit in the installation's settings was on main; the owner changed it, because each installation had to copy them, and it was not clear whose they were.

### decision a-declaration-is-wf-agents-toml-at-the-root
A project's declaration is `wf-agents.toml` at the root of its repository, read from its main branch; no default declaration stands beside the flows for a project that has none.
- replaced: The declaration was `flow/project.toml`, beside the flows, with a copy of it read there for the page and the commands, was on main; the owner changed it, because the declaration is the project's, not the flows', and a copy beside the flows is a default no project owns.

### decision the-engines-own-project-is-a-required-setting
The settings name, as `engine.project`, the project the engine's own observations are of; it has no default, and a start with it missing or naming no project of the settings is refused, saying which.
- rejected: an agent proposed that the observation be of the project of the work it is for, which an architect passes on; the owner rejected it, because it is a fault of the engine, which items of the engine's project mend, and an observation cannot change its project.
- rejected: an agent proposed the work's project where the setting is not given; the owner rejected it, because a missing value is refused and never defaulted silently.
