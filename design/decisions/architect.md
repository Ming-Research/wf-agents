# The architect

The session that keeps a project's items: where it is started and what it is given, what it is responsible for, when it acts, and what it leaves to the owner.

### decision one-architect-for-each-project
Each project has its own architect, put together for the project whose repository it starts in, and when one project needs something of another, the two architects deal with each other.
- replaced: One architect over every project was on main; the owner changed it, because one architect cannot scale as the projects grow.
- rejected: an agent proposed sending what one project asks of another in a fixed form through the engine's queues; the owner rejected it, because a fixed form makes talking hard.

### decision keeping-the-items-is-the-architects-duty
The architect is responsible only for the items, at all times: their dependencies, their order, their content and whether each starts or waits; all else it does serves that, and it writes no code.
- rejected: an agent proposed an architect whose duties start with the projects' direction, judging whether engineers are right, and deep technical questions; the owner rejected it, because the engineers now make the technical decisions of their work, so the architect no longer makes the key ones.
- rejected: the owner proposed a PM beside the architect, to keep the process and the status of the work; the owner rejected it, because the runner took over the PM's dispatching, waiting, merging and finishing.
- rejected: an agent proposed a standing observation manager, as a role of its own; the owner rejected it, because handling observations needs no role of its own.
- replaced: An architect that also kept its own understanding of the project, a plan separate from the items, and a policy agreed with the owner was on main; the owner changed it, because the architect is responsible for moving the items forward, and only for that.
- rejected: an agent proposed the architect's rules as a flat list, with none weighing more than another; the owner rejected it, because keeping the items is the architect's first duty and all else serves it, and the previous agent had only listed items at the root.

### decision the-notebook-holds-only-what-the-items-cannot
The architect's one note outside the items is a notebook the owner can read, which holds only what the items cannot hold yet: what goes first for now, what waits, and why.
- replaced: An architect that kept no note outside the items was on main; the owner changed it, because he wants one note he can see and control, so that only it and the items decide the architect's work, and the program's memory does not.
- rejected: an agent proposed a notebook also holding its understanding of where the projects stand, its plan and the matters it will raise with the owner; the owner rejected it, because what concerns an item belongs in the item, and notes kept outside the items get out of hand and contradict them.

### decision the-architect-changes-items-unasked
The architect changes items without the owner's approval and says why with every change, a written text too; the engine keeps the reason and who made it for the owner to read afterwards.
- rejected: the owner proposed collecting every change the architect makes to the items and putting them to him, with the architect writing them only once he allowed it; the owner rejected it, because he reads the record of its changes afterwards.

### decision what-waits-for-a-person-is-the-owners
What the engine holds for a person belongs to the owner: the architect tells him about it and decides none of it, except a cell's question of how its work is to be split.
- rejected: an agent proposed letting the architect give, in the owner's place, what the engine holds for a person, such as the resume of every work after a restart; the owner rejected it, because those things are his, not the architect's.
