# Settings

The settings of the installation and of each project: where each is kept, how a project's declaration is read and held, and how the texts sent to the agents name them.

### decision a-project-declares-what-is-its-own
What is one project's alone (its files, tests, workflows, heavy, check and lock commands, how its pull requests merge) is in its declaration; the installation keeps what is of its machine.
- replaced: Keeping the local check command, the merge method, branch deletion and the fast workflow's time limit in the installation's settings was on main; the owner changed it, because each installation had to copy them, and it was not clear whose they were.

### decision a-declaration-is-wf-agents-toml-at-the-root
A declaration is `wf-agents.toml` at the root, read from main when the engine begins to care for it and as main moves, but a project held at its start waits for a later start; none has a default.
- replaced: The declaration was `flow/project.toml`, beside the flows, with a copy of it read there for the page and the commands, was on main; the owner changed it, because the declaration is the project's, not the flows', and a copy beside the flows is a default no project owns.
- replaced: Reading the declaration only as the engine started was on main; the owner changed it, because a declaration merged after the start was ignored: seven measurements merged in one project could not be named, and a key the running program did not know held a whole project.

### decision a-declaration-main-gains-that-the-engine-cannot-use-is-gone-without
A declaration main gains after the start that the engine cannot use is gone without: it keeps the last it could use, and says so in an observation and in the owner's question before the merge.
- rejected: an agent proposed holding the project as a start does, its works paused with the reason said, until the engine starts again; the owner rejected it, because the hold of a whole project that happened once would repeat at each such merge, with every work waiting for the owner's restart.

### decision a-project-held-at-its-start-is-carried-again-by-a-later-start
A project held at its start waits for a later start: a fix on main alone does not carry it, and a change of its repository, main branch or GitHub repository makes another project.
- rejected: an agent proposed reading a held project's main again as it moves, as a running project's is; the architect rejected it for the owner, because it needs a new read path, while the restart needs none and the install guide matches the code; the restart's cost is a wait after each fix.

### decision each-reading-of-a-declaration-is-kept
Each launch's first reading of a project's declaration, and each later one whose text or whose being usable differs, is kept with its commit and time in records only added to.
- rejected: an agent proposed keeping only the declaration in use, and why the engine is behind, in memory; the owner rejected it, because a restart would say the same unusable one again, none could tell which declaration a run went on, and the page and the engine would read memories of their own.

### decision a-save-puts-the-settings-in-force-at-once
A save puts the settings file in force in the running engine in one step of its loop, refusing what takes away what unfinished works use; the Settings view's Restart stops the engine on the file.
- replaced: Putting in force at once only the slots of a project the engine runs, every other saved key waiting for a start, was on main; the owner changed it, because every item saved on the page should take effect at once, from the next place that uses it.
- replaced: A Save and restart button, with a column and a count of the changes waiting for a restart, was on main; the owner changed it, because a save puts every key in force at once, so no change waits for a restart and a restart is no longer part of a save.
- rejected: an agent proposed removing Save and restart and the restart route, leaving Save alone; the architect rejected it for the owner, because the Settings view could then no longer restart the engine, nor choose whether the works go on after it.
- rejected: an agent proposed letting a save or a restart take away a project, a level or a program's table that works not ended use, their rounds then failing with a reason; the owner rejected it, because a wrong setting would stop every work that depends on it, seen only in the pause's reason.

### decision the-engines-own-project-is-a-required-setting
`engine.project` names the project of the engine's observations, but a machine fault's, a slower step's and a slow fast request's, of the works' project; a start without it or naming none is refused.
- rejected: an agent proposed that the observation be of the project of the work it is for, which an architect passes on; the owner rejected it, because it is a fault of the engine, which items of the engine's project mend, and an observation cannot change its project.
- rejected: an agent proposed the work's project where the setting is not given; the owner rejected it, because a missing value is refused and never defaulted silently.
