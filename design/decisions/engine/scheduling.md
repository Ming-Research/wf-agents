# Scheduling

What starts a work and what holds it back: the order of the items, holds, the running scope, the engine's pause of a work after a fault, the slots its started works hold, and the turn of a project to check and merge.

### decision a-work-starts-by-order-within-the-running-scope
A work starts by itself as a slot of its project comes free, where its item comes first in the order of those open in the running scope, not on hold and waiting for nothing.
- replaced: An item's work added paused, let on by the owner, or by the architect at a notice of a free slot, was on main; the owner changed it, because letting on and pausing were the only way to say what goes first, one paused state held eight meanings, and no one came back to a stopped work.
- replaced: A work that started by itself once its item was added, within the free slots, was on main; the owner changed it, because starting by itself is a defect: starting and pausing stay manual, so that an urgent work can be put first.
- rejected: an agent proposed starting an item as it is added when whoever adds it says so; the owner rejected it, because a work that starts by itself is a defect.

### decision the-running-scope-is-the-owners
Only items the owner opened run, and what they depend on in their project through running items; a start opens none unless the stop kept them, and a close lets works in line check and merge.
- replaced: An open item bringing into the scope what it depends on in every project was on main; the architect changed it for the owner, because one project's open started another's work and closing that project did not stop it.
- replaced: A dependency coming into the scope through an item on hold or ended was on main; the architect changed it for the owner, because work could run, and be paid for, that no advancing item needed.
- rejected: an agent proposed keeping the reach and adding a parameter that opens only the own project; the architect rejected it for the owner, because others would still start by default, the parameter must be remembered, and closing a project would not stop what another's open started in it.
- replaced: Pause all and the engine's pause at start, each a batch of pauses of every work going on, was on main; the owner changed it, because a batch said no reason, nothing said who was to end it, and to test the engine or think of a new direction the owner needs only to narrow what runs.
- rejected: an agent proposed one switch for every project with no scope of one item and what it depends on; the owner rejected it, because a test of the engine or a new direction would then be held back item by item with holds, which carry a reason and which the architect looks at again.
- replaced: Stopping the queue between a check and its merge and leaving the turn with a work paused in a batch was on main; the owner changed it, because letting another work on alone left it waiting indefinitely for a work still paused.
- replaced: A pause of every work kept as one record of the installation, apart from each work's own pause, was on main; the owner changed it, because two stops laid over each other had arrangements no one could state or check, and he could not let one work go on without letting all go.
- replaced: The engine's pause of every work going on at every start, whatever the stop before it, was on main; the owner changed it, because an owner who restarts the engine on the page and chooses there that the works go on has seen the state.
- rejected: an agent proposed letting one work through the pause of everything as a third mechanism, with its own record, button and command; the owner rejected it, because a mechanism added for one case is too much when letting one work on by hand does it.

### decision a-hold-is-kept-on-its-item-and-inherited-when-all-dependents-are-on-hold
A hold, with its reason, is kept on its item and lifted only there; an item is on hold with it while every item of its project that depends on it is on hold, a project's root as any.
- replaced: An item on hold only where every item of any project that depends on it is on hold was on main; the architect changed it for the owner, because one item of another project could then start an item under a held root, so the root's hold did not hold its project.
- rejected: an agent proposed that only a project's root hold the whole project, a hold lower down still undone by another project's dependent; the architect rejected it for the owner, because it is a case apart for the root, and a hold on part of a project would still be undone from outside.
- replaced: A project's root never put on hold, a project stopped only by closing its running scope, was on main; the owner changed it, because a project kept back for a reason is a hold, which keeps its reason through a restart and an open of every root, where the running scope keeps neither.
- replaced: A person's pause of a work, with a reason or none, was on main; the owner changed it, because one paused state held eight meanings, a pause of many works said no reason, and nothing said who was to end a pause or come back to it.
- replaced: A person's pause that waited on the owner, which only the owner or the overseer could lift and its maker could withdraw, was on main; the owner changed it, because what waits for the owner's decision is a question, and a hold says only what is not done now and why.

### decision a-works-state-says-its-items-hold-first
What a work does now says its item's hold first where the hold keeps its next round back, with the item it was put on, the reason, who and when, then what else it waits for.
- replaced: A work on hold that also waited for something else, such as the items its item depends on, saying only that it waited for them, was on main; the owner changed it, because the hold and its reason then showed nowhere, and the page and the command line told such a work apart.

### decision only-the-engines-pause-holds-a-work
Only the engine's own pause of a work holds it back; a person's pause and a batch of pauses, kept from before holds and the running scope, are read only as the work's history.
- rejected: an agent proposed turning each work a person paused into a hold of its item as the change is installed, with the pause's reason; the owner rejected it, because it needs migration code used once and puts holds on about 15 items, which the owner or the architect would lift one by one.

### decision the-order-is-each-items-order-of-what-it-depends-on
Each item keeps the order of the items it depends on, a new one last; free slots go depth first from the root by it, an item that several depend on taking its first place.
- replaced: Free slots given, after the works that had begun, by the item's number was on main; the owner changed it, because the number says only when an item was added, so nothing said what goes first.

