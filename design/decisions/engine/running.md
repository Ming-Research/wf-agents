# The engine's process

How the engine runs on a machine: its own process, where it keeps the works' worktrees, and the agents' programs it starts.

### decision one-process-serves-everything
The engine, its interface and the owner's page are served by one process.
- rejected: an agent proposed a separate process that serves the page and meets the engine only through the store; the owner rejected it, because the reasons for splitting them did not hold, and one process answers the owner at once and tells the page directly what happens.

### decision a-new-build-is-installed-by-hand
The program installed is the artifact CI builds for macOS arm64 at one commit, never compiled on the machine; it is installed and started by hand: the engine never installs a build or restarts itself.
- replaced: Compiling the program on the machine that runs it at each install was on main; the owner changed it, because about 33 installs in ten days each compiled the whole repository on that machine and fought the running agents for the processor.
- rejected: an agent proposed building only by hand at the install, for the one commit; the owner rejected it, because every install would wait for a whole build and a commit that does not build on macOS would show only then.
- rejected: an agent proposed a deployment in which CI builds a package after a merge and the engine restarts on the new package when no round is running; the owner rejected it, because changing the engine by hand is fine once the system improves itself and passes acceptance on the test system.
- rejected: an agent proposed that the engine install itself and restart on each green commit of main, as wf-board's deploy agent did; the owner rejected it, because a restart holds every work until the owner looks, so a redeploy at each merge would stop the night's works.

### decision the-flows-are-the-programs-own
The engine runs the flows its program carries, built in from the source the program is built from and taken out into the data directory at start; a flow in a directory runs only where one is given.
- replaced: Taking the flow files from main's latest commit as the engine starts was on main; the owner changed it, because a flow main had moved on to could use a field the installed program did not know, and the engine then could not start.
- rejected: an agent proposed that the program carry its commit and the start script take the flow files from that commit; the owner rejected it, because program and flows would stay two things matched by a number, kept by a script outside the repository.

### decision the-programs-flows-are-named-on-the-command-line
The program's own flows are named by `--program-flow`, given once for each, in the order given, which is the order the flow page lists them; `--flow` is refused beside it.
- rejected: an agent proposed an ordered list of flow names in the installation's settings; the owner rejected it, because an argument used as `--flow` is used changes least, where a setting adds a key and a change to the settings page, its example and the checks.

### decision the-program-says-the-commit-it-was-given
`wf-agents --version` and the engine's start line say the program's version and the commit the build was given in `WF_BUILD_COMMIT`, or `unknown` where it was given none; the build runs no git.
- rejected: an agent proposed that the build script run git for the commit and for whether the checkout has changes; the owner rejected it, because the result would depend on the checkout's state, which a build not made from a git checkout cannot give.
- rejected: an agent proposed that the program carry no commit; the owner rejected it, because after an install no one could then say which source the program, its page and its flows were built from.

### decision a-works-worktree-is-in-the-data-directory
A work's worktree is made in the data directory, under `worktrees/`, on a branch of the work's own.
- rejected: an agent proposed putting the works' worktrees under the directory of the wf projects; the owner rejected it, because that directory belongs to wf, and wf-agents' worktrees go under its own data directory, which git keeps with the worktrees ignored.
- rejected: an agent proposed keeping the worktrees, the logs and the tools' output apart from the data, as a runtime that can be thrown away; the owner rejected it, because what cannot be thrown away belongs in the data.

### decision a-continuing-work-has-a-branch-of-its-own
A work whose item continues a branch or pull request is made on a new branch of its own, from the head of what the item names, and the old branch is left as it was.
- rejected: an agent proposed that the work commit on the old branch itself, the old pull request staying its own; the owner rejected it, because the branch name would no longer come from the work's number alone, the old branch would not stay as it was, and two works could not continue one branch.

### decision agents-run-by-their-programs-print-mode
An agent's round is one run of the print mode of the agents' program the installation names, `claude -p` for Claude Code's command line and `codex exec` for Codex's.
- rejected: an agent proposed running the agents through the Claude Agent SDK; the owner rejected it, because with a print mode he can switch accounts in the terminal or move to another program, since many programs have one, and the SDK showed no advantage that a print mode lacks.

### decision the-agents-program-is-reached-through-one-interface
The carrier reaches the agents' program only through the interface of `crates/program`; each program is a crate of its own, the binary registers them, and the installation names the one in use.
- rejected: an agent proposed the interface and Claude's implementation as two modules of the carrier's crate, with no crate of their own; the owner rejected it, because the compiler would then no longer keep the carrier from calling Claude's details directly.
- rejected: an agent proposed each level naming its own program and model; the owner rejected it, because no concrete problem it solves could be named.

### decision a-call-the-stream-does-not-tell-is-a-line-its-hook-appends
Where the program's stream tells no call to the model, as Codex's does not, its hook after each call appends the call's report to a file, which the carrier takes into the round's stream as it comes.
- rejected: an agent proposed following the session's file in the program's directory, which tells the subscription's windows too; the owner rejected it, because its format is the program's own and undocumented, and it is found only by the session's id once the stream names it.

