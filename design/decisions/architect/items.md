# The architect's items

How the architect arranges the items: the tree they make, their dependencies, their size and how they are joined, what becomes an item, how one is written and which starts first.

### decision an-architect-inserts-text-at-a-line-of-the-current-version
An architect can insert after a numbered line of a writable block in a batch that is refused if the version is stale, its text unreadable or the line missing.
- rejected: an agent proposed accepting a version check with a full replacement; the architect rejected it for the owner, because it would still require copying long backgrounds and could alter unrelated text.

### decision a-parent-delivers-one-thing
From the top down, items are related by dependency, never by class: a parent waits for its children and delivers one thing; more than `items.children_warn` open side by side are wrongly arranged.
- rejected: an agent proposed parents that name a class of work, such as a part of the code; the owner rejected it, because a parent waits for its children, so it must deliver one thing of its own.
- replaced: Gathering more than ten parallel dependencies of an item under intermediate items was on main; the owner changed it, because what matters is that items are arranged sensibly in layers of deliver items, not crammed together, and more than ten only shows that something is wrong.

### decision the-first-layer-is-the-projects-own-purposes
A deliver item directly under a project's root is a purpose of the project itself that serves no other item; what serves another stands under it, and a wide purpose with its parts below is one thing.
- rejected: an agent proposed splitting two wide purposes as classes of things and lifting four items that serve one of them to the first layer; the owner rejected it, because the first layer is the original root: nothing else depends on it, it is the whole, and the four serve that purpose.

### decision works-changing-the-same-code-do-not-depend-on-each-other
Two works changing the same code do not depend on each other for it.
- rejected: an agent proposed that, of two works changing the same code, the one that fewer items wait for depend on the other; the owner rejected it, because whether one depends on another is a matter of logic, not of code.
- replaced: Two works touching the same code being no dependency, only a reason for the architect not to let them on side by side, was on main; the owner changed it, because works no longer wait to be let on, so what must not run beside another is said by what it depends on.
- replaced: Of two works changing the same code, the later depending on the earlier was on main; the owner changed it, because a dependency is of logic between two things to be done, and has nothing to do with the code they change.

### decision a-result-used-by-steps-is-tried-by-a-work-item-under-it
Where a person uses an item's result by several steps, a work item under it, depending on its other parts, tries them end to end, and its background lists the steps.
- rejected: an agent proposed trying only the results the owner asks for by name; the architect rejected it for the owner, because what the architect arranges on its own would still be delivered unchecked.

### decision every-merge-is-an-item
Every piece of work that ends in a merge or in a conclusion is an item and waits nowhere else, and work seen outside the items, such as an open pull request, is given an item that continues it.
- rejected: an agent proposed saying that pull requests the owner and the assistant work on by hand do not count as work outside the items; the owner rejected it, because that will not keep happening, and the architect can say so when it comes across one.

### decision work-is-joined-into-few-items
Work is joined into as few items as it can be, and size bounds a work neither way: a change stands alone only where it cannot wait, and an item the owner asked for keeps the owner's scope.
- replaced: A work of at most one engineer's day, small being no reason to join and the architect splitting what was too large, was on main; the owner changed it, because every work costs the whole flow whatever its size, and its engineer asks how to split one too large.
- replaced: An engineer asking to split any solution too large for one work was on main; the owner changed it, because items and their splitting are the architect's, and the engineer has something to ask only where a work grows far past what was expected.
- rejected: an agent proposed that the architect split a work whose parts can go on side by side; the owner rejected it, because parts that can go on together need no split, and a split-off commit of 800 lines is slower.

### decision observations-are-an-inbox-emptied-at-every-wake
Each wake the architect sorts observations: repeats follow their first, work states go, ones told to another architect go into the item they name, the rest into their topic's work item.
- replaced: Dealing with the five oldest observations at each wake, and keeping only what other work would not meet, was on main; the owner changed it, because 65% of wf-agents' observations and 79% of Whitefoot's had never been handled (data: `research/observation-triage/summary.md`).
- rejected: an agent proposed making items only of the policy's first class, faults seen and what the owner asks; the owner rejected it, because the policy orders the items and does not decide which exist.
- rejected: an agent proposed ignoring untidy code, guesses at speed and faults only inferred; the owner rejected it, because untidiness is a debt that causes faults as it piles up, and a guess at speed may be a real fault.
- replaced: Only an item of its own project taking an observation in, one for another project being deleted, was on main; the architect changed it for the owner, because the observation then shows what took it up and its outcome, and returns to the open list if that item is cancelled.
- rejected: an agent proposed naming the taking item when the observation is deleted; the architect rejected it for the owner, because it is a new kind of record, and the observation would not return if that item were cancelled, so the problem might be lost.

### decision a-step-outside-the-engine-is-an-item
A step no work of the engine can do is an item on the flow `outside`, which the overseer does and hands to the owner only where it cannot; it is never left in another item's talk.
- replaced: Writing such a step in the item it follows, for the owner, was on main; the owner changed it, because a step written so was done by no one, and the owner's count of what waits did not see it.
- rejected: an agent proposed a flow with no cell for the step; the owner rejected it, because the compiler and the walk both refuse a flow with no cell, and it would need a new kind of ending and a new table.
- rejected: an agent proposed a block that people write as the precondition of the step from the start; the owner rejected it, because the step would then count as the owner's the moment it is added.

### decision a-layer-is-put-in-order-whole-by-a-list-naming-each-item
A layer, what an item depends on that has not ended, is put in order whole by a list naming each of them once, refused where one is left out or not of it; one item can still be moved alone.
- rejected: an agent proposed taking away the move of one item; the architect rejected it for the owner, because one way would check the whole layer each time, but even one item would need a look at the layer and a list of it, and the command, rules and tests would change.

### decision the-view-of-a-layer-gives-flow-and-level-not-class
The view of a layer gives each item its flow, its level and how it stands, and no class of the architect's policy, which the engine does not know.
- rejected: an agent proposed giving each item's tags as its class; the architect rejected it for the owner, because a tag is not made for the policy's classes and most items have none, so the view would often show nothing.
- rejected: an agent proposed a field for the policy's class, written by the architect and shown in the view; the architect rejected it for the owner, because it is new stored data and a new write to keep the same as the architect's notes, a large change that is hard to take back.
