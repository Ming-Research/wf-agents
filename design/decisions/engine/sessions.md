# Sessions

When a line of a work goes on in its session of the agents' program, what a session starts with, how sessions are kept warm and compacted, and how a session is forked.

### decision each-line-begins-its-own-session
No line's session is forked from another line's, or from a session of another work: each line begins its own session.
- rejected: an agent proposed forking the other lines from R0's session once it had read the tree, as the design had it; the owner rejected it, because no fork was needed yet.
- rejected: an agent proposed forking the plan's reviewer from R0's session, as the old tree had it; the owner rejected it, because a line one level above its item cannot be forked from the session of a lower line.
- rejected: the owner proposed keeping a session that holds the whole tree, and forking it to pick the entries for each work that starts on the same tree; the owner rejected it, because a larger project's tree would overflow that session, and the research would lose the reading R0 leaves in its own.

### decision a-session-is-compacted-at-the-installations-number
All programs share `new_session_at` per level. A line with `anew_at_limit` starts fresh between runs only at that limit. Otherwise the session continues through compaction.
- replaced: A separate limit for each program was on main; the owner changed it, because switching programs also changed whether the architect had to read the project again.
- replaced: One number for compaction and a fresh session was on main; the owner changed it, because a model can compact its session without making the architect load the project again.
- replaced: A limit lowered to a level worked out from the history of the line's own sessions was on main; the owner changed it, because judging by history is for watching the system's health, and the limit is the owner's number.
- rejected: an agent proposed starting a line's session anew earlier, since each call of a round reads its whole context from the cache; the owner rejected it, because a large session is normal, and how the program calls its tools within a round is not the system's concern.
- replaced: The engine starting a new session for a session past its size was on main; the owner changed it, because the line then went back to its loading cell and through many cells again, while a compacted session goes on in its own cell.
- rejected: an agent proposed keeping the number in the agents' program's own settings file; the owner rejected it, because there the engine could not see the number and the page could not show it.
- replaced: The number named `sessions.context_limit` was on main; the owner changed it, because the name no longer said that it is where the program compacts the session.
- replaced: One number for every level of a program was on main; the owner changed it, because the models' windows differ, Codex's `gpt-6.2-astra` and `gpt-6-luna` holding 272,000 tokens, and the number the page shows should be the one in force.
- rejected: an agent proposed compacting the architect's session, with K1 reading the project again; the owner rejected it, because that reading would be hidden in K1's task, off the chart, and the line should not be compacted without end but begin a new session at the limit and go through L1 again.

### decision the-projects-files-as-the-work-has-them
A session's system prompt is made as it starts, from the project's files as they are in the work's worktree, never through a link, and kept with the session; the program reads none of them itself.
- replaced: The program reading the worktree's guide by itself, besides what the engine gave it, was on main; the owner changed it, because the guide was then in the context twice.
- rejected: an agent proposed reading the guide and the constitution from main only, so that no work changes the rules of its own agents; the owner rejected it, because these files are protected and his to change, and when they are changed on a branch they are most likely meant to hold there.
- replaced: The guide as a datum every agent cell watched, so that a session open when it changed was told of the change, was on main; the owner changed it, because the guide is part of the system prompt and not a block, and as a block it brought a series of faults.

### decision the-address-is-emptied-from-the-programs-record
As the engine starts, it empties the account's address in Claude's record in the program's directory, and keeps the account id.
- rejected: an agent proposed giving every start made-up account identifiers so that the program finds no address; the architect rejected it for the owner, because every request would tell the service a false account id, with an effect on the account that is not known.
- rejected: an agent proposed a relay of the engine's between the program and the service that strips the address; the architect rejected it for the owner, because every model call would pass a new part that holds the account's token and whose faults stop every work.

### decision a-fork-says-the-block-it-answers-in
A fork asked a question writes its answer in a text block of its session's return, saying there why it has nothing to point out; where it wrote none, the tool says why and the command line says so.
- replaced: A fork asked with no block to write its answer in was on main; the owner changed it, because "say why where there is nothing to point out" had no place to be said, and two forks of one work returned only an empty list of what they dealt with.

### decision a-fork-goes-on-from-the-records
A fork is recorded as begun before its program starts and its stream is kept as it comes; an unended fork's spend is recorded as the engine starts; no fork begins once the engine is to stop.
- replaced: Recording a fork's spend only once it ended, with nothing kept of its beginning, was on main; the owner changed it, because the engine's end lost the spend and the answer of a fork under way, and a spend recorded as less than it was shows the owner a cost that is not true.
- rejected: an agent proposed the engine keeping the forks under way in memory, `stop` waiting for them and `stop --now` cutting them; the owner rejected it, because a fork's spend is still lost where the engine is killed or crashes, and `stop --now` waits a few seconds more.

### decision a-fork-holds-its-sessions-line-only-where-it-begins-at-the-sessions-end
A fork begins at the asked round's last message, or a resent round's earlier one, where it can and the session or work goes on; it holds its session's line only where it begins at the end.
- replaced: A fork holding its session's line for its whole run, and refused where a round or a ping of the line was under way, was on main; the owner changed it, because the architect's session is under way almost always, so a fork of its rounds could never be asked.

### decision a-fork-compacts-at-its-programs-most
Forks and lines that start fresh ask the program to delay compaction where it can. Codex keeps its model policy and Claude takes its maximum.
- replaced: Giving Codex the largest setting was on main; the owner changed it, because Codex caps it at the model's own limit and the setting hid which policy applied.
- replaced: A fork given its round's compaction point was on main; the owner changed it, because a round that ended near that point had the fork compact its session before its first request, so it answered from a summary (data: `research/fork-before-compaction.md`).
- rejected: an agent proposed giving a fork its round's point plus a fixed margin; the owner rejected it, because it is one more number to set and the engine does not know each model's window, so a margin either passes the window or still compacts first.
- rejected: an agent proposed giving a fork its round's end context plus an estimate of the new messages; the owner rejected it, because it needs an estimate of tokens and the program's own count differs from the engine's record by about 20,000 in the case that showed the fault.
