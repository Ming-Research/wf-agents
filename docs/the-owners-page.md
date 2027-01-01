# What the owner's page is still to hold

The parts of the owner's page that are designed and not built, or built only in part: the views that say nothing yet,
and what the built views lack. Each statement is what the page is to do, with its reason, and where a way was turned
down, which and why. The work that builds the rest of a part takes it out of here, and what of it then needs saying is
a decision of the view it was built in.

The page's principles hold for everything here and are not said again: Article 8, the principles of the owner's page
and those of its look.

## The flow's view

1. In a cell's panel, the rules an agent works under, which every agent is given alike, are shown among the cell's
   inputs, as one kind of input, and not as a part of its own: an input is of several kinds.

## A work's page

2. A round's panel shows first what was new to the round, apart from what its session already held, and then all that
   was sent, as it was sent, with nothing left out. One list of a round's inputs, the sent ones bold and the held ones
   grey, was turned down: it did not show what the agent got this round.

## The item's window

3. What an item depends on can be changed on the page, until its work ends: the owner needs no command line for it
   (principle the-console-is-where-the-owner-works).

4. The owner's words can carry pictures, picked or pasted, sent with the words as one message and shown with them,
   and shown in the rounds that were given them: what the owner sees of a problem can be shown to the agent as it is.

5. Pictures waiting to be sent stand as small pictures above the text, each removable, with how many there are and how
   many there may be; what the box refuses is said file by file. A place for files of the page's own beside the box,
   and sending pictures apart from the words, were turned down: small pictures with a cross are how the chat programs
   the owner uses show what waits.

6. A picture the owner sent is shown small and opens in a new tab, the simplest way to see a picture whole and at its
   own size, which the browser can also scale and save; opening it in a dialog was turned down.

## The lists

7. One button opens the list's state filters on pointing at it or focusing it. The panel shows each state's sign,
   name, count and whether it is shown or hidden.

8. A list remembers in the browser which states the owner hid, not which are shown, so that a state the page comes to
   have later is shown until the owner hides it.

9. The buttons of states are one part for every list, and one list has one choice for all that is in it, kept in the
   browser. Each state has a button in the same place even when nothing matches it, so the choice can be taken back.

## The system

