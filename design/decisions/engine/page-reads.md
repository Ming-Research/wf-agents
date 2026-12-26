# What the page reads from the engine

How the engine answers the reads of the owner's page, and when what it answers is worked out again.

### decision an-items-summary-is-kept-while-what-it-is-made-from-is-the-same
The engine keeps each item's summary and gives the page, on a cursor, only the items changed since its last read; an item is worked out again only when what its summary is made from changed.
- replaced: Working every item's summary out again at every read of the items was on main; the owner changed it, because a read took 0.75 to 1.1 s at 354 items and held every other read of the page behind it (data: `research/items-read-measured.md`).
- replaced: The page taking the whole list of items, 716 KB at 354 items, at each notice of a change was on main; the owner changed it, because the page then read and drew what had not changed (data: `research/items-read-measured.md`).

### decision an-items-record-is-read-a-page-at-a-time
The page, `wf-agents show` and look's course read an item's record a page at a time before a time, the latest first; each page reads its own entries, kept by their times as they come.
- replaced: The work's page giving the item's every change, the page drawing the record from them and from the work's whole history, and `show` listing it from the first, was on main; the owner changed it, because the record of a work that never ends grows for as long as it runs.

### decision a-works-changes-are-looked-at-once-for-each-record-and-count-only-what-it-committed
The engine looks at what a work changed once for each new record of the work, counts only what its branch committed since it left main, and lists files and diffs from the head that look read.
- replaced: Looking again every 30 seconds while a round or a call was under way was on main; the owner changed it, because each look started git 5 times, about 10 a minute for each work under way, and the number need not be live (data: `research/works-changes-look-counted.md`).
- replaced: Counting what the work's worktree holds uncommitted, files git does not track included, was on main; the owner changed it, because each look then read git's configuration and compared the worktree, and he reads only the numbers (data: `research/works-changes-look-counted.md`).

### decision a-write-from-outside-a-work-is-no-step-of-its-history
A work's history, as the engine gives it to the page and the command line, holds no write from outside the work as a step: such a write is a version of its block.
- replaced: Every write of a block being a step of the work's history, a write from outside the work too, was on main; the owner changed it, because nothing read those steps, and the work of a project's root would have them as most of its history.

### decision the-page-reads-a-works-history-by-part
The page reads a work's history by part: the latest 50 runs first, and the 50 before the oldest read at each press of the owner's.
- replaced: Reading the whole work at every change that named it was on main; the owner changed it, because whatever grows for as long as a work runs is read in bounded parts (principle what-grows-is-read-in-bounded-parts).

### decision the-step-tab-reads-the-run-it-shows-by-itself
The Step tab reads the run it shows whole from the engine, whatever its age, with the new sessions it began and the versions it wrote.
- replaced: The Step tab drawing the run from the work's whole page, and the page working out from every step which run began each new session, was on main; the owner changed it, because the work's page of a work that never ends grows for as long as it runs.

### decision a-sections-earlier-versions-are-read-a-page-at-a-time
The page reads a section's earlier versions a page at a time, the latest first.
- replaced: Reading every version of a section, and every version of the words of a cell the card names, each by a request of its own at each read of the work, was on main; the owner changed it, because what a work that never ends writes grows for as long as it runs.
- replaced: Reading the words of a cell the card names a page at a time by a route of their own, and every other cell's words whole with the work's page for Agents, was on main; the owner changed it, because an item has one conversation, read a page at a time, which holds every cell's words.

### decision what-a-work-did-is-read-a-page-at-a-time
The page reads the runs of a work that did something a page at a time, the latest first, the first page reaching back to the oldest the owner has not read.
- replaced: The Rounds section drawing every run from the work's whole page, and reading each batch's answer by a request of its own, was on main; the owner changed it, because the architect's work never ends.

### decision a-works-usage-is-worked-out-by-the-engine
The engine works out a work's usage: its totals and rows over its life kept as its rounds begin and end, its time and context read over the recent span alone, and its sessions a page at a time.
- replaced: Working the usage out from every run, round, try, ping and fork of the work at each read was on main; the owner changed it, because the root's work never ends, and nothing read again and again may grow with its life.
- replaced: The page working the usage out from every round the work's page sent was on main; the owner changed it, because the work's page of a work that never ends grows for as long as it runs, and its line of time would draw its whole life.

### decision the-system-views-long-lists-are-cut-by-the-engine
The engine gives the System view's lists of merges, cancels, items added, rounds sent back or failed, costliest works and what went past its line, each cut to its first 50, with its count and sums.
- replaced: Sending every list of the span whole, for the view to count and sum, was on main; the owner changed it, because the merges, cancels and items added grow with the project's life, and the architect's work never ends, and nothing read again and again may grow so.

