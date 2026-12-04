# The plan

What the plan holds, its acceptance conditions and its changes to the design tree, and how P1 and P2 review it before it is built.

### decision acceptance-may-change
The conditions a work is accepted by may change while the work goes on, only a cell on the line of the plan's writer changes them, and each review is given what changed since the version it last saw.
- replaced: The implementation changing the conditions itself, by handing in `acceptance`, was on main; the owner changed it, because the cell that writes the code would set its own standard.
- replaced: Locking the conditions once the first design set them, so that an agent could not quietly loosen them, was on main; the owner changed it, because locking was too strict, and a review found too loose can be tightened later.

### decision the-owner-is-asked-once-the-reviews-passed-the-plan
Once its reviews passed the plan, Q1 or Q2, on the line that wrote it, asks the owner about each choice the standard every asking cell is given says is the owner's, each in a question of its own about what to do.
- replaced: The plan's writer asking about each choice the tree's rules gave the owner, as it wrote the plan, was on main; the owner changed it, because nearly every item waited for answers to trifles, and most items should go through by themselves.
- rejected: the owner proposed that the plan's reviews ask; the owner rejected it, because an answer would reach the plan's writer by way of another cell, while on the writer's own line it comes back to whoever made the choice.
- rejected: an agent proposed a block of the plan's choices, of which a review of the whole project picks the owner's; the owner rejected it, because the choices of a design, the design tree and the protected files were to be kept apart, in a way that is simple.
- replaced: Asking about every change to the tree in `tree_edits`, all in one question with each change's diff, was on main; the owner changed it, because a question should be about what to do, and the tree change is only its result.
- replaced: Asking only about a change to a principle or to the constitution, since the decisions were the work's to change, was on main; the owner changed it, because protected files and the design tree are two things: a principle is both, while a decision is in the tree but not protected.
- rejected: an agent proposed that the plan only name a change to a principle in `plan_owner`, with the engine alone asking about it once it was made; the owner rejected it, because the plan's writer must ask about every tree change, and the engine asks separately about changed protected files.

### decision the-plan-reviews-are-split-by-their-yardstick
P1 judges the plan by what `background` asks and by the engineering rules, and P2 judges it against the design tree, which only P2 does; P1 answers its numbered points in its verdict's why.
- rejected: an agent proposed one cell reviewing a plan against `background`, the engineering rules and the tree together; the owner rejected it, because a cell that does more does worse, all the more when it need not answer each point.
- replaced: P1's point on a decision the plan goes against that no entry covers was on main; the owner changed it, because one thing is judged in one place, and judging the plan against the tree is P2's job.
- rejected: an agent proposed that both reviews judge the plan against the tree after the deep research, accepting that they overlap; the owner rejected it, because the work of the two reviews was to be split plainly.
- rejected: an agent proposed that P1 also judge where the plan meets the works under way, from a list the engine writes of the files each changed and plans to change; the owner rejected it, because a plan must be built whatever other works touch, and where two works meet is understood at the merge.
