# How many times a look at what a work changed starts git

A count of the programs the engine starts to look at what a work changed, before and after the look was made to happen
once for each new record of the work and to count only what the branch committed. It is evidence of that choice (decision
`a-works-changes-are-looked-at-once-for-each-record-and-count-only-what-it-committed`) and goes when the choice is next
looked at; it states no requirement.

## What was counted, and how

Each figure is the number of git starts that `crate::git::tests::starts::counted` sees while `Known::stat` (the look the
page's cache asks) runs, in the test `changed::tests::the_look_at_what_a_work_changed_starts_git_this_often` of
`crates/carry/src/changed/tests.rs`. The work has one commit of its own. A start is the same every run, so one run of
the test gives the figure and there is no spread. Before is the test on main at `03f1c7fac`, whose work had nothing
else in its worktree. After is the test on the work's branch, whose worktree also holds an uncommitted edit and a file
git does not track, which cost the look nothing.

| look | before | after |
|---|---|---|
| first look, at a head not seen | 8 | 4 |
| the next look, at the same head | 5 | 1 |
| the list of files after a look | not counted | 0 |

Before, a look started git to read the repository's configuration twice, to read the branch's commit, to compare the
branch point with the worktree, and to list the files git does not track. After, it reads the branch's commit and, for a
head not seen, finds the branch point and the lines of the committed difference; it reads no configuration and no
worktree. The list of files and a file's diff read the head the last look recorded, so they start no git to read the
branch.

## What the page did with it

Before, the page's cache looked again whenever a work with a round or a call under way had gone 30 seconds since its last
look. That is 2 looks a minute for each such work, 5 starts each at the same head: about 10 starts a minute for each work
under way, and about 160 a minute for 16 works, whether or not the work had a new record.

After, the web test
`routes::kept::a_work_under_way_is_looked_at_for_each_new_record_and_never_for_time_passing` reads the page across three
of those bounds with the work under way and gets no further look: 0 starts a minute for a work with no new record. A
new record gives exactly one look: 1 start at the same head, 4 at a new one.

## Not measured

How long a start takes on the owner's machine: the counts say how often git is started, not how much of the machine it
uses.
