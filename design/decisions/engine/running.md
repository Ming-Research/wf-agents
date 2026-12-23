# The engine's process

How the engine runs on a machine: its own process, where it keeps the works' worktrees, and the agents' programs it starts.

### decision one-process-serves-everything
The engine, its interface and the owner's page are served by one process.
- rejected: an agent proposed a separate process that serves the page and meets the engine only through the store; the owner rejected it, because the reasons for splitting them did not hold, and one process answers the owner at once and tells the page directly what happens.

### decision a-new-build-is-installed-by-one-command
One command installs CI's macOS arm64 build: it reads only the settings it needs, checks the build, waits for the engine to end, swaps the program and waits for it; the engine installs nothing.
- replaced: Installing by the steps of the data directory's README by hand was on main; the owner changed it, because each install needed someone watching it, and a step gone wrong stopped every work: a stop cut off a round, an old setting kept the new engine from starting.
- replaced: Compiling the program on the machine that runs it at each install was on main; the owner changed it, because about 33 installs in ten days each compiled the whole repository on that machine and fought the running agents for the processor.
- replaced: The install reading the whole settings file as the new program does, strictly, was on main; the owner changed it, because a change of the settings' format stopped the old install from installing the build that makes it, so installing took a hand crossing.
- rejected: an agent proposed building only by hand at the install, for the one commit; the owner rejected it, because every install would wait for a whole build and a commit that does not build on macOS would show only then.
- rejected: an agent proposed a deployment in which CI builds a package after a merge and the engine restarts on the new package when no round is running; the owner rejected it, because changing the engine by hand is fine once the system improves itself and passes acceptance on the test system.
- rejected: an agent proposed that the engine install itself and restart on each green commit of main, as wf-board's deploy agent did; the owner rejected it, because a restart holds every work until the owner looks, so a redeploy at each merge would stop the night's works.

### decision an-installed-build-is-signed-with-the-settings-identity
The install signs each new build with the identity the settings name, under a fixed identifier, before it replaces the old one; with none, the build stays unsigned and the install says so.
- rejected: an agent proposed no certificate, the system starting a small launcher that is never replaced and starts the engine; the overseer rejected it for the owner, because it adds a resident process whose fault stops the engine, and that macOS would keep the answers by it was only inferred.

### decision a-worktrees-files-are-written-without-the-repository-lock
A work's worktree is named holding the project's repository lock, and its files are written without it, the worktree locked as `initializing` until they are.
- replaced: Writing the files holding the lock was on main; the architect changed it for the owner, because works that start together then wrote their worktrees one after another, and merges waited behind them (data: `research/worktree-checkouts-queue-behind-the-repository-lock.md`).

### decision the-flows-are-the-programs-own
The engine runs every flow its program carries, built in from its source, in the order of their names, taken out into the data directory at start; a flow in a directory runs only where one is given.
- replaced: Running only the flows named by `--program-flow` in the start script was on main; the owner changed it, because each new flow needed a hand edit of the script and a restart, and a flow not named was refused for items.
- replaced: Taking the flow files from main's latest commit as the engine starts was on main; the owner changed it, because a flow main had moved on to could use a field the installed program did not know, and the engine then could not start.
- rejected: an agent proposed that `--program-flow` stay accepted and ignored for one version, so that the install of that version needs no hand edit of the start script; the owner rejected it, because it keeps a transitional parameter in the code.
- rejected: an agent proposed that the program carry its commit and the start script take the flow files from that commit; the owner rejected it, because program and flows would stay two things matched by a number, kept by a script outside the repository.

### decision agents-run-by-their-programs-print-mode
An agent's round is one run of the print mode of the agents' program its account was added for: `claude -p` for Claude Code's command line and `codex exec` for Codex's.
- replaced: A round running the print mode of the one program the installation names, for every work, was on main; the owner changed it, because a round of an item pinned to an account of another program runs with that program, to compare models.
- rejected: an agent proposed running the agents through the Claude Agent SDK; the owner rejected it, because with a print mode he can switch accounts in the terminal or move to another program, since many programs have one, and the SDK showed no advantage that a print mode lacks.

### decision the-agents-program-is-reached-through-one-interface
The carrier reaches the agents' program only through the interface of `crates/program`; each program is a crate of its own, the binary registers them, and a round runs with its account's program.
- replaced: The installation naming the one program in use for every round was on main; the owner changed it, because a pinned item runs with the program of its account, and the installation's program is the one only work pinned to none uses.
- rejected: an agent proposed the interface and Claude's implementation as two modules of the carrier's crate, with no crate of their own; the owner rejected it, because the compiler would then no longer keep the carrier from calling Claude's details directly.
- rejected: an agent proposed each level naming its own program and model; the owner rejected it, because no concrete problem it solves could be named.

### decision a-call-the-stream-does-not-tell-is-a-line-its-hook-appends
Where the program's stream tells no call to the model, as Codex's does not, its hook after each call appends the call's report to a file, which the carrier takes into the round's stream as it comes.
- rejected: an agent proposed following the session's file in the program's directory, which tells the subscription's windows too; the owner rejected it, because its format is the program's own and undocumented, and it is found only by the session's id once the stream names it.

### decision the-agents-program-streams-its-input-and-output
The agents' program gives its output as a stream of JSON, one line for each thing it does, and takes its message as a stream of JSON where it takes one: Codex's takes plain text.
- replaced: One result given at the end of the round was on main; the owner changed it, because the old engine streamed the output and so showed what an agent is doing, and that is to be shown again.
- replaced: Giving the message as plain input was on main; the owner changed it, because the old engine streamed it, and a stream can carry pictures.