12. The view of the system shows how the whole system stands, in parts: what goes on now, what was produced, what the
    works waited for, what was spent, what was wasted, and how well it runs. The owner wants every side of it, not the
    spending alone. Waited counts waits from when each work first starts, including the wait for its first slot.
    It shows the six outside causes by name in the totals and by week, alongside the time spent waiting for CI runs.
    Usage limits count for works whose rounds would use the limited account. Where older records cannot establish the
    cause, the time bar and Waited show that the cause is unknown.

    System opens on a rolling day. Build machine comes first under By time, once for each direct builder.
    Each machine serves the whole installation. Its load and checks cover all projects whatever the project choice.
    Narrow the window at the right edge to see the present. The charts take new minutes together.
    Point at a row name for its meaning or at a check for its wait and run. A missing minute breaks the lines.
    The chart says when readings began if the window reaches further back.
    See [the machine readings](direct-checks-and-batches.md#build-machine-readings).

    The time bar shows nearby merges. The owner can move either edge, pan or zoom the window, step by its width,
    or go back to the latest data. Build machine, Activity, Failures and retries, Agent efficiency and CI and
    the merge queue share a time cursor. Totals use clock intervals. A finer
    cursor lets the owner see average concurrency without splitting the totals. Each step divides the time
    works ran by the interval length, including idle time. A work counts once while its rounds or tools overlap.
    Each group keeps its name and selection below the time bar as the owner scrolls within the group.

    Merged work and Compactions per work share a second cursor at the selected merge.
    The work chart shows changed lines, rounds, cost and times. The selected cost has its uncached input and
    output beside it.

    CI and the merge queue has two parts. Work checks marks each check of a work when it ended, as high as it took from
    the request to the answer. Quick checks are what an agent asks for as it writes, with a goal of 2 minutes. Final
    checks are the whole check of a work before its review, with a goal of 10 minutes. The scale goes up by
    ratio, from a minute to past the longest: short checks stay apart, and no long one is cut off. Merge queue shows how many works wait to be taken into a batch. Beneath, each batch is a block from when it
    took its works until it closed: blue while an agent mends or reviews it, red for a whole check that failed and green
    for one that passed.

    Activity counts lines added and removed in each clock hour by merge time. It uses the same committed text
    changes as the work summary. A missing count leaves a gap or a lower bound. Tokens use the time a charge was
    recorded, including charges for work that has yet to merge. The chart counts uncached input plus output.
    Pointing shows a guide. Clicking or dragging sets the cursor.
    Pointing at a series reveals its own scale. Lines join successive observations even far apart. A missing
    measurement leaves a gap. Delivery time excludes pauses. Agent time counts overlapping rounds only once.

    Details opens the weekly reports. Charts returns to the same window and selections.
    Overview puts live work and faults beside results for the chosen period. The owner can open the engine details
    when they are quiet. A fault shows without a click. Switching parts keeps the selected chart and open lists.
    Period totals cover all records. Recent merges shows up to twenty works in merge order, each a link to the work.
    The lines compare elapsed time with time in rounds, or show the work's own cost. CI jobs uses each project's
    latest merged checks across all dates. It shows the longest recorded job, since parallel job times cannot
    give the duration of the run. Missing times leave gaps. Spending compares the five highest recorded costs by
    work or project. Waiting time compares medians of completed waits with pauses shown apart, or cumulative
    waits including pauses. The detail tables show the shares of spending, merges and sampled load beside the figures.

13. The view is all of the measures, each line of one watched by a monitor of its own, the simplest the mean and the
    spread of seven days, and a spike raises a warning. There is no part for what is out of the ordinary: the watching
    is on the line itself, and a page where everything takes long to find is of no use. The charts show the engine's
    load over the window. The Load report gives it by day and by route (decision
    the-engines-own-load-is-sampled-each-minute-and-what-records-hold-is-not). Its monitors are still to be built.

14. The charts use a consistent order of colours. Failures and retries use warm reds, with different marks
    and line patterns for the causes. In the dark theme a white guide stays distinct from every series (Article 8).

## The settings

15. In a form written as a whole by one saving, nothing takes effect before it is saved, so what can be on or off
    there is a box to tick and not a switch that acts when pressed; and a list the owner edits row by row is a table.

16. No box of the settings names the program the rounds run with: a round runs with the program of the account it runs
    under, so the owner takes an account as the one in use, with Use, to change it. What the page changes of a program
    is the keys of the table the file gives it, each program's together.

17. An account is added for the program the owner picks in the accounts' form, which starts at the program of the account
    in use; the words under the form, the sign-in command and the buttons are those of the picked program. The accounts
    of every program are listed, each with its program in a column of its own, and each has Use, whichever program it is
    of.

18. The Settings view is five sections, top to bottom: Accounts, Levels, Running, Projects and Others, each under a
    small heading. The accounts' heading says that they take effect at once, since an account is the engine's own state
    and no key of the settings file, and that their usage ceilings are saved with the page. Each section draws its own
    keys, and gives the page the name each of its keys goes by in the list of what is not saved; the page itself holds
    nothing of any section. The view's line writes the path of the settings file and, where the file's directory keeps
    it in git, that it is committed, or that changes in it are not committed, which holds saving back.

19. What the owner typed and has not saved is the one draft, kept in the browser; the list of what is not saved and what
    a save sends are both worked out from it against the file, and an account's usage ceiling against the ceiling the
    engine holds, so that no control can hold a change the list does not show, and no section can leave one out. A
    changed row has a bar of the accent at the left of its first cell, and its control the one fill of what is not
    saved, lighter than a choice taken and a hover; a choice taken of a few has that fill and a ring of the accent
    inside it. Pointing at the control says "In the file: <the file's value>. <the key>". The mark means this and
    nothing else.

20. While something is not saved, a bar stands at the foot of the page, in the page's own ground, under a line of the
    accent and a shadow that falls upward, and covers none of the page, the last row included. It says "N changes not
    saved". Show changes opens the list, one line for each change in the order of the page: its name, what it was and is
    to be, and an Undo; Undo all takes them all back. Save writes what changed into the file and puts the file in force in
    the engine at once, whichever keys changed, and gives the engine each usage ceiling changed; a save of ceilings
    alone writes nothing into the file. After it the page says "The engine runs with it now"; where the file was written
    and the engine could not take it, it says in red that the engine could not put it in force, and why, and that the
    file stands as written. What is still to be given before a save, a value no one can guess, is said in red in the bar
    and holds Save back, as do changes not committed in the file's directory where the save writes into the file; what
    the engine refuses of a save, the file's keys or a ceiling, is said in the bar in its words, and the changes refused
    stay. The bar has no Restart: the Restart of the engine stands at the end of the view's line, where it can be pressed
    with nothing waiting to be saved, as after a hand edit of the file. It asks in place of its button what is open
    after the restart (what is open now, or nothing until the owner starts the engine), then restarts the engine on the
    file as it stands; it saves nothing and leaves the changes not saved where they are. The engine refuses it, saying
    why, where the file would not start or would take away what works that have not ended use.

21. A count is a number between two buttons, drawn as marks and not as characters, that lessen it and increase it, with
    what it counts written after the control and not inside it. An end it has reached is grey and says on pointing why. A
    value the engine does not take cannot be chosen: the engine's own limits (a count's least, the key it may not pass,
    how long the program keeps a session in its cache) come from the engine's table of keys, and the page keeps no copy;
    the ranges the engine gives none of are the page's own choice. A value the file holds outside a range is shown as it
    is and goes back inside it only. A key the file leaves out says "default" while it is not changed.

