# Who acts

Who makes each act on an item or a work, how a request names them, and how the engine keeps it.

### decision who-did-an-act-is-kept-with-it
Each thing a person does to an item or a work is kept with who did it, the owner or a session by its name; what was kept before who did it was kept reads as not known, never as the owner's.
- replaced: Keeping only whether a person or the outside did a thing, every act of a person read as the owner's, was on main; the owner changed it, because the owner could not tell what they decided from what a session decided for them, so reading the record afterwards checked nothing.

### decision a-request-names-who-makes-it
A request that changes an item or a work names who makes it: the page the owner, the command line the session in `WF_AGENTS_SESSION`; one that names nobody is refused, saying how to name one.
- rejected: an agent proposed a `--as NAME` on every command that changes something; the owner rejected it, because every command would be longer, a session that left it out or wrote it wrongly would learn only when refused, and the rules would remind it for ever.
- rejected: an agent proposed taking both `--as` and the environment variable; the owner rejected it, because one thing would have two ways, which drift apart later and go against solving within the design first.