### decision a-start-says-how-many-messages-it-gives
Each start of the agents' program says how many messages it gives, each answered by a result of its own, and a fork's question is answered once its stream holds that many results.
- rejected: an agent proposed a method of the program saying how many messages only a fork gives; the owner rejected it, because the count and the input would then be given in two places, and a change to one could miss the other.
- rejected: an agent proposed running Codex's fork as two starts, its first message and then its question; the owner rejected it, because a fork would be two processes, each able to fail, and Codex's forks read no cache, so the first only costs more (data: `research/codex-trials/report.md`).

### decision the-programs-own-system-prompt-stays
The agents' program keeps its own system prompt, with the line's system prompt appended after it, and keeps its tool for sub-agents.
- rejected: an agent proposed loading only the tools the agents use and dropping the program's own system prompt and its sub-agent tool; the owner rejected it, because he wanted to keep the prompt, and leaned toward keeping the sub-agents, though he was unsure about them.

### decision the-agents-program-streams-its-input-and-output
The agents' program gives its output as a stream of JSON, one line for each thing it does, and takes its message as a stream of JSON where it takes one: Codex's takes plain text.
- replaced: One result given at the end of the round was on main; the owner changed it, because the old engine streamed the output and so showed what an agent is doing, and that is to be shown again.
- replaced: Giving the message as plain input was on main; the owner changed it, because the old engine streamed it, and a stream can carry pictures.

### decision tool-inputs-are-checked-before-they-stream
The engine runs Claude Code's command line with `CLAUDE_CODE_ENABLE_FINE_GRAINED_TOOL_STREAMING` set to 0, so that the service checks each tool's input as JSON before it streams it.
- replaced: Leaving the program to stream tool inputs as they are made was on main; the owner changed it, because it matters to mend the returns that came back cut off, and with that streaming the service no longer checks a tool's input.

### decision an-agent-ends-with-the-engine
An agent's program, like every program the engine runs, is stopped when the engine's process ends, however it ends, by a small shell in its own process group that waits on a pipe the engine holds.
- replaced: Letting the agents' programs outlive the engine, with the next engine stopping them before it runs a round, was on main; the owner changed it, because a program left running spends and changes the worktree unseen: one ran eight seconds after the engine ended and committed.

### decision the-programs-directory-is-the-engines
The agents' program keeps its settings and sessions in the engine's `profile/` in the data directory, and deletes none: Claude Code's is told to keep a session for a thousand years.
- replaced: A directory for the program named by the installation's `agents.config_dir`, under the data directory's `agents/`, was on main; the owner changed it, because he did not want to keep that `agents` directory.
- replaced: The program's own cleanup, deleting a session after thirty days, was on main; the owner changed it, because it deleted the agents' transcripts, which he wanted kept.

### decision the-agents-git-runs-the-engines-hook-only
An agent's git runs only the engine's hook, found through git's own environment variables; the repository's own hooks do not run for the agents' commits, and no configuration is written.
- rejected: an agent proposed a forwarding script for each of git's hook names, calling the repository's own hook; the owner rejected it, because a heavy hook would run on the host's processor, and the engine's own git runs no hooks.

### decision the-program-reads-only-the-users-settings
No command that runs the agents' program lets it read a settings file a work's worktree holds: Claude Code's reads only the user's (`--setting-sources user`), Codex's none (`--ignore-user-config`).
- replaced: Setting which settings files the program reads in the installation (`agents.setting_sources`) was on main; the owner changed it, because every installation had to keep the same value, and any other would let the program read files an agent can write.

### decision agents-run-as-the-engines-user
The agents' program runs as the engine's own system user, and nothing the engine does keeps it out of the data directory; only the program's own rules do.
- rejected: an agent proposed another system user for the agents, or else refusing the data directory to their file tools by path and dropping the shell commands that read files; the owner rejected it, because an agent works in its own worktree, and only some harmless commands were to be allowed.

### decision a-stop-waits-for-the-rounds-under-way
Asked to stop, the engine begins no round of any work and ends once the rounds under way have ended and their returns are kept; a stop at once cuts them off.
- rejected: an agent proposed waiting only for the rounds still within their cell's usual time, and cutting off those past it; the owner rejected it, because a round past its usual time is not near its end, and the rounds cut off would often be the longest.
- replaced: Stopping at once, with the next start going on from what each cut-off try kept, was on main; the owner changed it, because every stop, and so every install of a new build, lost what was left of each round under way and its return.

### decision what-a-program-leaves-is-stopped
As a program the engine runs ends, by itself or stopped, what is left in its group or in a group its descendants were seen to make as it ran is stopped, TERM then KILL 3 s later, and counted with it.
- rejected: an agent proposed waiting for what a program left to end by itself, its time and cost counted in its round; the owner rejected it, because the round would hold its slot for output nobody reads, and a service left running would never let it end.
- replaced: Leaving what a program left in its group running, unwatched and uncounted, was on main; the owner changed it, because it went on running and spending where nobody saw it, while nobody reads what it does once its program has ended.
- replaced: Stopping only what was left in the program's own group was on main; the owner changed it, because Codex runs each of its model's commands in a group of its own, which went on running after the program was stopped.

### decision data-directory-is-made-on-purpose
The engine makes a data directory's store only when started with `--new`, and refuses `--new` where the directory holds a store, so that a named directory is never taken for a new data directory.
- rejected: an agent proposed no switch: a directory that holds a store is run in, one that holds none is refused unless it holds only a known list of entries; the owner rejected it, because the list is arbitrary and an empty wrong directory is not caught.