### decision an-agent-ends-with-the-engine
An agent's program is stopped as the engine's process ends, however it ends, by a small shell in its own group.
- replaced: Letting the agents' programs outlive the engine, with the next engine stopping them before it runs a round, was on main; the owner changed it, because a program left running spends and changes the worktree unseen: one ran eight seconds after the engine ended and committed.

### decision a-short-command-ends-at-its-limit
A short command, async or sync, runs in a group of its own and is killed at its limit; an async one also as the engine stops in order, a sync one is waited for, and a crash leaves it to end by itself.
- replaced: Short commands in the engine's own process group, with what they left never stopped and a limit that killed the program alone, was on main; the architect changed it for the owner, because a command that had ended still held the engine to its limit, and what it left kept running unseen.
- rejected: an agent proposed a small shell in its own process group for each short command, as for an agent's program; the architect rejected it for the owner, because each of the engine's many git commands would start one more outside program, and the engine's cost and code would grow.

### decision a-program-run-from-a-thread-is-run-only-by-one-entry
A program the engine runs from a thread and waits for is run by one entry in carry with a limit; clippy refuses std's output and wait_with_output outside tests, save in the guards' crate.
- rejected: a reviewer agent proposed running the program in `carry_base` beside the entry that makes each command; the architect rejected it for the owner, because the group-stopping code a round also uses, which needs carry's stop type, would be split in two crates, to save one exception.

### decision the-engine-signals-by-the-system-call
The engine sends a signal to a process group it runs, and looks whether a group or a process is there, by the system call through the crate rustix, and starts no program for either.
- replaced: Starting the system's `kill` program for each signal and each look was on main; the owner changed it, because a start of an outside program must be shown needed, and a signal is one system call.

### decision programs-are-started-from-one-entry-for-a-named-purpose
`wf-agents`, the engine and its commands, makes every command of a program by one entry, for a purpose of a fixed list grouped by reason, and clippy refuses `Command::new` elsewhere but in tests.
- rejected: an agent proposed a guard that reads the sources, with a reason written beside each place that starts a program; the owner rejected it, because a script reading the sources is slow and inexact.
- rejected: an agent proposed one purpose for each place that starts a program, about 80; the owner rejected it, because nothing keeps a purpose to one place, so it closes no gap and repeats each reason in many entries.
- replaced: A test reading the sources to hold that git is started from one place, which gives it its settings, was on main; the owner changed it, because the entry gives every start of git its settings however the code names it, and the test knew only the literal word git.

### decision the-programs-directory-is-the-engines
The agents' program keeps settings and sessions in `profile/`, deleting none; a login's directory in `logins/` links its sessions there; a rehearsal uses a temporary one, removed.
- replaced: A directory for the program named by the installation's `agents.config_dir`, under the data directory's `agents/`, was on main; the owner changed it, because he did not want to keep that `agents` directory.
- replaced: The program's own cleanup, deleting a session after thirty days, was on main; the owner changed it, because it deleted the agents' transcripts, which he wanted kept.

### decision agents-run-as-the-engines-user
The agents' program runs as the engine's own system user, and nothing the engine does keeps it out of the data directory; only the program's own rules do.
- rejected: an agent proposed another system user for the agents, or else refusing the data directory to their file tools by path and dropping the shell commands that read files; the owner rejected it, because an agent works in its own worktree, and only some harmless commands were to be allowed.

### decision each-works-agents-have-a-temporary-directory-of-their-own
A work's agents get its own `TMPDIR`, holding their result files, and edit rights to it, not the system's; it goes as the work ends, but a writing line's shell can still write the shared `/tmp`.
- replaced: Giving every agent the engine's `TMPDIR` and the whole system temporary directory to edit was on main; the architect changed it for the owner, because a work wrote over another's helper scripts.
- rejected: an agent proposed also refusing, in the hook before a command, one that names a `/tmp/` path; the architect rejected it for the owner, because it adds a kind of refusal and a quoted path passes it.
- rejected: an agent proposed an OS sandbox that keeps agents from the shared `/tmp` and the engine's files; the architect rejected it for the owner, because it rests on a deprecated macOS feature.

### decision each-launch-of-the-engine-is-kept-with-what-it-ran-on
Each time the engine runs on a store, a launch is kept with its program, the text of the settings it read and the version of each flow, then each later application of settings, and how it ended.
- replaced: The program's commit printed once to the log, with no settings kept, was on main; the owner changed it, because after a fault the owner could not tell which code or which limit was running, and wrongly recorded costs could only be mended by guessing.

### decision a-start-the-engine-refuses-is-only-in-the-log
A start refused for a fault of the settings or the flows, or for a data directory another engine holds, ends before the engine runs on the store and keeps no launch; the log says it, with its time.
- rejected: an agent proposed keeping a launch and a refused end for a start refused for the settings or flows; the owner rejected it, because every refusing path would open the store first, a restart loop would swell the records, and a launch would no longer always have flows.

### decision the-log-says-a-line-at-most-once-an-hour-with-its-time
Every line of the engine's log begins with its time in UTC; a text said again is written at most once an hour, with how many times it came between; an orderly end counts what is in no line.
- replaced: Writing each line of the log as often as it happened, with no time, was on main; the owner changed it, because of 37,662 lines of the log 36,294 were one sentence and none had a time, so a fault could not be placed in time or seen among the rest.
- rejected: an agent proposed saying a text once in a run and counting the rest at the end; the owner rejected it, because an error that comes back after a while would not be written again.

### decision the-program-and-its-start-are-said-by-list-alone
`wf-agents list` says the program the engine runs and since when, and says no digest of the settings; the owner's page does not say it.
- rejected: an agent proposed also saying it on the owner's page, in the bar's part for the engine; the owner rejected it, because the page then stays as it is, which is the least, and it can be added when it is needed.
