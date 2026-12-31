# Items

What an item is, how items relate to one another, and what of an item can change after it is added.

### decision items-relate-only-by-dependency
Items relate to one another only by what each depends on, a graph with no cycle: a change that would close a cycle is refused, naming its path.
- rejected: an agent proposed two kinds of relation, a parent owning its children and one item waiting on another; the owner rejected it, because an item owns nothing: it only depends on others, and their relations are a directed graph with no cycle.

### decision an-items-kind-is-its-flow
An item's flow defines its kind, and the single cell of `deliver` waits until all dependencies have merged, completed without changes, or been cancelled.
- rejected: an agent proposed keeping the engine without kinds and telling a deliverable item apart on the page alone, by a rule that guesses it from the open items under it; the owner rejected it, because each kind of item has its own flow, with its state like any other item's.

### decision an-item-needs-a-parent
An act that newly leaves an item with no parent of its own project, or an unended one with none unended, is refused unless its flow names a root role, as `--root` requires.
- replaced: Adding a new root with `--root` on any flow with no agent's cell, as `deliver`, was on main; the owner changed it, because each project's architect is the work of the project's root item, and the deliver items that were its roots stand under that root.
- rejected: the owner proposed leaving the items on the flow that only delivers out of the check of a change; the owner rejected it, because a new root is named only with the owner, and a nested deliver item left at a root by a change would be one no one named.
- replaced: An item of any project counted as a parent, in the line of `wait` that names the items at a root, was on main; the owner changed it, because a project's own page draws an item that only items of other projects depend on at a root, and nothing stopped such roots or named them.

### decision a-project-has-one-root
A project has one root, its architect's, even after a work ends, which orders and keeps every item, and at most one item on a batch flow not cancelled, which stands under it like any other.
- replaced: A batch item at a root of its own beside the architect's was on main; the owner changed it, because every rule by which items open, close and hold then needed a second case for it.
- replaced: The architect's root as the only permanent work of a project was on main; the owner changed it, because checking and mending batches needs one of its own without the architect's authority.
- replaced: A project with several items on flows that say `root = true` was on main; the owner changed it, because every item must hang, directly or indirectly, under the project's architect.

### decision a-cancel-meeting-a-merge-under-way-is-refused
The engine refuses a cancel during an ending round or unanswered merge request, and a reservation protects the batch and every member together until the push is settled.
- rejected: an agent proposed taking the cancel and keeping the last cell's round until it ends; the owner rejected it, because the walk would need an exception for the last cell, a failed round would pause the work, and whoever cancelled learns the result only when the round ends.
- rejected: an agent proposed taking a cancel while the merge request has no answer and letting the merge round, once it has read GitHub, end the work as merged or as cancelled; the owner rejected it, because the work would hold a cancel pending whose end another cell decides, a new mechanism.
- rejected: an agent proposed taking a cancel while a merge round only waits for the other works of its lot, by a record of that wait; the owner rejected it, because it adds a record, changes a rule the owner set, needs one more guarantee between cancel and push, and makes the work larger.

### decision a-merge-outside-the-engine-is-taken-only-for-a-merged-pull-request-and-while-no-round-of-the-work-is-under-way
A work is ended as merged outside the engine only where the host says its pull request merged into main, and while no round of a cell that ends it is under way and it has not ended.
- replaced: Refusing it whenever the last cell had a run not abandoned was on main; the owner changed it, because that is wider than a merge under way: a work whose merge failed and waits for the owner could not be ended as merged outside the engine.
- rejected: an agent proposed holding the request and asking GitHub again by itself for a few minutes; the owner rejected it, because the retries cannot be seen on the chart, the command may be cut by the command line's time limit, and it is a second way beside the engine's recorded waits.

### decision who-can-set-an-items-account-pin-and-merge-hold
The CLI pins accounts and sets merge holds; while answering is on, the project's architect sets merge holds and lifts its own: by a change before the first merge check, or by answering after it.
- replaced: The architect pinning accounts was on main; the owner changed it, because project policy decides the order of work, not which account the owner's usage is spent on, and a pin kept a work on its account after the owner switched accounts.
- rejected: an agent proposed a control on the item's card to set and clear the account and the hold; the owner rejected it, because it costs a new control and a list of accounts on the card for something used only now and then.
