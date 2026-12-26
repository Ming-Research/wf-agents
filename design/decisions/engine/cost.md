# What rounds cost

How the engine judges what rounds, tool calls and works take, the size of a tool call's result included, where what went past its line is given, how it tells that a round or a fork missed its cache, and which miss pauses a work.

### decision a-line-comes-from-the-history-of-its-kind
Every threshold line a round, an act or a tool call is judged by is drawn from the history of its kind on the flow, past what is left once its top one in twenty is set aside; too few values, none.
- replaced: The number of values a history needs before it gives a line, set in the installation, was on main; the owner changed it, because it is the same on every machine.
- replaced: A line drawn past the largest value of its history, by as much as that is past the median, was on main; the owner changed it, because one extreme round lifted it past all the rest: on the recorded rounds it caught none (data: `research/line-past-extremes-measured.md`).
- rejected: an agent proposed fixed limits on a round, a work and a day, and a session's limit lowered by hand; the owner rejected it, because a number set by hand that pins one point is not a good way.
- rejected: an agent proposed three fixed limits on what is sent to an agent, on one input, on a round's own content and on a whole message; the owner rejected it, because a fixed threshold misses small faults and flags large sends that are sound.
- rejected: an agent proposed the 99th percentile alone as the line; the owner rejected it, because a history of under a hundred values makes it the largest value, which one extreme value lifts (data: `research/line-past-extremes-measured.md`).
- rejected: an agent proposed the third quartile plus three times the range between the quartiles as the line; the owner rejected it, because about 6% of the rows of runs asking for calls would stop, and where most values are one the range is none (data: `research/line-past-extremes-measured.md`).

### decision a-tests-stop-is-the-line-of-the-slowest-test-of-each-check
The longest a test may run in the project's CI is the line of the history of the merged checks' slowest passed tests, one value to a check, and not of every test's time together.
- replaced: A line drawn from the times of every test of the latest merged checks together, past the largest value by as much as that is past the median, was on main; the owner changed it, because it left two ways of drawing a line side by side, and one extreme test still lifted it.

### decision no-round-is-stopped-for-its-context
No agent's round is stopped for how large its prompt is, how much its context grows, what it costs or how long it takes; its program's compaction and its work's budget bound it.
- replaced: Stopping a round whose first prompt jumped past two lines was on main; the owner changed it, because no fault was found in the 22 it stopped, the call it judged was already paid for, and a new session read the files again (data: `research/guard-jump-caught-no-fault-measured.md`).
- replaced: Stopping a round whose context grew past three lines at once was on main; the owner changed it, because no round it stopped was found to run away, and each stop threw away what the round had read (data: `research/guard-growth-caught-no-runaway-measured.md`).
- rejected: an agent proposed stopping such growth only where the round also makes the same tool calls again; the owner rejected it, because that has not been seen to happen (data: `research/guard-growth-caught-no-runaway-measured.md`).
- replaced: Stopping a round whose context grew past two lines was on main; the owner changed it, because it stopped rounds that were large because their message was, and the lines come mostly from small messages (data: `research/guard-growth-explained-by-message-measured.md`).
- rejected: an agent proposed cutting off a long round at a threshold line and handing its session over to a new one in the same cell; the owner rejected it, because how an agent uses its own tools is not the system's efficiency, and the system's efficiency is what needs fixing.

### decision a-rounds-history-is-worked-out-once-as-it-ends
The driver works out what each round adds to the lines' histories, the work's spend and its line's sessions once, as the round comes back, and keeps it while the work is held whole.
- replaced: Working out every round of a work again after each step of it was on main; the owner changed it, because a work that never ends would read its whole history at every step, which grew faster than the square of its rounds (data: `research/round-history-kept-measured.md`).
- replaced: Reading a work's sessions, the rounds its lines try again and its rounds' misses by going through every round at each step was on main; the owner changed it, because no path the engine takes at every step may read a work's whole history.

### decision only-its-budget-or-an-unknown-cost-pauses-a-work-for-its-spending
A work is paused for its spending only where it is over its budget or a cost of it is not known; what the flow's other works spent or took pauses none.
- replaced: Pausing a work whose spend or time went past the line of its flow's other works was on main; the owner changed it, because it paused 13 works, most about 1% past, and each was let go on, while the budget stands (data: `research/work-line-and-unlike-usage-measured.md`).

### decision tokens-not-counted-are-marked-apart-from-a-cost-not-known
A round whose tokens are not all known is marked apart from a cost not known: the mark pauses nothing and teaches no price, and its tokens are shown as at least so many.
- rejected: an agent proposed keeping the one mark; the architect rejected it for the owner, because it would pause a work and ask over a cost that is known, and one mark would mean two things.