22. Others holds what is set once for the installation, in groups whose names are in the colour of the text, semibold,
    side by side as the width allows, each column at least as wide as a label and its control need: Items, Agents, Waits,
    Backup, GitHub App, Commits and the engine, Machines, and Look. Look is the page's accent, which is no setting of the
    file: four colours, each a mark of the colour it gives, named on pointing at it, kept in this browser, taken as they
    are picked, and never in the bar of what is not saved. The accent is one of the four or the default; a colour kept
    by an earlier page that is none of them is dropped.

23. Nothing runs past the window's right edge at the widths of the owner's windows (1280, 1512 and 1920 pixels), whatever
    the length of a path, a name or the number of projects: a table is laid out in shares of its room with each cell on
    one line, cut at its edge and whole on pointing at it. Two blocks of a section that belong together stand side by
    side from 1200 pixels, with an edge between them to drag, and one above the other, under a line, below it.

24. The Accounts section is a table over the full width. At the left of each row is its button: the account in use says
    In use, greyed, and cannot be pressed; any other says Use, which takes it at once, with no question, since taking an
    account is undone by taking another. An account at its usage limit can be taken too, since a service may reset early
    or be given more, and taking the account is how the owner finds out: its Use says on pointing "At its limit until"
    the time, and that taking it checks now whether it runs again. Whether an account is at its limit is one answer of
    the engine, which the page does not work out again: a window the service refuses, the service refusing the whole
    account, or a limit the engine's rounds met that the service has not contradicted since; a window the service only
    warns of is no limit. Then the row's name, with a turning arrow after it on the account in use, which checks that
    account at once with a short request, so that the rounds waiting for it start if it can run again, however far off
    the reset the wait was told; its program, how much of its week is used (a bar and the share, in red at the limit,
    with a line across the bar at the weekly ceiling where one is set, which the bar says on pointing), its usage
    ceilings (below), when the week resets (a bar of how much of it is left, in the accent, how long, and when), whether
    the account is open to moves, and Remove, which the account in use has none of and which asks in its own row,
    "Remove?" with Remove and Cancel. Open to moves is a switch, On or Off, that acts as it is pressed: On says the
    engine may take the account at a usage limit, as it may every account added; Off says the engine takes it at none,
    though the owner may still take it and the items pinned to it still run under it. While Move on at the limit is Off,
    each choice says on pointing that it takes effect once that is On. After the share, in small muted words, is when
    the engine took the reading, as the System view says when All time was read ("as of 14:32", with the day too where
    it is not today, and in full on pointing): the owner reads the share by how old it is. It is the time the engine
    took the reading, not the time the service said it. A Codex account's usage is read again after each call under it,
    at most once in five minutes, and each read that finds the usage moves the time, though it finds what the last did.
    What Claude's stream says again of the same usage moves it too, and tells the page at most once in five minutes, so
    the time shown is at most five minutes older than the engine's latest reading. Claude's stream names one window in
    an event, so the engine keeps the latest reading of each window by its name, each with its own time, and drops a
    window once its cycle has ended: an event that names the five-hour window leaves the week as it was last said. On
    pointing, a window heard before the one the share is dated by says when it was read. A row with no reading has no
    time, and neither has one the service refused naming no window. A read that failed leaves the earlier share and its
    time, and says why in words on the row, as a look at it that failed does. A Codex account of an API key has no usage
    windows, and its row says it reports none; one of a login has them, and is said not seen until they are read. The
    engine looks under every account as it starts, since it keeps what it heard of their usage in memory only, and the
    view asks for a look as it opens, under each account not heard of in the last five minutes: a view left open while
    the engine starts again shows each account's usage once its look ends. Each row that says its usage was not seen,
    with no failure to say why, has a line of its own under the table that says why: the reading of it names no week,
    the latest look under it heard nothing of its usage, or no look under it has ended since the engine started and no
    call under it has said its usage.

    The Ceiling column shows a box for each reported window except the extra weekly reading
    (`seven_day_overage_included`), which stays in the usage details. A saved or edited ceiling always has a box.
    Each box shows the saved percentage or "none", followed by "%". Only rows with several boxes name each window.
    The owner edits a ceiling like any other field. The change is
    listed in the bar at the foot ("work weekly ceiling", from the ceiling saved to the one typed, "none" for no
    ceiling), the box has the fill of what is not saved, and Save gives it to the engine, which takes it at once; a box
    emptied and saved clears the ceiling. A box that holds no percentage from 0 to 100 has the red edge of a wrong
    value, says so under the table and holds Save back. The account still shows the provider's measured usage and
    reported reset. A wait or automatic move says which ceiling was reached and when its hold ends. Where the current
    cycle has no valid reading, its ceiling still shows in its box and the share is not said.

