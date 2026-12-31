# The batch branch

A batch joins finished works on one branch and lands them on main together. The branch is what lands: main moves to its last commit.

- It starts at a commit of main, the base. `git log --first-parent <base>..HEAD` lists what it holds, the latest first.
- First comes one merge commit for each work: the works that merge cleanly, then those that conflict, each in the batch's order. Its first parent is the branch, its second the work's head as it was handed in. Its subject is `Merge W<work> (Item: <item>): <title>`.
- A merge commit settles the files in conflict and changes nothing else. Keep what both sides mean. Where they cannot both stand, its message says what was given up and why.
- After the last merge come the repairs. One commit mends one cause. Its message says what failed, why, and what changed, and has the line `Touches: W<work> ...` naming the works it touches, or `main` for a fault main has too.
- When main moves by another hand, its new commit is merged into the branch after the works, with the subject `Merge main at <commit>`.
- A commit that was handed in is never changed. A mistake in it, a merge included, is mended by one more repair commit.
- No repair changes a protected, temporary or expected file. In a conflict there, and in a repair of a file so resolved, keep every line both sides hold and add none that neither has.

To read it:
- how a merge was resolved: `git show --remerge-diff <merge>`. A merge that needed no resolving shows nothing.
- a repair: `git show <commit>`. All repairs together: `git diff <last merge> HEAD`.
- what a work is for: its item, by the number in the subject.
