# The walk

What decides, from a work's records and the flow, which cell runs next, and what holds a work where it stands.

### decision the-walk-goes-from-the-first-cell
Each time something happens to a work, the walk goes through the cells from the first, enters the first that something new runs, whoever wrote it, and does not store where the work stands.
- replaced: Rows back drawn as routes of the state chart, with the rules for sending a work back kept outside the chart, was on main; the owner changed it, because then a refused approval is only something made stale and a new walk from the start.
- rejected: an agent proposed a work as its products alone, with no cells and no position, its next step worked out from what is missing or stale; the owner rejected it, because he shapes the flow with cells, as by adding a review after the design, and products would carry the state machine anyway.
- rejected: an agent proposed that a cell that runs again makes every cell after it stale; the owner rejected it, because only a changed input a cell depends on makes it stale, and an output that did not change runs nothing after it.
- replaced: A cell run only by later cells' writes waiting while a later cell before the next gate was due was on main; the owner changed it, because P1 and P2 reviewed a plan R2 had a better way for, and a second look costs a fraction of a first (data: `research/a-review-looks-again-for-less.md`).
- rejected: the owner proposed running as a batch every cell that had something new when the batch began, then the next batch from what they wrote; the owner rejected it, because the records alone give the same with no batch recorded, and what a cell of the pass makes new runs in that pass.
- rejected: an agent proposed that the maker answers only once every review of what it made has seen its latest version; the owner rejected it, because the rules have only reads, writes and the runs that reads bring, and a condition made for reviews would be a new mechanism.

### decision conditions-and-preconditions
A cell whose condition does not hold is passed, what it wrote still counting; a precondition holds the work at its cell, unless only a source outside the work makes it hold and the cell has run.
- rejected: an agent proposed that what a cell wrote no longer counts while the walk passes it; the owner rejected it, because a cell that is not run leaves what it wrote valid, and only a veto, such as his refused approval, voids something.

### decision a-test-may-wait-for-the-owners-answer-about-what-it-reads
A named test of the kind `answered` holds where the owner answered a cell's question, asked after the latest version of each block the test reads, with the option the test names.
- rejected: an agent proposed that the cell to run once the owner answers require only that every question have an answer, as the study's conclusion does, its act reading the option taken; the owner rejected it, because a version written anew without asking anew, or one refused, could then go on.

### decision meaning-told-by-the-writer
A choice or list changes meaning when its value changes; prose when its writer says so, over the version its round was told; an empty text over none or empty, or an empty added entry, says nothing.
- rejected: an agent proposed taking every new text of a block as a change that runs the cells after it; the owner rejected it, because a mechanical comparison would run everything after a reworded text again.
- replaced: Writing a version handed in as changing nothing in meaning over the version it mends was on main; the owner changed it, because the cells that had the old version would then be taken to have the new one.
- replaced: Taking every text written empty as a version with a meaning of its own was on main; the owner changed it, because it woke cells for nothing: a dialogue or words nobody asked for, written empty, ran the cells that watch them.
- rejected: an agent proposed that the engine not record such an empty write as a version when it takes the return; the owner rejected it, because the record would no longer show that the cell wrote it, and a later reader could not replay it by the rule of that time.

### decision every-way-round-has-a-limit
Each of these has a limit at which the work waits for the owner: the sends back of a cell by one sender in a row, the returns of its run sent back, and its runs in a row that only ask for calls.
- replaced: Recording and reporting counts of a work's loops, with nothing limited, was on main; the owner changed it, because a loop that spends nothing but keeps going round still needs a limit or a count.
- replaced: Counting all of a cell's ways round together, whoever sent it back, was on main; the owner changed it, because a work stopped at five send-backs from three different reviews, each mended in one round (data: `research/send-back-per-judge-measured.md`).

### decision the-limit-of-calls-is-the-line-of-the-cells-history
A cell's runs in a row that only ask for calls are limited by the line of the history of such rows, the cell's own or the flow's, recorded with each return; the flow's limit stands till then.
- replaced: A limit of calls written in the flow, the same for every cell, was on main; the owner changed it, because the number was chosen and not measured, and each cell's own history says what is usual for it (data: `research/line-past-extremes-measured.md`).
- rejected: an agent proposed no limit of calls where the history is too short to draw a line; the owner rejected it, because the loop of a new project would then have no limit.

### decision dependencies-reach-the-walk-as-a-datum
The walk learns whether the items a work depends on have merged or been cancelled only from versions of `dependencies`, which the engine writes from outside; no test of the flow reads another work.
- rejected: an agent proposed a named test that reads in memory whether the items the work depends on merged; the owner rejected it, because then a replay of the work's records could not reach the same decision.

### decision the-deciding-code-reads-the-whole-records
The deciding code reads a work's whole records each time it decides, and keeps no reading of them beside the records.
- rejected: an agent proposed a reading of the records kept and added to as each record comes; the owner rejected it, because the deciding code stays a function of flow, configuration and records alone, and a kept reading is a second state that must agree with them.

### decision a-work-is-ended-only-when-no-round-of-it-is-under-way
A cancelled work, one merged outside the engine or one whose merge landed has ended only once no run of it is open and no round is under way; until then the first two show as moving and take no pause.
- replaced: Ending a cancelled work at once, the round being stopped finishing after, was on main; the owner changed it, because ended should mean that nothing of the work is running, in the walk, the reading and the release of the workspace alike.

### decision a-landed-merge-ends-the-work-as-merged
A work whose merge request is known to have landed on main has ended as merged once its open runs are abandoned and no round is under way, whatever became of the merge round.
- replaced: Ending a work as merged only when its merge round finished was on main; the owner changed it, because a merge round that failed after the merge landed left the work open, main's new head ran the cells before it again, and neither a cancel nor a merge outside the engine could end it.

### decision a-work-at-its-last-cell-waits-for-the-people-who-write-what-runs-it
A work at its last cell, which nothing new runs, waits for a new version of a block that runs it where a person or an outside source writes that block; it is stalled only where cells alone write them.
- replaced: Calling such a work stalled whoever writes the block was on main; the owner changed it, because a precondition that people make hold is a wait for them, and the page should say the same of this, naming the block that would run the cell.