### decision a-held-back-work-holds-an-answer-and-answers-messages
A work the engine paused, on hold or out of the scope runs a cell that has run for the owner's message, only to reply; changes, its `run_tests` calls and all else wait till it goes on.
- replaced: An answer to a question running its cell while the work was paused, as the owner's words do, was on main; the owner changed it, because each answer ran a paid round of a work that could do nothing, and the cell asked again.
- replaced: Writing a block a flow marked a note running its cell while the work was paused was on main; the architect changed it for the owner, because no saved flow version declared such a block, so only tests used the rule.
- rejected: the owner proposed telling whoever answers that the work is paused and that the answer runs a round at once, and letting them decide; the owner rejected it, because the answerer still could not answer without a round, and the page and the command line would each need a notice.

### decision slots-in-the-scheduler
A work holds a slot of its project from its first round of a cell that takes one until it ends, waits for an item it depends on, or is put on hold or leaves the running scope outside its merge queue.
- replaced: A slot taken only by a round under way, given at once to the next work while the work waited for a review, a check, an answer or a pause, was on main; the owner changed it, because the works begun and not done had no bound: 55 in Whitefoot on 14 slots, and 16 in wf-agents on 6.
- rejected: an agent proposed that a work the engine paused after a fault give back its slot and wait for a free one once let on; the owner rejected it, because such works could pile up, and the works begun and not done would again outnumber the slots, the fault this design mends.
- replaced: Every agent's round taking a slot was on main; the owner changed it, because a project's architect keeps the project's items while every slot of the project is taken, and lets the next item on as one comes free.
- replaced: Each step of a work counting the free slots by itself was on main; the owner changed it, because two steps that count at the same time see the same free slot, and either use more than the slots or hold each other back.
- replaced: One number of slots for every project was on main; the owner changed it, because the projects then competed for the slots, and with a number for each project none waits for another's.

### decision a-project-may-have-no-slots
A project's slots may be 0: then no round of its works that takes a slot begins, and of its agents only its architect, whose cells take none, runs.
- replaced: At least one slot for each project was on main; the owner changed it, because a project's architect must be able to organise its policy and items while no other work of the project runs, and holds keep a project back whole, the architect included.

### decision a-work-main-keeps-sending-back-merges-first
A work main has kept from merging the flow's number of times, its content done, leads the next lot it waits for, after works put first by hand; it holds no work back.
- replaced: No other work of its project beginning a lot, for a limited time, but those put first by hand, was on main; the architect changed it for the owner, because the queue stood empty while such a work was not in it, 37 minutes with 10 works waiting (data: `research/merge-first.md`).
- rejected: an agent proposed holding the others only once the work is in the queue, and checking it alone; the architect rejected it for the owner, because the others would wait one whole check more each time it came, and the holding and its time limit would stay to be kept.
- rejected: an agent proposed holding back only the works that conflict with it in text; the architect rejected it for the owner, because the engine would need trial merges, and merging speed comes first.
- replaced: The overseer closing every item and opening that one by hand was on main; the owner changed it, because works with no conflict with it stopped for nothing, as they would were the whole engine paused.
- rejected: the owner proposed also trying it against each unmerged work and pausing those that conflict; the owner rejected it, because the others would lose progress and the engine would need a mechanism to try and pause, though their later conflict may then be larger.
- rejected: an agent proposed that works wait for one another at any conflict; the owner rejected it, because 27 works running together would fall to about 14, and most conflicts happen once and are cheap (data: `research/merge-first.md`).
- rejected: an agent proposed telling engineers ahead which works collide in which file; the owner rejected it, because they change what they must anyway, so only tokens would be spent.

### decision a-project-checks-and-merges-a-lot-at-a-time
A project merges lots of up to `lot_most` until it enables batches and has a batch item, then finishes the current lot and checks every waiting work at once.
- replaced: Taking at most twelve works in a batch was on main; the owner changed it, because one mender repairs what has gathered together, twenty works as well as five, and nothing measured called for a limit.
- replaced: Merging only in lots was on main; the owner changed it, because the wait and repeated merges cost hours, and a mender can repair the works together.
- rejected: an agent proposed that a work put on hold leave the check and merge queue at once, while one out of the running scope merges; the owner rejected it, because the two rules would differ, and the other works of its lot would be listed and checked again, one more check of 8 to 9 minutes.
- replaced: One work of a project at a time at the cells that take the turn was on main; the owner changed it, because each check and merge takes 8 to 9 minutes, so a project merged at most about 7 works an hour however many slots ran.
- rejected: an agent proposed naming the works checked together a train, as GitLab's merge train; the owner rejected it, because a merge train usually means a queue run ahead of time, which was decided against, and it would be taken for one.
- rejected: an agent proposed naming them a batch, and the batch of Pause all something else; the owner rejected it, because the tables and records named for that batch would need renaming, a migration outside this work.
- replaced: A hold ending as the walk stood at any cell that takes no turn, the engine's own acts included, was on main; the owner changed it, because a check that had passed was done again when main moving sent the walk to an act before the merge and the turn went to the next work.
- replaced: A turn kept in the acts' memory, in the order the checks began to wait, let go fifteen minutes after a check that passed, was on main; the owner changed it, because its wait was drawn as the check running, was lost when the engine restarted, and was out of the flow's sight.
- rejected: an agent proposed two records beside that memory, one as a check began to wait and one as its turn came; the owner rejected it, because the wait would stay outside the flow and be lost at a restart, the records saying again what the memory holds.
- rejected: the owner proposed that a work whose checked commit cannot land give up the turn and go back to the check; the owner rejected it, because the work would queue again each time it is sent back, a second behaviour beside the single hold through a check made again.
- rejected: an agent proposed bringing each branch that is behind main up to date with it and checking it again, with the works side by side; the owner rejected it, because one pull request was brought up to date with main four times in an hour while main broke twice.

