# Catching up with main

How a work keeps up with what merged into main while it goes on: its branch takes main in, or, of a work with no branch, its directory follows main.

### decision a-run-that-changes-the-code-takes-main-in
In batch mode the first writing run and a recall take main in, while in lot mode each marked cell takes it in on its first run and only tries it on later runs.
- replaced: Taking main in during research and trying it on later runs in all projects was on main; the owner changed it, because repeated merges rebuild the work and keep its reviewers waiting.
- replaced: Merging main as each run of such a cell starts was on main; the owner changed it, because main came in too often: of 32 checks that rebuilt over 1,000 Lean modules, 22 did so for a merge of main.
- replaced: Keeping a work on the main it started from until the check before its merge was on main; the owner changed it, because a work kept close to main up to the last moment merges more often and is reworked less.
- rejected: an agent proposed pinning the main a work starts from, or recording only the commit it started on; the owner rejected it, because a conflict found only at the merge costs the most.
- replaced: Having only the cells that change the code take main in was on main; the owner changed it, because the first reading of the design tree must read it as main has it, and a work that never took main in ended in a conflict.
- rejected: an agent proposed taking main in only at that first reading and before the merge, so that the implementation does not merge round after round; the owner rejected it, because it is not that frequent, and a merge left for later must still be made and reviewed.

### decision an-engineer-merges-main-only-where-it-must
An engineer takes main in for a conflict or a change it needs, and before the first review in lot mode alone.
- replaced: Every engineer merging main before review was on main; the owner changed it, because a batch can resolve conflicts together without making each work build main again.
- replaced: Leaving engineers to merge main whenever they chose was on main; the owner changed it, because 30 works took main in 189 times in a day, 130 of them by their engineers, and each merge could mean a rebuild of an hour.

### decision a-work-that-follows-main-has-no-branch
A work whose lines follow main has no branch: its directory stands at main's head on no branch, and before each new run of such a line the engine moves it to main's head, with no merge and no commit.
- rejected: an agent proposed giving the architect's work a branch, made by the act `start`, that takes main in before each run, as an engineer's work does; the owner rejected it, because that branch would gain a merge commit each time main moved, for as long as the architect runs.
