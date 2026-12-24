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

### decision a-left-accounts-limit-holds-others-only-before-the-owners-take
A left account's limit holds unpinned works only if met before the owner took the account in use, at most until that one is checked; else only its own round runs again.
- replaced: A left account's usage limit, met by a round begun under it, holding every work until the account taken was checked was on main; the architect changed it for the owner, because a late limit of the account left says nothing of the account in use.

### decision the-engine-checks-the-outside-itself
While the agents' wait lasts, the engine checks the outside under the account whose limit holds the rounds, with no round, half a minute after the round that met it, then doubling up to five minutes.
- replaced: Checking under the account in use, whichever account's limit held the rounds, was on main; the owner changed it, because the limit that holds a pinned item's rounds is its account's, which a check under another account says nothing of.
- replaced: Starting the agents' command line again and again while the network was down was on main; the owner changed it, because each try wrote the round's whole input into its session again, 27 copies in one outage.
- rejected: an agent proposed trying a round again every half minute, or less and less often up to every half hour; the owner rejected it, because every try writes the round's whole message into its session again, three tries making three copies, whether signed out or out of usage.
- rejected: an agent proposed checking only the sign-in, with the program's own command for it; the owner rejected it, because the sign-in is not all that fails: the service may go down, and the network may be lost.
- rejected: an agent proposed trying a service's error again after half a minute, then twice as long each time, pausing after two tries; the owner rejected it, because an overload should be tried again soon, then less and less often, never more than five minutes apart.

### decision a-failure-of-the-connection-is-told-by-its-shape-and-held
The engine tells a connection failure by the shape of what git, gh and curl say with no answer from the host, and holds the act, save an early run's, asking again where reached; no pause counts it.
- replaced: Telling a failure of the connection only by a list of its words was on main; the owner changed it, because four failures (too slow, a connection cut early, a handshake that timed out, a reset) paused works for the owner, and each new wording would pause one again.
- replaced: A failure of the connection that no act told, counted as one in passing and pausing the work at the ninth in a row, was on main; the owner changed it, because the owner may be away, and the work should go on by itself once the network is back.

### decision a-provider-safety-refusal-pauses-the-work
A provider safety refusal pauses the work as any failed round that trying again cannot mend, and its line begins a new session as the round is recorded; only the owner or the overseer lets it on.
- replaced: A provider safety refusal holding the work through reopen, with no pin, new session or let-on and cancellation only by the owner or overseer for a recorded reason, was on main; the owner changed it, because one wrong refusal should not stop a work for good.
- rejected: an agent proposed trying the round again once at once in a new session and pausing only at the second refusal; the owner rejected it, because every refusal should be seen and the same content should not be sent again automatically.

### decision a-round-never-changes-its-model
The engine turns off `claude`'s own switches to another model, for a flagged request and for a model the account is refused: the request ends as an error, and the round fails by its kind.
- replaced: The program's default, which goes on with an older model by itself, was on main; the owner changed it, because a round that changes to an older model halfway may not be noticed, and a plain error is better.

### decision a-missing-runner-holds-what-asks-for-it
A `run_tests` call or a check before a merge that needs a runner this installation lacks is held as one no runner takes, and is asked again after a wait.
- replaced: `run_tests` giving the cell the words that nothing was run was on main; the owner changed it, because the cell can neither install a runner nor mend it in code, so its round was spent for nothing.
- replaced: The check before a merge handing a missing runner to the owner was on main; the owner changed it, because one cause should be handled one way, and the held work shows why it waits.
- rejected: an agent proposed stopping the work to wait for the owner's answer; the owner rejected it, because `run_tests` would need a new way to stop a work and wait for the owner.
- rejected: an agent proposed that the hold keep a text naming the runner that is missing, and the page show it; the owner rejected it, because the record stays as it is, and the owner can look up which runner is missing.
