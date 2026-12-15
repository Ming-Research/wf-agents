# Who acts

Who makes each act on an item or a work, how a request names them, and how the engine keeps it.

### decision who-did-an-act-is-kept-with-it
Each act on an item or a work is kept with its maker, the architect with its run and call, and a missing maker is said as someone who was not kept.
- replaced: Keeping only whether a person or the outside did a thing, every act of a person read as the owner's, was on main; the owner changed it, because the owner could not tell what they decided from what a session decided for them, so reading the record afterwards checked nothing.

### decision who-did-a-thing-has-one-name
The page, command line and agent input name the owner, a session by its name, the architect by its project, or someone who was not kept.
- replaced: Using a separate set of actor names on the item page was on main; the owner changed it, because the same person had different names across views and the item page left out the architect's project.

### decision an-agent-is-told-its-run-was-let-on
An agent told that its run went on past its limit receives the permission to proceed and the result of the call.
- replaced: The message naming the owner as the one who let on the run was on main; the architect changed it for the owner, because another actor could have let it on.
- rejected: an agent proposed naming the recorded actor in the limit message; the architect rejected it for the owner, because the agent's task needs only the release and the shorter message carries no attribution to get wrong.

### decision a-person-wait-says-who-can-answer
The page and command line count all waits for a person and name the owner, or the owner and the project's architect when the architect can end that wait.
- rejected: an agent proposed counting only waits that only the owner can end; the architect rejected it for the owner, because one count must cover every wait and listing the others separately would give the owner two places to read.

### decision a-request-names-who-makes-it
A request that changes an item or a work names its maker, the page the owner and the command line the session in `WF_AGENTS_SESSION`, or is refused saying how; no request names a project's architect.
- rejected: an agent proposed a `--as NAME` on every command that changes something; the owner rejected it, because every command would be longer, a session that left it out or wrote it wrongly would learn only when refused, and the rules would remind it for ever.
- rejected: an agent proposed taking both `--as` and the environment variable; the owner rejected it, because one thing would have two ways, which drift apart later and go against solving within the design first.

### decision a-version-a-person-wrote-is-told-by-who-wrote-it
A cell and the page name a person's version by its recorded writer, and a session named architect is still named as a session.
- replaced: Telling every version a person wrote as written by the owner was on main; the owner changed it, because the architect answers most questions for the owner, and a cell told only the owner wrote the architect's choices into the design tree as the owner's.

### decision who-paused-or-let-on-a-work-is-named-as-the-record-keeps-it
A pause or let-on names its maker as the record keeps it; a batch's count names only the kind of person who pressed it.
- replaced: The step panel said The owner for a person's pause and a cell let on past its limit, none for a let-on; wait said the owner for a pause with no reason; was on main; the owner changed it, because a session's or the architect's act read as the owner's, so the reader waited for the owner.
- rejected: an agent proposed naming individuals for batches paused by one kind of actor; the architect rejected it for the owner, because one batch can include several people and the count only needs their kind.
