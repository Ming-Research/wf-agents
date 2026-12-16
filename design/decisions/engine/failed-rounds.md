# Failed rounds

How the engine tells why a round failed, and what it does about each kind of failure.

### decision a-failure-is-handled-by-its-kind
A failed round is handled by its kind, and sent back only if it could not be read: some kinds are tried again, one the host causes is waited out, some make every work wait, the rest pause the work.
- replaced: Counting a failed round as a return sent back was on main; the owner changed it, because every error of the agents' command line, not only the usage limit, should be handled correctly and shown.
- rejected: an agent proposed one way for every failure, trying the round twice and then pausing its work for the owner; the owner rejected it, because when a limit is spent or the network is lost, every work would then use up its tries and ask the owner on its own.

### decision a-shared-cause-is-one-wait
A cause outside all works holds the agents' rounds in one wait, a usage limit only those of its account; an agent's rounds, over eight in a row or of unknown cost in a flow that ends, pause the work.
- replaced: A usage limit holding the agents' rounds of every work, as every other shared cause does, was on main; the owner changed it, because an item pinned to an account waits for that account alone and the works of other accounts go on.
- replaced: Each work trying its failed round again on its own, less and less often, and pausing at the ninth failure in a row, was on main; the owner changed it, because each try put the round's whole message into its session once more, a dozen copies for two works in an hour's outage.
- rejected: an agent proposed trying no round once the agents' program could not run, until the owner pressed a button to go on; the owner rejected it, because the engine can find out by itself that the outside works again, and every work then goes on without anyone pressing anything.
- replaced: A round of an engine cell that met the host out of reach counting toward the limit of nine for a cause outside all works was on main; the owner changed it, because the round spends nothing and the work should go on by itself once the network is back.

### decision the-engine-checks-the-outside-itself
While the agents' wait lasts, the engine checks the outside under the account whose limit holds the rounds, with no round, half a minute after the round that met it, then doubling up to five minutes.
- replaced: Checking under the account in use, whichever account's limit held the rounds, was on main; the owner changed it, because the limit that holds a pinned item's rounds is its account's, which a check under another account says nothing of.
- replaced: Starting the agents' command line again and again while the network was down was on main; the owner changed it, because each try wrote the round's whole input into its session again, 27 copies in one outage.
- rejected: an agent proposed trying a round again every half minute, or less and less often up to every half hour; the owner rejected it, because every try writes the round's whole message into its session again, three tries making three copies, whether signed out or out of usage.
- rejected: an agent proposed checking only the sign-in, with the program's own command for it; the owner rejected it, because the sign-in is not all that fails: the service may go down, and the network may be lost.
- rejected: an agent proposed trying a service's error again after half a minute, then twice as long each time, pausing after two tries; the owner rejected it, because an overload should be tried again soon, then less and less often, never more than five minutes apart.

### decision the-first-retry-counts-as-a-service-wait
The work page names the first retry holding other rounds, and saved time counts those waits with the service or network cause that led to the retry.
- rejected: an agent proposed a separate saved category for the first retry; the architect rejected it for the owner, because the time bar and totals can show the whole wait with the existing categories and the work line can name the current retry.

### decision a-never-ending-works-run-the-guard-stops-twice-is-abandoned
A run whose round the run guard stops twice pauses its work, but in a work whose flow never ends it is abandoned, unconsumed, until two runs of its cell in a row were.
- replaced: Pausing every work whose round the guard stopped twice was on main; the owner changed it, because it stopped 6 of 19,435 rounds, 4 grown by a large message and 2 just over a line, and a stopped architect stops the project (data: `research/guard-growth-explained-by-message-measured.md`).

### decision a-failure-of-the-connection-is-told-by-its-shape-and-held
The engine tells a connection failure by the shape of what git, gh and curl say where the host gave no answer, and holds the act, asking again after a wait, where it is reached; no pause counts it.
- replaced: Telling a failure of the connection only by a list of its words was on main; the owner changed it, because four failures (too slow, a connection cut early, a handshake that timed out, a reset) paused works for the owner, and each new wording would pause one again.
- replaced: A failure of the connection that no act told, counted as one in passing and pausing the work at the ninth in a row, was on main; the owner changed it, because the owner may be away, and the work should go on by itself once the network is back.

### decision a-provider-safety-refusal-pauses-the-work
A provider safety refusal pauses the work as any failed round that trying again cannot mend, and its line begins a new session as the round is recorded; nothing holds the work beside the pause.
- replaced: A provider safety refusal holding the work through reopen, with no pin, new session or let-on and cancellation only by the owner or overseer for a recorded reason, was on main; the owner changed it, because one wrong refusal should not stop a work for good.
- rejected: an agent proposed trying the round again once at once in a new session and pausing only at the second refusal; the owner rejected it, because every refusal should be seen and the same content should not be sent again automatically.