### decision the-system-views-part-of-a-work-is-carried-on-from-the-part-before
The System view's part of a work reads its runs, calls, slots, pings, forks, processes left, CI readings and stops from what is new since its part before, stops from the run its last moment is in.
- replaced: Working them out from every run, call, ping, reading and moment at each change of the work was on main; the owner changed it, because the part is worked out again at every change, and a project's root never ends.

### decision a-read-of-the-system-view-takes-of-each-part-what-its-span-can-show
A read of the System view takes of each work's part only what its span can show, halving from the span's start each list kept in time order, and the stops and stretches by their latest end so far.
- replaced: Passing over every entry of every work's part at each read, whatever the span, was on main; the owner changed it, because the root's work never ends, and nothing read again and again may grow with its life.

### decision a-read-of-the-system-view-visits-no-work-that-ended-before-its-span
A read of the System view visits the parts of works going on and of works whose part reaches its span, and no other; works whose waits are not known are counted among those.
- replaced: Visiting the part of every work the driver holds, every merged and cancelled work of the installation's life among them, at each read was on main; the owner changed it, because the root's work never ends, and nothing read again and again may grow with its life.

### decision the-system-views-all-time-is-read-as-the-owner-picks-it
The System view reads "All time" once as the owner picks it, and again only as the owner picks it again; its line says when it was read, and the Now part reads the week under way as changes come.
- replaced: Reading "All time" again as changes came, at most once a minute, was on main; the owner changed it, because each refresh reads the installation's whole life and grows slower over the years.
- rejected: an agent proposed keeping each work's totals per week as weeks close, by the page's own week starts; the owner rejected it, because it is a new kind of record kept per work.

### decision a-works-summary-reads-its-whole-life-from-the-tally
A work's summary reads what covers its whole life, what it spent, its rounds sent back and each cell's runs that finished, from what the driver keeps as the work's records grow, not from every run.
- replaced: The summary working these out from every run, round and call beside the rounds at each change of the work was on main; the owner changed it, because the summary is read at every change, and the work of a project's root never ends (data: `research/summary-from-the-tally-measured.md`).

### decision a-bar-of-a-work-that-never-ends-is-read-from-its-span
The bar of a work that never ends reads what ran and what the engine held back for the host from the start of its span on, through what the driver keeps of the work as its records grow.
- replaced: The bar reading every round, call, hold and moment of the work at each change of it was on main; the owner changed it, because the bar is read at every change, and the work of a project's root never ends (data: `research/reading-the-records-measured.md`).

### decision a-part-of-a-works-history-reads-its-own-runs-from-the-tally
A part of a work's history is read back from its cut over its steps; it and one run read their runs' rounds, calls, tries, fills and sessions as the driver keeps them, and number versions by halving.
- replaced: Placing every step, and reading every round, call, try and fill of the work, for each part and each run, and counting a round's session and numbering a version over the whole work, was on main; the owner changed it, because these are read at each change, and a project's root never ends.

### decision a-page-reads-the-versions-of-the-blocks-it-can-show-alone
A page of a block's versions reads its own, a history part those its runs started from and its writes wrote, and a run's page those of its writes, each with its meaning read back.
- replaced: Reading the versions of every block of the work through a walk of its flow for each such page was on main; the owner changed it, because these pages are read at each change, and the versions of a work that never ends grow for as long as it runs.

### decision what-a-page-is-told-of-a-cells-words-is-kept-as-they-are-written
Which versions are a cell's replies, which are the messages of its words and which words its cell was told, a page reads from what the driver keeps of each words block as the work grows.
- replaced: Reading every write, finish and start of the work's words blocks for each page was on main; the owner changed it, because these pages are read at each change, and the words of a work that never ends grow for as long as it runs.

### decision whether-a-message-is-read-is-read-from-what-bears-on-it
Whether the owner has read a message reads its latest mark and the owner's latest words to its cell from the records' index, and what is new reads the card and replies the driver keeps.
- replaced: Reading every mark and every later write of a reply's block for each message, and every version of the card's blocks and every reply for what is new, was on main; the owner changed it, because these are read at each change, and the work of a project's root never ends.

### decision no-read-of-the-items-waits-for-what-a-work-changed
What a work changed is held in memory alone, worked out again after a start once the engine has written the repository's commit-graph; no read of the items waits for it.
- replaced: Each read of the items waiting for every item's first look was on main; the architect changed it for the owner, because after a restart the items page then answered nothing for about 8 minutes (data: `research/restart-looks-measured.md`).
- rejected: an agent proposed keeping each work's change size in the database; the architect rejected it for the owner, because it is a new kind of data kept for good, which later changes of the computation must handle, to save about half a minute of git after a start.
- rejected: an agent proposed leaving the project's repository unwritten and only keeping the results in the database; the architect rejected it for the owner, because the slow walk would stay and grow slower as main grows.