25. Add account opens a row of the table, with a name, a program, a token or key, Add and Cancel; the words of the picked
    program on getting a token, and, where it has accounts of a login, the command that signs one in and a button that
    adds it, stand under the table. Under them is one line, folded, "Moves in the last 7 days (N)", its arrow drawn: it
    opens a table of every account taken in those days, whoever took it: when, from and to, and why. The owner's take is
    "by hand". The engine's says the account it left was at its limit and, where the reset was said and was still to come
    at the move, when it is usable again: what the engine recorded at the move, never a time that had already passed. At
    the right of the line is the switch Move on at the limit, On or Off, a switch and not a box because it acts as it is
    pressed.

26. Levels is a table of the levels over a table for each agents' program. The table of the levels has a row for each
    level, lowest first as the engine orders them, with the highest level of items and of rounds as two columns of radios,
    each with a line from the first level to the one taken; what the lines of the flows that run above their item run at
    for an item at the level, under a head that names those lines as the flow's files write them; what the level's rounds
    took in the last 7 days; and what the level is for, a box that reads as words. A radio the engine would refuse is grey
    and says why on pointing (an item above what rounds reach, rounds below what items reach, items below the level a new
    item starts at); a highest level the file leaves out is the top level, with the tag "default". A line held down by the
    rounds' highest says the level it runs at, with the level it was struck out while that is not saved, and "held down
    from N" once it is; the levels no round runs at have their number and words faint. The last 7 days are read from the
    engine's own records, and where they cannot be read the head says so and no level says nothing was spent. Each
    program's table, two side by side as in item 23, says whether the program is the one in use or has no account yet,
    whether it reports what a round costs, and for each level its model (picked among the models the program says it runs
    and those the file names), the reasoning effort its rounds run at (picked among those the program says the model runs
    at, and marked where the level has another), its prices where it reports none, in the numbers the file
    writes, and the context its session is compacted at, in steps of 50,000 within what the program takes. A program the engine runs that the file has no table
    of has a table too, tagged "no table in the file", with its command in Others and, for each level, a model, an
    effort and a context that say "to give" until they are given; the keys given are saved together, and the engine takes the table as
    it starts again. Refresh models, in the head of a program's table, has the engine ask the program which models it runs,
    with no account and no request to a model; it changes no level. A program the file has a table of, which was not asked
    since the engine started, is asked as the page opens. Where the program gives no list, the last one stays and why
    stands beside the button. The same holds for a level the file names that a program's table has no model, effort and context of. A
    model's prices belong to the model: a level that has a model an earlier level has says in which row they are. A value
    that is wrong is said under the tables, by its key.

