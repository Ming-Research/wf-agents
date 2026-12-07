# Failed rounds

How the engine tells why a round failed, and what it does about each kind of failure.

### decision a-failure-is-handled-by-its-kind
A failed round is handled by its kind, and sent back only if it could not be read: some kinds are tried again, one the host causes is waited out, some make every work wait, the rest pause the work.
- replaced: Counting a failed round as a return sent back was on main; the owner changed it, because every error of the agents' command line, not only the usage limit, should be handled correctly and shown.
- rejected: an agent proposed one way for every failure, trying the round twice and then pausing its work for the owner; the owner rejected it, because when a limit is spent or the network is lost, every work would then use up its tries and ask the owner on its own.

### decision a-shared-cause-is-one-wait
When a round fails for a cause outside all works and the same for all, the agents' rounds of every work are held in one wait, and none is paused for it unless its cost is not known and its flow ends.
- replaced: Each work trying its failed round again on its own, less and less often, and pausing at the ninth failure in a row, was on main; the owner changed it, because each try put the round's whole message into its session once more, a dozen copies for two works in an hour's outage.
- rejected: an agent proposed trying no round once the agents' program could not run, until the owner pressed a button to go on; the owner rejected it, because the engine can find out by itself that the outside works again, and every work then goes on without anyone pressing anything.

### decision the-engine-checks-the-outside-itself
While the agents' wait lasts, the engine checks the outside under the account in use, with no round, half a minute after the round that met it, then twice as long each time, up to five minutes.
- replaced: Starting the agents' command line again and again while the network was down was on main; the owner changed it, because each try wrote the round's whole input into its session again, 27 copies in one outage.
- rejected: an agent proposed trying a round again every half minute, or less and less often up to every half hour; the owner rejected it, because every try writes the round's whole message into its session again, three tries making three copies, whether signed out or out of usage.
- rejected: an agent proposed checking only the sign-in, with the program's own command for it; the owner rejected it, because the sign-in is not all that fails: the service may go down, and the network may be lost.
- rejected: an agent proposed trying a service's error again after half a minute, then twice as long each time, pausing after two tries; the owner rejected it, because an overload should be tried again soon, then less and less often, never more than five minutes apart.

### decision a-never-ending-works-run-the-guard-stops-twice-is-abandoned
A run whose round the run guard stops twice pauses its work, but in a work whose flow never ends it is abandoned, unconsumed, until two runs of its cell in a row were.
- replaced: Pausing every work whose round the guard stopped twice was on main; the owner changed it, because it stopped 6 of 19,435 rounds, 4 grown by a large message and 2 just over a line, and a stopped architect stops the project (data: `research/guard-growth-explained-by-message-measured.md`).