### decision a-message-that-holds-a-merge-stops-the-works-lot-check
A message that holds a merge stops the lot check or recalls the work from its batch until reservation, when the engine must settle the push first.
- replaced: An agent's message waiting for the work's check to end, the work staying in its lot, was on main; the architect changed it for the owner, because the lot's other works waited for a check that could no longer merge it.
- rejected: an agent proposed the owner's words waiting for a judged check round to end; the architect rejected it for the owner, because the owner usually wants the work under way to turn at once, and the records show no merge held by it.

### decision a-work-put-first-by-hand-leads-the-next-lot
Works put first by hand lead the next lot or batch, followed in a batch by project order and in a lot by those that lead and then by waiting time.
- rejected: an agent proposed that the work put first be checked alone, as a work merging first then was; the architect rejected it for the owner, because the other waiting works would then wait one whole check more.

### decision whose-turn-it-is-is-read-once
The driver works out once, from the project's works, which lot has the turn and since when a work has wanted it; the walk, what holds a run back, the page and the time bar read that one.
- replaced: Each of the walk, the page and the time bar working out whose turn it is for itself was on main; the owner changed it, because the readings disagreed and the page showed such a work as Broken.
- rejected: an agent proposed keeping the decision as it was and making whose-and-since one function the page and the time bar ask; the owner rejected it, because the page would match the decision with the function by convention, the decision not carrying it.
- rejected: an agent proposed the engine writing the turn into each waiting work as a block, as it writes the dependencies; the owner rejected it, because each change of hands would write a version for every waiting work, and a wait kept outside the flow was rejected before.

### decision a-lot-is-a-datum-the-engine-writes
The driver writes each lot work the list as the datum `lot`; a new list stops their acts; checks begin together, the list written anew if need be; the works a passing verdict names merge together.
- rejected: an agent proposed keeping the lot in a table of the engine's own, a rule of the engine running the check again when its list changes; the owner rejected it, because the rule would be found only by reading the code, a replay would need the table, and the page a path of its own.

### decision a-failed-lot-lands-the-works-before-its-first-failing-one
A red lot lands the prefix whose last commit passed, while a red batch lands nothing until its mender has repaired it.
- replaced: The mender leaving a work out or giving the batch up was on main; the owner changed it, because it can repair whatever does not fit, and dropping a work is asked of the architect, who withdraws it.
- replaced: Checking every other work of a failed lot again was on main; the architect changed it for the owner, because works already passing the slowest part waited for another whole check (data: `research/lot-prefix-landing.md`).
- replaced: Checking the works before again wherever another full workflow was cancelled with no result was on main; the architect changed it for the owner, because a check likely shorter was then never run.

### decision a-work-that-does-not-merge-onto-its-lot-waits-for-a-list-of-its-own
A conflict with earlier works takes a work out of a lot, while in a batch the mender resolves every conflict, with main or another work, all at once after the works that merge cleanly.
- replaced: Sending a work in conflict with main back to its engineer once in batch mode was on main; the owner changed it, because main moves on meanwhile, and one mender resolves all conflicts of a batch together.
- replaced: Stopping a batch's assembly at its first conflict for the mender was on main; the owner changed it, because each conflict cost a round of its own and held back the works that merge cleanly.
- rejected: an agent proposed keeping it in its lot, its check's round open doing nothing until the list changes or the lot lands; the owner rejected it, because the lot would check one work fewer, a restart would have to read from git whether the lot landed, and the page would show it checking.
- rejected: an agent proposed sending it back to its agent, as a conflict with main is; the owner rejected it, because the agent cannot mend a conflict with changes not yet on main, would most likely spend a round for nothing, and would be sent back again once they land.

### decision a-mend-only-joins-the-lines-of-a-guarded-file
In a protected or expected file a mender may only resolve a conflict, with every line from one of its two sides and none lost that both hold; any other change there is refused.
- replaced: Refusing every change of a mend to such a file was on main; the owner changed it, because two works that each add a line to one list could not be joined.
