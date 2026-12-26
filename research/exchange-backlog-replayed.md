# Which recorded exchange stops a backlog rule would keep

Question: the engine had recorded six releases of a stopped exchange of agent messages. Which of them would still stop
if only a round that dealt with messages counted toward the limit, and only where the message last counted (at first
the message held) was written after the line was first given that round's messages, in that round or an earlier one?

Method (2026-12-26): the runs, finishes, put-in messages and message places of the six works were read with `query`
from `started`, `finished`, `basis`, `put_in`, `written`, `exchange_releases` and `moments`. A script replayed the
counting of `exchange_runs` (crates/decide/src/walk.rs) over them at every finish before the release. It is a
reimplementation, not the engine. Its check: under the rule in force at each release it stops all six works at the very
message the release names.

Two rules were in force. Before commit b746dea220 (PR1030, 2026-12-23 16:21 UTC), a run that began with messages or
tool results as well as other work did not end the row. Since then any other work ends it.

| Item | Released (UTC) | Message held | Stops under the rule then | Under the rule since PR1030 | With the backlog rule |
|------|----------------|--------------|---------------------------|-----------------------------|-----------------------|
| #930 | 12-21 21:40 | 3545 | yes (before PR1030) | no | no |
| #1814 | 12-23 13:51 | 1498 | yes (before PR1030) | no | no |
| #1778 | 12-23 14:13 | 1724 | yes (before PR1030) | no | no |
| #1831 | 12-23 15:52 | 779 | yes (before PR1030) | no | no |
| #2000 | 12-25 03:33 | 482 | yes | yes | no |
| #2028 | 12-26 11:54 | 816 | yes | yes | no |

With the backlog rule none of the six stops at any finish before its release. The longest count it reaches is 0 for
five of them and 1 for #2000, under a limit of 3.

In #2028 the held messages 816, 932 and 935 were all written before the line was first given the batch of the latest
round that dealt with messages: count 0. In #2000 the held message 535 was written after the line was first given the
earliest batch of the row (place 222), and that is the only link: count 1.

A first version of the rule, which also counted a round that dealt with nothing, was replayed to counts of up to 2. It
was dropped, because a batch handled over several rounds that ask for tools then counts once for each.

Limit of the result: it covers these six works only. It says nothing of works that would have stopped under another rule
and did not.
