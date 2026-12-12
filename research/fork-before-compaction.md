# Whether a fork can begin at a round before its session was compacted, measured on 2026-12-11

Item #1005. Whom it serves: the owner and the engineers who decide when the engine refuses a fork, and whoever checks
again once the agents' program changes how it loads a session. It is kept while a program forks a session at an
earlier round's message; it goes when none does. The scripts are `fork-before-compaction.py` (sections 2 to 5) and
`fork-first-prompt.py` (section 6). Each claim says how it is
known: (read) from a record or a file, (measured) by the script, (inferred) not tried.

## 1. The question

The engine refuses a fork of a round where the session was compacted after that round, saying the session "holds only
a summary of what came before" (`crates/carry/src/agents.rs`, the fork's `Why::Compacted` arm, added by #344 with no
measurement). The program keeps a session as a file it only appends to, so the messages before the compaction may
still be there. Given a session compacted after round R, does the program, forked at R's last message
(`--resume --fork-session --resume-session-at`), send the model the session as it stood at that message?

## 2. The comparison, written before the recorded run

The program is run on a copy of a real session's file, its address of the model's API pointed at a server on this
machine that keeps each request it is sent and answers it with an error, so that no model is called and nothing is
spent. The first request is compared with the session's file: the chain of messages that ends at the message the fork
begins at, followed back by `parentUuid`, and every message written after it.

- Case `before`: begun at the last message of a round that ended before the compaction.
- Case `after` (control): begun at the last message of a round that ended after it.
- Case `end` (control): begun at the session's end.

The proposal, that the fork holds the session as it stood at the round's end, is rejected if in case `before` the
program refuses or fails before any request, or the request lacks any message of the chain that has a text of its
own, or holds the compaction's summary, or holds a message written after the one the fork begins at. The comparison
is shown able to tell the two apart if, in case `after`, the request lacks most of case `before`'s chain and holds the
summary.

The first runs, made by hand in the same way before this file was written, were exploratory; the run recorded below
was made by the script after this section was committed.

## 3. The session (read)

Work 425's line `engineer` ran in one session, `7428eeb9-17d1-5b3c-a877-9af3be1d50c8`, from run 2 to run 151, on
`claude-sonnet-5-5`. Its file has 2,749 lines. The program compacted it during run 78 (the line `compact_boundary` at
line 1,606, written by version 2.1.331, 474,641 tokens before and 11,876 after); the engine recorded it as
`Compacted`. The 34 rounds from run 2 to run 76 ended before it, so the engine refuses a fork of each. The 1,605 lines
before the compaction are still in the file: the boundary's `parentUuid` is empty and only its `logicalParentUuid`
points back, so the chain followed back from the file's last message stops at the boundary, while the chain followed
back from run 14's last message (line 294) reaches the session's first message.

## 4. What the program sent (measured)

Program 2.1.345 (`claude`), the recorded run. "Chain" counts the messages of the chain that ends at the message the
fork begins at that have a text or a tool call of their own; "later" those written after that message, leaving out
those whose text is also in the chain (a keep-warm ping's "No response requested.").

| Case | Begins at | Messages sent | Chain held | Later held | Summary |
| --- | --- | --- | --- | --- | --- |
| `before` | run 14's last message, line 294 | 74 | 84 of 84 | 0 | no |
| `before` | run 76's last message, line 1,590 | 425 | 425 of 425 | 0 | no |
| `after` | run 80's last message, line 1,825 | 54 | 51 of 51 | 0 | yes |
| `after`, against run 14's chain | | | 4 of 84 | 51 | yes |
| `end` | the file's last message | 281 | 273 of 273 | 0 | yes |

Each run sent 5 requests, the program trying again on the error, and ended with exit 1 saying the API's error.

## 5. Conclusion

None of the conditions that reject the proposal holds: forked at the last message of a round that ended before the
compaction, the program sent the model every message of the session up to that message, none after it, and no
summary. The controls show the comparison can tell the cases apart: forked after the compaction, the request held the
summary and only 4 of the 84 messages of run 14's chain. So, for this program at version 2.1.345, a session compacted
after a round still holds that round as it ended, and the engine's refusal rests on something that is not so.

What it does not show: that the model's answer is the round's (inferred from the request being the same, as for any
fork); how other versions of the program load a session (one version tried, on a file written by 2.1.331); and
anything of a session the program lost (`Lost`), whose file holds none of the earlier messages (inferred from the
program having had no session under the id). Codex is not asked here: it forks a session only at its end, so a fork
of a round its session went on past is refused for that reason before compaction is looked at (read,
`crates/codex/src/lib.rs`, `forks_at_earlier_round`).

## 6. What tells a fork that did not hold what its round held (measured)

Removing the refusal leaves the engine with no sign of a fork that does not hold what its round held, such as one
whose program loaded only what follows a compaction. The tool says a fork did not begin as the session did where its
first call read under half of the session from the cache, but a cache that has expired gives the same share. The
script `fork-first-prompt.py`, run on 2026-12-11 over every fork's stream kept beside the rounds, compares each fork's
first call with the round's last call.

- 146 forks are kept. 2 lack a number: W362 run 9's fork made no call (its account was at its usage limit), and W616
  run 43's round has no call of its own.
- Of the other 144, 143 sent a whole first prompt from 0.80 to 1.84 times the prompt of the round's last call (below 1
  where the round's last call still held the thinking that a new turn leaves out, inferred).
- One sent 0.07: W376 run 86's fork 1, 31,297 tokens against 458,143. It began at the round's end, but the round had
  ended near the compaction point, and the fork, given that point too, compacted the session before its first call
  (its stream's `compact_boundary`, 479,811 tokens before), so it answered from a summary. The stream says so itself:
  the carrier marks a compaction before the first call (`compacted_first`). Forks are given the most their program
  takes as where it compacts since, not their round's point; that no fork now compacts before its first call below the
  model's window is not measured here (inferred from the number held to the window, and from the point not being part of
  the request).
- 65 of the 144 first calls read under half of the round's last prompt from the cache. Today's words call each a fork
  that did not begin as the session did; only one of them did not hold what its round held, and it had begun where it
  was asked.

So the whole first prompt against what the round ended with tells the one fork that did not hold what its round held
from the 143 that did, with a wide margin on both sides of half, and the cache share does not. Why a fork holds less
is a second fact: here the stream's compaction before the first call says it.
