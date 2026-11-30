# Scheduling

What lets works go on and what holds them back: each work's own pause, the pause of every work, the slots their agents' rounds take, and the turn of a project to check and merge.

### decision a-work-is-added-paused
An item and its one work are added in one transaction, with the work paused, and the work starts nothing until the owner lets it go on.
- replaced: A work that started by itself once its item was added, within the free slots, was on main; the owner changed it, because starting by itself is a defect: starting and pausing stay manual, so that an urgent work can be put first.
- rejected: an agent proposed starting an item as it is added when whoever adds it says so; the owner rejected it, because a work that starts by itself is a defect.

### decision slots-in-the-scheduler
The engine starts an agent's round only when a slot is free, and otherwise the work's walk says that the work waits for a slot; what carries out the rounds sets no limit of its own.
- replaced: Each step of a work counting the free slots by itself was on main; the owner changed it, because two steps that count at the same time see the same free slot, and either use more than the slots or hold each other back.

### decision one-work-checks-and-merges-at-a-time
The works of a project take turns at the cells that say they take it: a work holds the turn from its round of one while its walk stays at them, and the next is the work that came to want it first.
- replaced: A turn kept in the acts' memory, in the order the checks began to wait, let go fifteen minutes after a check that passed, was on main; the owner changed it, because its wait was drawn as the check running, was lost when the engine restarted, and was out of the flow's sight.
- rejected: an agent proposed two records beside that memory, one as a check began to wait and one as its turn came; the owner rejected it, because the wait would stay outside the flow and be lost at a restart, the records saying again what the memory holds.
- rejected: an agent proposed bringing each branch that is behind main up to date with it and checking it again, with the works side by side; the owner rejected it, because one pull request was brought up to date with main four times in an hour while main broke twice.
