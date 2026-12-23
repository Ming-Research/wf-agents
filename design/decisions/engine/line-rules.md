# The rules of a line

What the agents of a line may run and change, as set by the flow, the project's declaration and the installation.

### decision the-review-lines-only-read
The lines that review the plan and the code only read, as their files in the flow say, and are refused the tools that edit files and the git commands that change the repository.
- replaced: The review lines writing as any other line does was on main; the owner changed it, because the old engine's review lines only read.

### decision agents-cannot-push-however-it-is-written
Every start of the agents' program has GIT_ALLOW_PROTOCOL=none from refused.toml, so its git refuses every transport; an agent that resets it can still use the ssh key of the system user's own ~/.ssh.
- replaced: Refusing a push only by the command rule `git push` was on main; the owner changed it, because a rule matches how a command starts, so `git -C <path> push`, an environment prefix, `sh -c` or a script pushed past it.
- rejected: an agent proposed a pre-push hook in the engine's hook directory that always fails; the owner rejected it, because `--no-verify` or `-c core.hooksPath` bypasses it in one argument, which brings back matching by spelling.
- rejected: an agent proposed only widening the spellings the permission rules match, such as `git * push *` and refusing `env` and `sh -c`; the owner rejected it, because the spellings can never all be listed and a script or another interpreter is not matched.
- rejected: an agent proposed refusing only the push direction of ssh, by `GIT_ALLOW_PROTOCOL=ssh` and a script the engine writes for `GIT_SSH_COMMAND`; the owner rejected it, because https and file reads are still refused, so it also needs the principle changed, and it adds a script to keep.

### decision the-flow-says-what-agents-may-do
What agents may do is said in one file beside the flows, in words naming no program, which the agents' program a round runs with turns into its own arguments each round; the installation gives none.
- replaced: Giving the program arguments in the installation (`agents.args`) was on main; the owner changed it, because the set is the same on every machine, so each installation copied it, the copies drifted, and one held a machine's path.
- rejected: an agent proposed a file beside the flows that writes the program's own tool names and rules; the owner rejected it, because the flow would carry one program's way of writing, and an installation that names another program would be wrong (Article 1).
- rejected: an agent proposed the rules as constants in the carrier's code; the owner rejected it, because it breaks principle agents-get-only-what-the-flow-gives, and the rules could be seen only in code, outside the protected files.
- rejected: an agent proposed a data file per program that the engine embeds; the owner rejected it, because it breaks the same principle, and there is one agents' program, so a file per program solves a problem that does not exist yet.

### decision agents-have-a-home-of-their-own
Every start of the agents' program has HOME set to an empty home of the engine's own in the data directory, so that the owner's login of `gh` under his home is not found however a command is written.
- replaced: Giving the agents' program the owner's own HOME was on main; the owner changed it, because his login of `gh` lay under it and agents used it to start workflows and spend the 5,000 calls an hour the engine and the assistant share.
- rejected: an agent proposed setting only GH_CONFIG_DIR to an empty directory of the engine's, with HOME as it was; the owner rejected it, because `env -u GH_CONFIG_DIR gh` goes round it in one line and the ssh keys stay under the home.
- rejected: an agent proposed the program's own sandbox, with no network to GitHub and no read of the owner's directories; the owner rejected it, because it rests on one program's feature, its documentation says it may break the TLS of a Go program such as `gh`, and it was not tried.

### decision an-agents-program-runs-no-command-that-reaches-the-engine
Every agents' program is given WF_AGENTS_AGENT by refused.toml, and `wf-agents` with it set refuses every command but `help`, `flow` and `hook`; it stops misuse, not an agent that clears it.
- rejected: an agent proposed refusing only the commands that change something; the architect rejected it for the owner, because an agent would still read every project's content beyond what its flow gives it, and each new command would have to be told apart as looking or changing.
