# The commits of a work

What the commits of a work and of main say: whose they are, and which item and work they name.

### decision every-commit-names-its-item-and-work
Every commit of a work, and the one that merges it into main, ends with `Item: <n>` and `Work: W<n>` lines, added by a hook on the agents' git; find them with `git log --grep='^Item: 36$'`.
- rejected: an agent proposed writing the item's number with a # (`Item: #<n>`), following principle numbers-say-what-they-number to the letter; the owner rejected it, because GitHub links a # in a commit message to an unrelated pull request.

### decision every-commit-is-by-the-installations-identity
Every commit of the works is by the installation's `[commits]`, given to every round's git and the engine's own; a round whose branch holds another's commit not on main is sent back, and none leaves.
- replaced: The engine committing as `wf-agents <wf-agents@localhost>`, named in the flow's files, was on main; the owner changed it, because who a commit is by is the owner's on each machine, and that address put another name in every project's history.
- replaced: Taking the agents' identity from the git configuration of their home, or from GIT_AUTHOR_* and GIT_COMMITTER_* kept in `agents.env`, was on main; the owner changed it, because the engine's own git read neither, and a `-c` or a repository's configuration overrode them.

### decision commits-of-main-not-by-the-identity-are-listed
The watch of main lists each commit main holds by any parent whose author or committer is not the installation's identity, for the System view and `wf-agents system`; it refuses none.
- rejected: an agent proposed a ruleset on each repository's main that refuses a push by its commits' emails; the owner rejected it, because GitHub has that rule only on Enterprise, and one look of the engine covers every project from the one identity.
- rejected: an agent proposed a step of each project's CI that fails a pull request holding a commit by another; the owner rejected it, because it sees no push to main nor GitHub's own merge commit, stops nothing unless required, and keeps the identity in each repository.
