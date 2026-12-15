# The change

How the plan is built (I1), and how the change is reviewed and tested before the merge (T1 to T4).

### decision the-change-is-reviewed-in-three
In every work, three cells on one line review the change, T1 the code, T2 the tests and evidence, T3 against the design tree; each numbers its questions and answers each by its number.
- replaced: One code review asking its questions in one paragraph was on main; the owner changed it, because mixed together they are done badly: forks of one such review left five of its questions unanswered, with no trace.
- rejected: an agent proposed giving the one review's questions as a numbered list, or as twelve questions in four kinds with the least important merged; the owner rejected it, because mixed in one review they are done badly, however they are listed.
- replaced: A review that wrote all its points at once, and nothing where nothing was wrong, was on main; the owner changed it, because a question went unanswered with no trace, one in a long sentence passed with one yes, and one never checked passed on the engineer's word.
- rejected: the owner proposed no review after the implementation, to get a first running version going; the owner rejected it, because the review after the implementation is the design tree's most critical step, and the flow serves real work, so it cannot be half made.

### decision the-reviews-take-the-head-and-the-head-runs-the-check
The reviews take `head` as part of the change they watch and read its whole change by the command each version comes with, from the main the engine read; the head runs the check before the merge.
- replaced: The reviews reading the diff from main to the head, main being the branch in their own worktree, was on main; the architect changed it for the owner, because that branch can be far behind the engine's main, so a review reads main's own changes.
- replaced: Agents naming commits in blocks, with the check matching the head against any block that named it, was on main; the owner changed it, because what matters is that what merges was reviewed: the review reviews the branch's head, and the head reviewed is the one merged.
- rejected: an agent proposed counting only the blocks marked as naming the head, `code` and `tests`; the owner rejected it, because reviewing the branch's head is enough, and the marks made the design complex and full of holes.

### decision adversarial-testing-follows-the-projects-own-rule
T2 judges whether a change needs adversarial testing by the project's design tree principle `adversarial-testing` where it has one, and by a general list in its own task where it has none.
- rejected: an agent proposed an optional text setting in the project's declaration, which the engine writes into T2's message where it has a value; the owner rejected it, because it adds a new engine rule, an optional setting, where a project's design tree already holds its own rules.
- rejected: an agent proposed a required text setting in the project's declaration, which names its threshold or says it has none; the owner rejected it, because a project that leaves it out is refused, while a project that writes none should be judged by the general list.

### decision independent-testing-can-use-recorded-results
Independent testing runs its own tests and reproductions but can verify other deterministic tests from complete records of identical runs in the same work.
- replaced: Running every new test again in independent testing was on main; the owner changed it, because an independent check of the test and its outcome can use the original run when the commit, test, command, inputs and environment match.

### decision no-list-of-the-codes-own-decisions
A choice the code needs that the plan does not make goes to the plan's writer in `plan_doubts` and into the plan; the implementation hands in no list of such decisions beside the plan.
- replaced: The implementation handing in a `decisions` block of what the code decided beyond the plan, and the code review judging it, was on main; the owner changed it, because when the plan and what was done differ, the plan should be put right, not a list of departures hung beside it.
