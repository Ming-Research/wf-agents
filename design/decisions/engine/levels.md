# The levels

What an item's level chooses for the rounds of its agents, the reasoning effort each cell runs at, which lines run above their item's level, and the level a project's root is held to.

### decision a-level-is-a-difficulty
An item has one level, which says how hard its work is and chooses the model its agents run on in its account's program; a level's description talks only about difficulty.
- replaced: A level choosing the model of the program the installation names, for every item, was on main; the owner changed it, because an item pinned to an account of another program runs on the model its level has in that program.
- replaced: Five levels, each a model and an effort together, was on main; the owner changed it, because a step should think as hard as it needs to, and a gate think little whatever the item, which one effort for all of a level's steps could not express.
- rejected: an agent proposed telling the levels apart by whether a work needs new decisions; the owner rejected it, because a level is how hard the architect understands the work to be, which has nothing to do with whether it needs the decision tree.
- replaced: A level's description that raised an item when its work met new decisions or facts to find was on main; the owner changed it, because items were rated too high, and this project's work needs no third level.
- replaced: One model for every round, set by the installation's single setting, was on main; the owner changed it, because small items then ran on Opus, while the old system had most work at level 2.

### decision an-effort-is-a-cells-and-may-be-set-for-a-level
Each agent's cell sets its own reasoning effort in the flow, and the installation may set another for a cell of a flow at one level (`agents.efforts`), in force at the next round.
- replaced: One effort for each cell at every level, set in the flow alone, was on main; the owner changed it, because the owner wants to set the effort of each cell of each flow for each level on the Settings view.

### decision a-project-roots-level-is-an-installation-setting
The installation's required `items.root_level` is the level of an item on a flow whose items stand at a root: added at it where none is asked, refused at any other level, and changed to none.
- rejected: an agent proposed that `items.root_level` may be left out, the root then taking the highest level an item may be at; the owner rejected it, because a missing value is refused and never defaulted silently, and where that level is not the one wanted the root would be held to it unseen.
