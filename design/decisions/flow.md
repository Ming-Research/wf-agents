# The flow

What every flow's definition holds, whichever flow it is, and how its files are laid out and compiled.

### decision the-flow-is-data-the-engine-compiles
A flow is data in files of wf-agents' own format: the engine's compiler checks them and the page draws the chart from them; the flow is in no workflow library's format.
- rejected: an agent proposed writing the flow with XState; the owner rejected it, because the flow's own table was enough, and the flow needed no nested states or parallel regions.
- rejected: an agent proposed drawing the changed chart from the Chinese source with the old generator, and copying each change into the repository's English definition; the owner rejected it, because the chart is to be drawn from the repository's definition, the one source.

### decision a-flow-is-laid-out-one-thing-to-a-file
A flow's `flow.toml` holds only what is the flow's as a whole; each line, block, named test and cell is in a file of its own, and the compiler reads no other layout.
- replaced: A flow written before it was laid out, every thing in its `flow.toml`, still read beside the laid-out one, was on main; the owner changed it, because only tests wrote one and the compiler kept a second reading for it.

### decision what-agents-are-sent-is-in-the-flows-files
Everything the engine sends agents, writes on GitHub and says on the owner's cards is in the flow's files, not in the code or the installation's settings; a project's own paths are in its declaration.
- rejected: an agent proposed keeping the paths of the project's guide, constitution and tree rules, and the owner's language, in the installation's settings; the owner rejected it, because he checks the flow's files for repetition, copies and hard-coding, and the page for what the files lack.
- replaced: Keeping in the engine's code the words that its acts write into blocks and commits was on main; the owner changed it, because what an agent is sent comes from the flow's files.
- replaced: Keeping in the engine's code the words it writes on a pull request, in a halt's result it ends itself, and as a pause's reason was on main; the owner changed it, because words in the code are ones he can neither see in the flow's files nor change.
- replaced: The project's paths it names among the flow's files was on main; the owner changed it, because they are the project's, and the flow's files are the same for every project.

### decision a-cell-names-what-runs-it-apart-from-what-it-is-given
A cell's file lists separately the data that run it (`watches`), the data it is only given (`reads`) and the data it writes (`outputs`).
- replaced: One list of inputs for each cell, with a switch for the inputs not filled, was on main; the owner changed it, because these are two separate halves: the engine decides before a cell runs whether it runs, and after that the context manager decides what it is given.
- replaced: Keeping triggers apart from the data, with each cell naming in `triggered_by` what wakes it, was on main; the owner changed it, because with a dialogue for each party, the data are once again what runs the cells.

### decision the-table-of-earlier-ids-is-a-list-of-renumberings
A flow's `earlier_ids` is a list of renumberings, oldest first, each naming by the ids they had the cells renumbered and every cell taken out, a stage's last too; it is only added to.
- rejected: an agent proposed a table of the last renumbering alone; the owner rejected it, because a version the engine never started on would leave its renumbering out of what a work on an earlier one is read through.
- rejected: an agent proposed giving each cell a name that never changes, so that no table is needed; the owner rejected it, because that changes principle cell-numbering, and the records kept name cells by their ids.

### decision the-standard-for-asking-the-owner-is-in-every-askers-words
The standard for what a cell asks the owner is written once, in the words every asking cell is given with its questions, and the task of the plan's choices cell points to it.
- replaced: The classes of the owner's choices only in the task of the plan's choices cell, other asking cells told only to ask for what the owner alone can give, was on main; the owner changed it, because those cells took every choice with a trade-off for one only the owner can give.
- rejected: an agent proposed keeping the classes in the task of the plan's choices cell and writing a separate standard in the shared words for the other cells; the owner rejected it, because the same thing written in two places drifts apart, and the shared one would be little shorter.

### decision a-flow-compile-reminds-of-a-block-written-and-not-read
Compiling a flow reminds its writer, and does not stop it, of each block an agent cell writes and is not given, but the verdicts it hands in; `wf-agents flow check` lists them.
- rejected: an agent proposed reminding of every block written and not read, with no way out; the owner rejected it, because the reminders of the six verdicts, which are judged anew each round, would stay in every check for ever.
- rejected: an agent proposed a `starts_anew` list in a cell's file for the text blocks it makes anew, which silences the reminder; the owner rejected it, because no block of the three flows would use it, so the field would have no reader.
- rejected: an agent proposed leaving every choice out of the reminder; the owner rejected it, because a choice that needs its earlier version, as the test review's `needs_testing` does, would then go unreminded, which is the hidden dependency the reminder is for.

### decision an-items-card-may-name-a-section
An item's card may name a section: a title as the flow writes it, the data drawn in it, each later one inside the first, and whether it starts folded; a datum named alone stands under its name.
- replaced: A card that drew each datum as a section of its own, headed by its block's name, was on main; the owner changed it, because without sections the page can head them only by internal names such as `policy` and `policy_draft`, and cannot group the policy with its draft or fold the notes.

### decision a-blocks-file-gives-the-words-the-page-says-of-it
A block's file may give the words the owner's page says of it in place of the general ones: of a run's write of it and whether it is big, its version line, its earlier versions, the box with it.
- rejected: an agent proposed the general words every section has; the owner rejected it, because those words read less clearly than the drawing's and show cell names such as P1 and P2.