27. The Running section is two blocks (item 23). The first is a table of the projects: the slots of each, a count (item
    21) from 0, since the engine gives the slots no least (with 0, of the project's agents only its architect runs), and
    how many of those slots rounds under way take now, drawn as a meter and "N of M" of the slots the engine holds now,
    not of what is typed: none taken is an empty meter, of 0 slots too. The last row, All projects, holds the slots of
    every project as typed and how many are in use. What is in use is the engine's own state, read once for the page's
    bar, the System view and this table, and again when something happens. While it is not read it says Reading; where
    it could not be read it says Not read in red, with why on pointing, and never a dash. A dash says the engine does
    not run the project: one added on the page and not saved, or added to the file by hand since the engine last put the
    file in force. A save gives the engine the slots of a project it runs and of one it does not alike. The slots of a
    project the engine runs whose table the file lacks entirely cannot be changed here: its stepper is grey at both ends
    and says on pointing that the file has no table for the project and it is written there first (a table needs its
    checkout and main branch, which the page does not make up). Where the table is in the file and only its slots line
    is not, the stepper works and a save writes the line.

28. The second block, Spending, holds two amounts of money, each in a box of dollars with the "$" outside it in the muted
    colour. Each work may spend is what one work may spend in all its life; Each let-on adds is what a work stopped at its
    budget may spend more each time the owner lets it on. Under the first the page says what works spent lately, from the
    engine: of the works that ended a round in the last 7 days, half spent under one amount, nine in ten under another,
    and the most spent a third, each in whole dollars from ten up and else in dollars and cents ($18, $9.99); the Levels
    table writes what a level spent in whole dollars only from a hundred. Each work counts as its budget counts it, its
    whole life, so that the figures compare with the budget; a work whose flow never ends, as an architect's, has no budget and is left out. Where some of them have
    calls with no known price, the sentence says the figures are at least these. While it is read it says Reading, where
    it could not be read it says Could not read and why, and only the engine's answer of no works says that no work spent
    anything.

29. The Projects section is one table of the projects: name, checkout on this machine, main branch, GitHub repository,
    and a box to tick for each machine. The name opens the project's declaration on GitHub, on the main branch, in a new
    tab, made from the file's repository and main branch; with either missing it is no link. A check after the checkout
    says that git finds a checkout there, the directory being its root and not a folder inside it or its git directory,
    with the main branch; a warning with git's words says it does not; neither stands
    while the box or the main branch holds anything but what the file gives. A warning by the name says the engine holds
    the project, its works paused, and why. The machine columns are github and then each machine any project's list
    names, in the order they first stand; a tick changes only that project's list and keeps its order, and a machine no
    project lists yet is added in the file. The four other keys of a project's tables (the configuration its agents may
    use, the git remote, how long to wait for GitHub to start a run, the gh program) are the file's alone: the engine's
    table of keys says so, and the page has no box for them.

30. Add project, under that table, adds a row to fill in (name, checkout, main branch, GitHub repository, every machine
    ticked) and the same project to the table of slots, with a dash. Nothing is written before the save, what is typed is
    kept through a reload, and the cross at the row's end takes it out. Until it has a name, a checkout and a GitHub
    repository, the bar says in red what it still needs and neither save can be pressed. A save writes the project's five
    keys in one change, and the engine runs the project once it has started again.

## The merge queue

A waiting work shows how many works are ahead of it in mq. Once gathered it shows the batch number and
what the batch is doing. Only the settled landing counts as merged. The batch item lists the active works
and shows the assembly, failures, mends, review and outcome. Earlier versions of the closure give the
history by work. In System, the list of merged works gives the time from the last review to main where
the work has a recorded verdict.

## The lots of a work

31. A work's time bar says the lots the work was checked and merged in: a block that lay in a lot says on pointing at it
    which works the lot held and how its check came out. The item's window has no section of lots (decision
    the-item-window-has-no-section-of-lots). The time a check waited for the other works of its lot is not drawn apart:
    the engine keeps only how long it waited, not when, so it would be placed by a guess.
