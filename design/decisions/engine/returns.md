# Returns

What the agent of a cell hands back at the end of a round, in what form, and how the engine reads it.

### decision a-return-is-tools-or-outcome
A return is one of two kinds, never both: `tools` asks the engine for tools and holds nothing else, and `outcome` does the cell's work; the engine sends back a return that mixes them.
- rejected: an agent proposed one return that holds both what the cell dealt with and the tools it asks for; the owner rejected it, because a cell that asks for tools hands in nothing else, as in the old form: a trial cell that did both named all that ran as dealt with, and nothing ran it again.
- replaced: The rebuild's `asks`, which was either a tool with an input string or a free question to the owner, was on main; the owner changed it, because it was settled that tools need no handling of their own, and a question is to be designed as data.
- rejected: an agent proposed keeping the name `calls` for the kind that asks for tools, so that it could also hold pauses and rulings; the owner rejected it, because pauses and rulings already have their own mechanisms, and the kind holds only tools.

### decision a-return-says-what-it-dealt-with
A return that does the cell's work names in `dealt_with` which of what ran the round it dealt with; only those are consumed, and what it leaves out runs the cell again. Idle names are ignored.
- replaced: Counting every trigger a round was told of as dealt with once the round ended was on main; the owner changed it, because a cell stopped during its run could not be told apart from one with nothing to change, and then one rule covers stopping, waiting on a call and answering first alike.
- replaced: Sending back a return that names a thing its cell is given that did not run the round, or names one twice, or lists in `meaning_unchanged` an output it does not write, was on main; the owner changed it, because these change nothing and rewording the send-back did not lessen them.

### decision one-form-for-a-line
All rounds of a line are given one form of return: the engine's fields, the flow's tools, and each block the line's cells write, as a field of `outputs` under the block's name, in its own shape.
- replaced: One form for the whole flow, which listed no block and let each name in `outputs` hold a text or a value with its why, was on main; the owner changed it, because a block with its own shape, such as the questions, then needed its own field, which every cell's form and words carried.
- rejected: an agent proposed one form with a branch for each cell's own shape; the owner rejected it, because it put about 88K tokens into the fixed beginning of every round of the architect's line, and the service takes at most 16 branches, while that line had 27.

### decision every-block-is-written-in-outputs
Every block a cell writes, including its questions and its words to the owner, is a field of `outputs` under its name; the engine sends back a return with a block not among the cell's outputs.
- replaced: Writing the questions and the answers to the owner in their own fields of the return, `questions` and `reply`, was on main; the owner changed it, because no rule is to hold only with exceptions.
- rejected: an agent proposed keeping those two fields beside a form made for each line, with the questions checked the way `outputs` are; the owner rejected it, because that kept the exception.
- rejected: an agent proposed a tool for answering the owner during the round; the owner rejected it, because an answer is handed in like any other data, and whatever the cell has not dealt with runs the cell again.

### decision the-form-and-its-words-are-made-from-the-flows-files
The engine makes the form of return and the words about returning from the flow's files, which define each field, tool and block once, with its shape and its words together.
- replaced: Defining what a cell may return in three places kept alike by hand (the cell's file, the words of its system prompt and the form) was on main; the owner changed it, because a thing is defined in one place.
- replaced: A form written by hand, with `hands_in` and `asks`, was on main; the owner changed it, because a form made from the definitions cannot drift from them.

### decision a-return-that-leaves-the-work-unable-to-go-on-is-sent-back-naming-what-it-lacks
The first cell after the implementation requires its code, title and evidence to hold content, and the check that sends back a return that would stall the work names blocks missing together.
- rejected: an agent proposed a rule, in a cell's file, that some blocks must have a version when the cell ends, checked as the return is taken; the owner rejected it, because it is a new mechanism saying a block was not handed in, beside the precondition and the check, to be kept alike.

### decision a-block-says-the-most-lines-a-version-holds
A block's file may say the most lines a version of it holds (`most_lines`), and the engine sends back a return that writes more, saying how many lines over.
- rejected: an agent proposed holding the block to `maxLength` in its `shape`; the owner rejected it, because the engine checks no keyword of a shape, it counts characters and not lines, and whether the agents' program takes it was not known.

### decision a-tool-says-how-many-requests-one-return-holds
Each tool's file says how many requests of it one return holds (`requests`), above the most any return asked; the form holds the list to it, and the engine sends back a return over it.
- rejected: an agent proposed holding a return to the bound only as the engine reads it; the owner rejected it, because the agent would learn of the bound only once a return was sent back, where the form tells it before it asks (data: `research/requests-per-return-measured.md`).
