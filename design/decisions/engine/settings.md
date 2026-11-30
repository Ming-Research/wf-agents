# Settings

The settings of the installation and of each project: where each is kept, how a project's declaration is read and held, and how the texts sent to the agents name them.

### decision a-project-declares-what-is-its-own
What is one project's alone (its files, tests, workflows, heavy, check and lock commands, how its pull requests merge) is in its declaration; the installation keeps what is of its machine.
- replaced: Keeping the local check command, the merge method, branch deletion and the fast workflow's time limit in the installation's settings was on main; the owner changed it, because each installation had to copy them, and it was not clear whose they were.

### decision a-declaration-is-wf-agents-toml-at-the-root
A project's declaration is `wf-agents.toml` at the root of its repository, read from its main branch; no default declaration stands beside the flows for a project that has none.
- replaced: The declaration was `flow/project.toml`, beside the flows, with a copy of it read there for the page and the commands, was on main; the owner changed it, because the declaration is the project's, not the flows', and a copy beside the flows is a default no project owns.
