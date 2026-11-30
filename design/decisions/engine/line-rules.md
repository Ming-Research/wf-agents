# The rules of a line

What the agents of a line may run and change, as set by the flow, the project's declaration and the installation.

### decision the-review-lines-only-read
The lines that review the plan and the code only read, as their files in the flow say, and are refused the tools that edit files and the git commands that change the repository.
- replaced: The review lines writing as any other line does was on main; the owner changed it, because the old engine's review lines only read.

### decision agents-cannot-push-however-it-is-written
Every start of the agents' program has GIT_ALLOW_PROTOCOL=none from refused.toml, so its git refuses every transport; an agent that resets it, `gh`, git-lfs and a direct remote helper are not stopped.
- replaced: Refusing a push only by the command rule `git push` was on main; the owner changed it, because a rule matches how a command starts, so `git -C <path> push`, an environment prefix, `sh -c` or a script pushed past it.
- rejected: an agent proposed a pre-push hook in the engine's hook directory that always fails; the owner rejected it, because `--no-verify` or `-c core.hooksPath` bypasses it in one argument, which brings back matching by spelling.
- rejected: an agent proposed only widening the spellings the permission rules match, such as `git * push *` and refusing `env` and `sh -c`; the owner rejected it, because the spellings can never all be listed and a script or another interpreter is not matched.
- rejected: an agent proposed refusing only the push direction of ssh, by `GIT_ALLOW_PROTOCOL=ssh` and a script the engine writes for `GIT_SSH_COMMAND`; the owner rejected it, because https and file reads are still refused, so it also needs the principle changed, and it adds a script to keep.
- rejected: an agent proposed taking away the means of pushing, by the program's sandbox on the network or a home with none of the owner's keys; the owner rejected it, because it was not looked into, rests on one program's own feature, and another home breaks git's identity and the tools.

### decision the-flow-says-what-agents-may-do
What agents may do is said in one file beside the flows, in words naming no program, which the agents' program in use turns into its own arguments each round; the installation gives none.
- replaced: Giving the program arguments in the installation (`agents.args`) was on main; the owner changed it, because the set is the same on every machine, so each installation copied it, the copies drifted, and one held a machine's path.
- rejected: an agent proposed a file beside the flows that writes the program's own tool names and rules; the owner rejected it, because the flow would carry one program's way of writing, and an installation that names another program would be wrong (Article 1).
- rejected: an agent proposed the rules as constants in the carrier's code; the owner rejected it, because it breaks principle agents-get-only-what-the-flow-gives, and the rules could be seen only in code, outside the protected files.
- rejected: an agent proposed a data file per program that the engine embeds; the owner rejected it, because it breaks the same principle, and there is one agents' program, so a file per program solves a problem that does not exist yet.
