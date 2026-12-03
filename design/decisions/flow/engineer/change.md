# The change

How the plan is built (I1), and how the change is reviewed and tested before the merge (T1 to T4).

### decision the-change-is-reviewed-in-three
In every work, three cells on one line review the change, T1 the code, T2 the tests and evidence, T3 against the design tree; each numbers its questions and answers each by its number.
- replaced: One code review asking its questions in one paragraph was on main; the owner changed it, because mixed together they are done badly: forks of one such review left five of its questions unanswered, with no trace.
- rejected: an agent proposed giving the one review's questions as a numbered list, or as twelve questions in four kinds with the least important merged; the owner rejected it, because mixed in one review they are done badly, however they are listed.
- replaced: A review that wrote all its points at once, and nothing where nothing was wrong, was on main; the owner changed it, because a question went unanswered with no trace, one in a long sentence passed with one yes, and one never checked passed on the engineer's word.
- rejected: the owner proposed no review after the implementation, to get a first running version going; the owner rejected it, because the review after the implementation is the design tree's most critical step, and the flow serves real work, so it cannot be half made.

### decision the-reviews-take-the-head-and-the-head-runs-the-check
The reviews of the change take `head`, the work's head, as part of the change they watch, and read the diff from main to it; the head, not what a block names, runs the check before the merge.
- replaced: Agents naming commits in blocks, with the check matching the head against any block that named it, was on main; the owner changed it, because what matters is that what merges was reviewed: the review reviews the branch's head, and the head reviewed is the one merged.
- rejected: an agent proposed counting only the blocks marked as naming the head, `code` and `tests`; the owner rejected it, because reviewing the branch's head is enough, and the marks made the design complex and full of holes.

### decision no-list-of-the-codes-own-decisions
A choice the code needs that the plan does not make goes to the plan's writer in `plan_doubts` and into the plan; the implementation hands in no list of such decisions beside the plan.
- replaced: The implementation handing in a `decisions` block of what the code decided beyond the plan, and the code review judging it, was on main; the owner changed it, because when the plan and what was done differ, the plan should be put right, not a list of departures hung beside it.
