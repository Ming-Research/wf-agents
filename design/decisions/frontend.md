# The owner's page

What all views of the owner's page share: the bar, the look, the marks and colours, and how the page draws what agents write.

### decision the-page-draws-markdown-itself
The page draws the Markdown that agents write with its own renderer and its own parts, and uses no Markdown library.
- replaced: Markdown shown as raw text was on main; the owner changed it, because shown that way it could hardly be read.
- rejected: an agent proposed a Markdown library; the owner rejected it, because the page needs only a few forms, and nothing an agent writes may become markup the page did not intend.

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

### decision the-page-changes-every-key-but-four-of-a-projects
The Settings view changes each key of the engine's table but four of a project's (allowed_config, github.remote, github.start_minutes, github.gh): only the file changes those; the page lists them.
- replaced: Changing those four keys on the page, each in a box, was on main; the owner changed it, because the Projects section is then exactly the approved sample and stays small, at the cost of editing the file for four settings rarely touched.
- rejected: an agent proposed keeping them in a row of boxes folded under each project in the Projects table; the owner rejected it, because the section would then have a fold for each project that the approved sample does not have.
