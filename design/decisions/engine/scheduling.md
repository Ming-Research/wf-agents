# Scheduling

What lets works go on and what holds them back: each work's own pause, which Pause all and the engine's pause at start write for many works together, the slots of its project their agents' rounds take, and the turn of a project to check and merge.

### decision a-work-is-added-paused
An item and its one work are added in one transaction, with the work paused, and the work starts nothing until the owner lets it go on.
- replaced: A work that started by itself once its item was added, within the free slots, was on main; the owner changed it, because starting by itself is a defect: starting and pausing stay manual, so that an urgent work can be put first.
- rejected: an agent proposed starting an item as it is added when whoever adds it says so; the owner rejected it, because a work that starts by itself is a defect.

### decision pause-all-is-a-pause-of-each-work
Pause all and the usual pause at start each use one batch, but Pause all and a normal stop first let queued works check and merge until they need an agent or a person.
- replaced: Stopping the queue between a check and its merge and leaving the turn with a work paused in a batch was on main; the owner changed it, because letting another work on alone left it waiting indefinitely for a work still paused.
- replaced: A pause of every work kept as one record of the installation, apart from each work's own pause, was on main; the owner changed it, because two stops laid over each other had arrangements no one could state or check, and he could not let one work go on without letting all go.
- replaced: The engine's pause of every work going on at every start, whatever the stop before it, was on main; the owner changed it, because an owner who restarts the engine on the page and chooses there that the works go on has seen the state.
- rejected: an agent proposed letting one work through the pause of everything as a third mechanism, with its own record, button and command; the owner rejected it, because a mechanism added for one case is too much when letting one work on by hand does it.

### decision a-pause-may-say-it-waits-on-the-owner
A person's pause may say it waits on the owner, its reason saying what to decide: it counts while the request stands, and only the owner or overseer can let the work on.
- rejected: an agent proposed letting the architect lift such a pause as it lifts the engine's, while the owner's switch is on; the architect rejected it for the owner, because it could then let on at once the work it paused for the owner, which only rules text would hold back.
- rejected: an agent proposed an item on the flow `outside` for each decision a pause waits for, with no engine change; the architect rejected it for the owner, because each decision needs one more item, which the overseer must hand over before it counts, and the pause shows no wait on the owner.

### decision withdrawing-an-owner-wait-keeps-release-protected
The maker, owner or overseer may withdraw the marked pause's request, and only the owner or overseer can then release the pause.
- rejected: an agent proposed applying ordinary pause permissions after withdrawal; the architect rejected it for the owner, because the owner or overseer still needs to decide when work may start, especially when a deliverable's follow-up work is not in place.

### decision a-paused-work-holds-an-answer-and-answers-words
A paused work runs a cell that has run for the owner's words to it; words to a cell that has not run, and answers to questions, wait until it is let on, and the cell then runs once for all.
- replaced: An answer to a question running its cell while the work was paused, as the owner's words do, was on main; the owner changed it, because each answer ran a paid round of a work that could do nothing, and the cell asked again.
- rejected: the owner proposed telling whoever answers that the work is paused and that the answer runs a round at once, and letting them decide; the owner rejected it, because the answerer still could not answer without a round, and the page and the command line would each need a notice.

### decision slots-in-the-scheduler
A round of a cell that takes a slot, an agent's unless its file says `takes_slot = false`, starts only when a slot of its project is free, else the walk says it waits for one; carriers set no limit.
- replaced: Every agent's round taking a slot was on main; the owner changed it, because a project's architect keeps the project's items while every slot of the project is taken, and lets the next item on as one comes free.
- replaced: Each step of a work counting the free slots by itself was on main; the owner changed it, because two steps that count at the same time see the same free slot, and either use more than the slots or hold each other back.
- replaced: One number of slots for every project was on main; the owner changed it, because the projects then competed for the slots, and with a number for each project none waits for another's.

### decision a-project-checks-and-merges-a-lot-at-a-time
A project checks and merges up to `lot_most` works together in order of waiting, and a pause releases a work's turn once its round ends.
- replaced: One work of a project at a time at the cells that take the turn was on main; the owner changed it, because each check and merge takes 8 to 9 minutes, so a project merged at most about 7 works an hour however many slots ran.
- rejected: an agent proposed naming the works checked together a train, as GitLab's merge train; the owner rejected it, because a merge train usually means a queue run ahead of time, which was decided against, and it would be taken for one.
- rejected: an agent proposed naming them a batch, and the batch of Pause all something else; the owner rejected it, because the tables and records named for that batch would need renaming, a migration outside this work.
- replaced: A hold ending as the walk stood at any cell that takes no turn, the engine's own acts included, was on main; the owner changed it, because a check that had passed was done again when main moving sent the walk to an act before the merge and the turn went to the next work.
- replaced: A turn kept in the acts' memory, in the order the checks began to wait, let go fifteen minutes after a check that passed, was on main; the owner changed it, because its wait was drawn as the check running, was lost when the engine restarted, and was out of the flow's sight.
- rejected: an agent proposed two records beside that memory, one as a check began to wait and one as its turn came; the owner rejected it, because the wait would stay outside the flow and be lost at a restart, the records saying again what the memory holds.
- rejected: the owner proposed that a work whose checked commit cannot land give up the turn and go back to the check; the owner rejected it, because the work would queue again each time it is sent back, a second behaviour beside the single hold through a check made again.
- rejected: an agent proposed bringing each branch that is behind main up to date with it and checking it again, with the works side by side; the owner rejected it, because one pull request was brought up to date with main four times in an hour while main broke twice.

### decision whose-turn-it-is-is-read-once
The driver works out once, from the project's works, which lot has the turn and since when a work has wanted it; the walk, what holds a run back, the page and the time bar read that one.
- replaced: Each of the walk, the page and the time bar working out whose turn it is for itself was on main; the owner changed it, because the readings disagreed and the page showed such a work as Broken.
- rejected: an agent proposed keeping the decision as it was and making whose-and-since one function the page and the time bar ask; the owner rejected it, because the page would match the decision with the function by convention, the decision not carrying it.
- rejected: an agent proposed the engine writing the turn into each waiting work as a block, as it writes the dependencies; the owner rejected it, because each change of hands would write a version for every waiting work, and a wait kept outside the flow was rejected before.

### decision a-lot-is-a-datum-the-engine-writes
The driver writes each work of a lot the list as the datum `lot`, the check's input; a new list stops their acts, and the works begin each check and merge together, the list written anew if need be.
- rejected: an agent proposed keeping the lot in a table of the engine's own, a rule of the engine running the check again when its list changes; the owner rejected it, because the rule would be found only by reading the code, a replay would need the table, and the page a path of its own.

### decision a-work-that-does-not-merge-onto-its-lot-waits-for-a-list-of-its-own
A work whose branch merges into main but not onto the works before it in its lot leaves the lot and waits for a new list, given once no work of the list it left holds the turn.
- rejected: an agent proposed keeping it in its lot, its check's round open doing nothing until the list changes or the lot lands; the owner rejected it, because the lot would check one work fewer, a restart would have to read from git whether the lot landed, and the page would show it checking.
- rejected: an agent proposed sending it back to its agent, as a conflict with main is; the owner rejected it, because the agent cannot mend a conflict with changes not yet on main, would most likely spend a round for nothing, and would be sent back again once they land.