### decision a-work-that-never-ends-is-held-to-no-budget
A work whose flow never ends waits for none of its spend or time; its root card shows its last 24 hours' spend in place of its age, in the warning colour past its own days' line, from day 20 on.
- replaced: Holding every work to the installation's budget, and to its spend and time since a let-on past the flow's other works' lines, was on main; the owner changed it, because an item over its budget stops alone, while the architect stopped stops the whole project.
- rejected: an agent proposed a budget per day that paused the architect until the day turned and let it on by itself at the turn; the owner rejected it, because a warning, or the spend shown where it is seen at once, is enough.
- rejected: an agent proposed a rate limit past a day's line that spaced the architect's rounds instead of pausing it; the owner rejected it, because a warning, or the spend shown where it is seen at once, is enough.

### decision a-miss-nothing-expects-pauses-its-work
A round that ends after a miss that is wf-agents' fault or of unknown cause, however it ends, pauses its work as it ends, saying the tokens it read of those its session held.
- replaced: Telling a miss and its cause and pausing nothing was on main; the owner changed it, because a miss writes the whole session into the cache again at a high cost, the work runs on, and the owner sees it only afterwards.

### decision a-cost-not-reported-is-priced-from-reports-or-not-known
A program that reports no cost has its calls priced at its table's API prices, long prompts at its long rates, subscriptions' too; another's unreported call from its reports, else not known.
- replaced: Pricing such a call from a table of each model's list prices, by the model's name, and a model the table did not name at the dearest on it, was on main; the owner changed it, because models are upgraded and a table falls behind.
- rejected: an agent proposed adding the new models to the table; the owner rejected it, because the table would fall behind again.
- rejected: an agent proposed a table of OpenAI's prices by model name in Codex's crate; the owner rejected it, because that is the table this decision replaced: models are upgraded, it falls behind, and a new model it does not name is not known.
- rejected: an agent proposed keeping a Codex call's cost as not known, pausing no work for a program that never reports one; the owner rejected it, because a work's budget and the dollars of the System view would then not hold for Codex, leaving only tokens.
- rejected: an agent proposed counting a subscription account's spend in OpenAI's credits; the owner rejected it, because a second unit needs its own budget, System view and price settings, and the spends of the two kinds of account cannot be added.
- rejected: an agent proposed counting no spend for a subscription account and showing only its usage windows; the owner rejected it, because its works would have no spend limit, and a work's budget and the System view's dollars would not hold for it.
- replaced: Pricing every Codex call at one rate, whatever its prompt, was on main; the architect changed it for the owner, because above 272,000 input tokens gpt-6 models bill input twice and output one and a half times, so work spend read low.

### decision fork-prices-use-compensated-report-sums
Fork estimates fit prices from compensated sums of eligible reports per work, program and model, keeping the unknown flag when the reports give no fit.
- replaced: Replaying the reports in round-key order followed by pings was on main; the architect changed it for the owner, because each missing price read a growing history, and the recorded comparison supported accepting differences at numerical boundaries (data: `research/fork-price-sums.md`).

### decision a-fork-uses-the-price-reports-at-its-recorded-start
Completion, retry and recovery use the price reports available when the engine first recorded the fork's start.
- replaced: Using the reports at request time for completion and at restart for recovery was on main; the architect changed it for the owner, because later reports can change the charge and the recorded beginning supplies one cutoff (data: `research/fork-price-sums.md`).
- rejected: an agent proposed keeping the request's position when recording the start; the architect rejected it for the owner, because the recorded start gives both paths the same cutoff without adding a field or interpreting older starts that lack it.

### decision an-act-round-that-waits-for-no-ci-run-is-stopped-at-the-line-of-its-cells-history
An engine act's round waiting for no CI run is stopped, failing, at its cell's line plus one per earlier failure of its run, its waits for its lot and the repository left out; the check has none.
- replaced: Stopping every try of a run at the same line was on main; the owner changed it, because a cell that really gets slower is stopped on every try and a stopped round is no history, so its line never rose and the work waited for the owner.
- rejected: an agent proposed doubling the limit with each failure in passing; the owner rejected it, because a round really stuck would keep a cancel refused for hours before the work pauses: 511 times the line.
- rejected: an agent proposed no limit on an engine act's round, only showing on the page how long it has run; the owner rejected it, because a round stuck waiting for the project's repository lock keeps a cancel refused for good, and only the owner reading the page would mend it.

### decision a-fork-is-paid-by-the-work-that-asks-it
A fork one work asks of another's round counts in the asking work's spend and budget, not the forked work's; a fork no work asked for counts in the forked work's.
- replaced: Counting every fork on the work forked was on main; the architect changed it for the owner, because study works showed less than they spent and another work could pass its budget by their forks.
- rejected: an agent proposed leaving the count on the forked work and only listing on the asking work's page what it asked for; the architect rejected it for the owner, because the forked work could still be paused for another work's forks.

### decision the-architect-is-told-only-of-agents-rounds-past-their-lines
The architect is told of an agent's round past its line, not of a round of an engine act, which the page and `look` still mark.
- replaced: Telling the architect of engine acts' rounds past their lines too was on main; the architect changed it for the owner, because they mostly wait for CI, which says nothing of an item's scope.
