# The owner's page

What all views of the owner's page share: the bar, the look, the marks and colours, and how the page draws what agents write.

### decision the-page-draws-markdown-itself
The page draws the Markdown that agents write with its own renderer and its own parts, and uses no Markdown library.
- replaced: Markdown shown as raw text was on main; the owner changed it, because shown that way it could hardly be read.
- rejected: an agent proposed a Markdown library; the owner rejected it, because the page needs only a few forms, and nothing an agent writes may become markup the page did not intend.

### decision the-bar-starts-and-stops-every-project
The bar starts and stops every project and always counts distinct items an exit would interrupt, including checks and merges left to finish, over all configured slots.
- replaced: Counting slots held while open and items finishing after Stop was on main; the owner changed it, because a slot can stay taken with nothing running and the count must tell whether an exit would interrupt work.
- replaced: Saying Stopped as soon as all items closed was on main; the owner changed it, because rounds, checks and merges can still be running then.
- replaced: Pause all and Start all, beside a count of the rounds under way and of the works paused together, was on main; the owner changed it, because the bar should hold little, and one Start and Stop with the slots held beside it is clearer.
- rejected: an agent proposed a button in each item's window to run only that item or to stop it; the owner rejected it, because each window would gain a button seldom used, and the overseer opens a part on the owner's word.

### decision the-page-uses-no-component-library
The page is drawn with a small set of parts of its own, and uses no component library.
- replaced: GitHub's Primer, its tokens and its components, was on main; the owner changed it, because Primer wastes room on the screen and is not good to look at.

### decision a-works-past-is-drawn-from-its-outline
A work's page and item window draw its history, cells, card, talk and each run's inputs from its version's outline, going on or ended; the whole flow is given only for a work going on.
- replaced: Drawing every work on the flow installed was on main; the owner changed it, because a work was then read by a flow it never ran on, a cell added since read as skipped and runs at a cell since taken out drawn in no column (principle the-past-as-it-ran).
- rejected: an agent proposed drawing a work from its whole flow while its version is installed and from its outline after; the owner rejected it, because the work would then change on the page when another flow was installed (principle owner-keeps-their-place).

### decision a-work-with-nothing-new-to-run-is-idle
A work at its last cell with nothing new to run is shown as Idle.
- replaced: Showing it as waiting for the writers of each block its last cell watches, joined by "and", was on main; the owner changed it, because no one owes such a work anything, and the names, joined by "and", read as if every one were needed.

### decision a-page-left-open-across-an-install-reloads-itself
The page reloads itself once where the page the engine serves loads another code file than the one running, which it checks each time its stream of changes opens.
- rejected: an agent proposed that the engine keep the old fields of every changed answer for one release; the owner rejected it, because each change of a form would need temporary code, kept and later deleted.

### decision the-accent-is-one-of-four-colours
The Settings view offers four accent colours, Blue, Violet, Magenta and Cyan, and none of the owner's own; a colour kept in the browser that is none of them is dropped as the page starts.
- replaced: Offering Blue, Indigo, Violet and Purple with a colour of the owner's own was on main; the owner changed it, because only four colours are kept, those whose hues stand 45 degrees or more from red, orange, yellow and green, as the page's rule for the accent asks.

### decision a-hold-has-an-orange-of-its-own
An item's hold is marked in an orange of its own, #d9480f in both themes, deeper than the orange of what may be answered ahead: the dot of On hold, its time on a bar and the mark.
- replaced: The state On hold in the muted grey of a pause, its dot grey and its time on a work's bar in grey stripes, was on main; the owner changed it, because grey on an item is hard to see.
- rejected: an agent proposed giving what the owner may answer ahead another colour, so that a hold could take its orange; the owner rejected it, because among the options the owner chose a deeper orange of a hold's own.
- rejected: an agent proposed #e8590c for a hold's orange; the owner rejected it, because among the options shown the owner chose #d9480f.
- rejected: an agent proposed #c2410c for a hold's orange; the owner rejected it, because among the options shown the owner chose #d9480f.

### decision the-page-changes-every-key-but-those-left-to-the-file
The Settings view changes every key of the engine's table but install.signing_identity, a project's allowed_config, github.remote, github.start_minutes, github.gh and, with no table of it, slots.
- replaced: Changing those four keys of a project on the page, each in a box, was on main; the owner changed it, because the Projects section is then exactly the approved sample and stays small, at the cost of editing the file for four settings rarely touched.
- rejected: an agent proposed keeping them in a row of boxes folded under each project in the Projects table; the owner rejected it, because the section would then have a fold for each project that the approved sample does not have.

### decision the-page-leaves-the-slots-of-a-project-with-no-table-to-the-file
The Settings view turns off the slots box of a project the engine runs whose file has no table of it, saying why on pointing: the file must hold the table first, and the page writes none for it.
- rejected: an agent proposed that the box stay usable and a save write the project's whole table from the engine's own settings; the owner rejected it, because the page would guess the checkout, main branch and GitHub table and write what the owner has not seen.

### decision the-page-adds-no-machine
The Settings view adds no machine: a machine exists only in a project's list of check machines, and a new one is added by changing the file.
- rejected: an agent proposed an Add machine control under the Projects table, a name box and a button that adds a column; the owner rejected it, because adding a machine almost never happens, and when it does an agent changes the file.

### decision the-words-check-reads-the-whole-page-but-the-files-it-leaves-be
The words check reads every source of the page but the files it leaves be, which are named in the test, each with its reason.
- rejected: an agent proposed that the check read only a growing list of the settings page's directories; the owner rejected it, because every new file and view outside the list would have no check, which is how this fault came.
