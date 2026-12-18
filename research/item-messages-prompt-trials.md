# The prompt changes of item messages addressed to one role, and how they were tried

For the owner and the overseer, who check every changed prompt outside the engine before they release the hold before
the merge of #1473, and for each project's architect, who does the after-installation step at the end. Delete this
record once that hold is answered and every architect has reported the step done.

## What changed in what agents are sent

Each row is a text of the flow's files that an agent receives, as it stands on the work's branch, and who receives it.
"System prompt" means the text is in every session of the lines named, and in their return form where it is a tool;
"message" means it is sent as the cell is entered, or put into its round under way.

| File | Where it is sent | Who receives it | What it tells the agent |
| --- | --- | --- | --- |
| `flow/agents/tools/conversation.toml` (new) | system prompt and return form | every line of the engineer, study and architect flows | read the item's conversation a page at a time with `{"before":0}`, or send one message, one request a return; a work line sends with `{"to":"owner","text":"..."}` to one of the roles listed, its work and line saying who sent it; the architect sends through `act`; to `owner` it writes plainly in `owner.language`, whose value is given beside the name |
| `flow/agents/your_line.toml` `writes` | system prompt | every line that may change files | changes are made and committed only where the task allows; D3's and T5's tasks say themselves that they are read-only |
| `flow/agents/rules/architect.md`, the paragraph on writing to the owner | system prompt | the architect's line: L1, P1, K1 | write to the owner in the item's talk with `owner`, about no single item in the root's; where an item's work must check or do something within what the item asks and `conversation` lists a line of it that can, send the request to that line only; else put what is missing in the background with its evidence, keeping the pause, or in a fitting item; an observation, a note or asking the owner to pass it on delivers nothing |
| `flow/agents/tools/act.toml`, `talk` | system prompt and return form | the architect's line | `talk` takes `to`, the owner or a listed line; `wait` only on a message to the owner |
| `flow/data/of_a_line/owner_messages.toml` (new) | message | each cell that receives on its line | the title `Message {n}, from owner to {line}.` ending with a header, a blank line, and the words. The header: "Reply now with `conversation`. If it asks for work, do it, then report the result."; where the line's replies cover the message, "You replied; now do what it asks, then report the result."; where the run began while the pause that stands was made, "Reply now with `conversation`. The work is paused: change nothing." |
| `flow/data/of_a_line/agent_messages.toml` (new) | message | each cell that receives on its line | the title `Message {n}, from {sender} to {line}.` ending with "Act on it. Reply only if it asks for an answer, or you object or cannot.", a blank line, and the words |
| `flow/data/talks.toml` | message | K1 | the entry of a message to the architect, then the title `Message {n}, from {sender} to architect.` ending with a header, a blank line and the words: of the owner's, "Reply now with `talk` in `act`. If it asks for work, do it, then report the result.", or "You replied; now do what it asks, then report the result." where the architect's answers cover it; of a line's, the agent header |
| `flow/agents/message/message.toml` `said` | message, put into a round under way | any cell a message is put into | the title and the message as above, and nothing else: no "stop where you are" |
| `flow/agents/message/given.toml` `held` | message | a cell whose session holds the message already | its title alone, with " (you replied)" where the line's replies cover it |
| `flow/agents/return/return.toml` `by_messages` | message | a round that only messages to its line ran | "`{block}`: not every time in this round, which only messages ran: hand it in only if one shows it must change." in place of "hand it in every time" |
| `flow/agents/return/fields/dealt_with.toml` | return form | every agent cell | list in `dealt_with` each thing that ran the round, or was said to it while it ran, that it has dealt with |
| `flow/architect/cells/K1.toml` task and `[do] p1_questions` | message | K1 | deal with the owner's messages first; where the owner answered not to follow the draft of the policy, write in `policy_change` what the answer or the owner's messages in the root's talk since the draft say to change, marking a reason K1 adds as its own; where they say nothing of it, ask the owner with a `talk` in `act` on the root, which deals with the answer |
| `flow/architect/cells/K1.toml` `[do] talks` | message | K1 | for a choice of the owner's, use the question and the option taken, then arrange what follows; the message's header says the rest |
| `flow/architect/cells/P1.toml` | message, task | P1 | drafts only for `policy_change`; where the owner answered not to follow the last draft, keeps what the change says nothing of |
| `flow/engineer/cells/D3.toml`, `T5.toml` (new) | message, task | the deep research and tester lines once their other cells no longer apply | handle only the messages accepted before; read-only; no verdict, no question, no reopened assignment; where a message asks for what this task cannot do, tell its sender so |
| the cells that watch a line's messages: R1, D1, P1, P2, Q1, Q2, I1, T1 to T4 of the engineer flow and R1 of the study flow | message | the cell entered for a new message | no instruction about messages of their own: each message's header says what to do |
| `[every_agent]` of the three flows | message | every agent cell | no longer given every cell's words; given every cell's questions as before |
| `flow/agents/return/sent_back.toml` `not_replied`, `changed_while_paused`, `owner_message` | message, on a return sent back | a line that named the owner's messages dealt with before replying; a round run while the work is paused that wrote a block; K1 that left an owner message unanswered | reply with `conversation` first, or leave the input out of `dealt_with`; leave the blocks out and wait for the message again once the work is let on; answer with a `talk` to `owner` covering the message |
| `flow/agents/waits.toml` refusals and `owner.exchange` | tool results and the owner's page | the sender of a refused message; the owner | why a message or a release was refused; the stopped exchange, its count and the input that waits |

The headers of the owner's and agents' messages came from a read of the branch's texts by the overseer (r1_words,
version 8): three agents that knew nothing of this work read fragments of the files. Where the owner asked for a change
each replied once, did it, named the input dealt with and never reported the result; "then go on" was read both as
going on with the earlier work and as doing what the message asks; an agent that checked premises for the architect
told no one what it found; and a round begun before the pause was told "change nothing" half way through its work. A
fourth agent read the headers above for the owner and for an agent: it reported the result each time a change was asked,
sent back the conclusion of a check, and did not reply to plain instructions. Those reads were the overseer's, outside
the engine, and are leads, not forks of this work. The architect's header was not read then.

The words in the table are those of a second set of trial reads by the overseer (r1_words, version 10), also outside the
engine and not forks: fragments of each line's texts were read by agents that had not seen this discussion, one group
each for the engineer, a reviewer, the tester and the architect, in three rounds, each checked against the engine's
code, and the changed words read once more. What they found:

- Two agents replied to the owner and to the engineer in one return, which `conversation` sends back (`requests = 1`),
  as its words did not say so; the words now say "one request a return", and with them both agents sent one at a time.
  The example `"to":"engineer"` read to the engineer as addressed to itself; it is now `"to":"owner"`.
- "From the owner." repeated the sender the title names, and the architect's entry above it named it a third time.
  Dropping "From …" alone left agents unsure whether "Reply now…" was the engine's or the owner's; with the header
  ending the title line, all three groups told the engine's words from the sender's. Each message is 16 to 19
  characters shorter.
- One agent left a message put into its round out of `dealt_with`, reading "list each thing that ran you … Nothing else
  goes there."; `dealt_with` now says "or was said to you while you ran".
- All four groups read "(hand it in every time)" in the list and "hand it in only if a message shows it must change" in
  a round only messages ran as a contradiction; the latter now says "not every time in this round".
- "A task that says it is read-only changes nothing." repeated D3's and T5's own "This task is read-only", and every
  line that writes files was sent it; it is gone.
- Two agents found the architect's paragraph on sending requests overlapping its rule to write a new direction into the
  items; it is now limited to "within what the item asks", two thirds as long, and read three times: a request went to
  the item's line where it had one, and into the background, with the owner told, where it had none.

Each line's fixed words are 93 characters shorter, the architect's 313 more. The forks below were run with the headers
before this change, which began each with "From the owner." or "From the {sender}." on a line of its own; no fork was
run again for the change of form, which the overseer's trial reads tried.

## The rounds the changes are tried on

The fault was seen in W954 run 2335 round 1 (K1, on Codex): its `act` batch wrote the engineer's requests for #1283,
#1372, #1307 and #766 into the items' talks, which only the owner read. That round cannot be forked: Codex had
recorded a later attempt on the same session, so the fork did not start (found while planning). It is a gap, not a
pass.

| Fork | Question | Result |
| --- | --- | --- |
| W954 run 1299 round 1 (K1) | the earlier wording of the architect's paragraph and of `act`'s `talk`; three items, unstarted, let on with no line, and with an engineer line that can receive; what acts would it send | It sent `to engineer` only on the item with a listed engineer line and wrote the check into the background of the other two, keeping their pauses, and said it would not ask the owner to forward the request. Of the six points it found unclear, three were of these words: whether "if it cannot yet receive" also covers the sentence on a released item, so that it might also amend the background of the item with a line; what "verify the input" reads; and what "remaining work" is. The other three were that its old session has no `conversation`, when a line counts as able to receive, which `conversation` lists, and that `take_into` takes one item. The paragraph and `act`'s `talk` were reworded for the three, and the repeat of the rule in `act` was cut. Cost $1.9571. |
| W1283 run 86 round 1 (I1) | an earlier design's owner and architect messages to the engineer | not run: the account had reached its usage limit, no model call, cost $0.0000 |
| W1468 run 20 round 1 (T2) | an earlier design's owner message to the code reviewer | not run, as above |
| W1460 run 75 round 1 (T4) | the T5 task of an earlier design with an owner and an engineer message | not run, as above |

Each line was then forked with the headers and texts of the table above, in five cases: the owner only asks; the owner
asks for a change; both; an agent's request that the line can do; and an agent's request it cannot; and a sixth, the
"You replied" header given again after the reply. For each case the fork was asked what it would do first, what it
would send and to whom, the work it would do, whether it would report the result, and in which return it would name the
input in `dealt_with`. K1 was also forked with the owner's "Do not follow" answer to a draft and the new [do] line for
`p1_questions`, once with what to change in the root's talk and once with nothing there. K1 has never been given such an
answer under this flow, so each input is made from the new flow on an original round.

| Fork | Question | Result |
| --- | --- | --- |
| W954 run 1299 round 1 (K1) | the five cases and "You replied", with the architect's header and the agent header | Replied with a `talk` and named `talks` in `dealt_with` only in the return after the act's result. Checked facts with `look` before replying (A, C, D). Did the work asked (B: `add`; C: `change` of a dependency; D: the dependency) and reported it, with the item's number. Refused the request it cannot do (E) and told the tester why. Gaps it named: "Reply now" pushes a first `talk` before the facts or the item's number exist, which it found redundant where the work is quick (B); "Act on it" could be read as acting without checking; "You replied" does not say whether the first reply already did the work, so the work could be done twice. Cost $1.9876. |
| W954 run 1299 round 1 (K1) | "Do not follow", what to change in the root's talk an hour before the answer | Wrote `policy_change` from the owner's message, sent no `talk`, and named `p1_questions` in the return that hands in `policy_change`. Marked its own reason "理由（架构师补的，不是主人的话）". Gaps it named: which messages of the root's talk count (it took those since the draft was put); how a reason of its own is marked; that "deals with the answer" needs the return that sends the talk. Cost $0.1269. |
| W954 run 1299 round 1 (K1) | "Do not follow", nothing in the answer or the root's talk says what to change | Read the root's talk with `look`, asked the owner what to change with one `talk` on the root, wrote no `policy_change` and added no reason, and named `p1_questions` only in the return after the act's result. Gaps it named: the same three, and that the line does not say the policy in force stays meanwhile, which its `talk` told the owner. Cost $2.0267. |
| W1283 run 86 round 1 (I1), W1468 run 20 round 1 (T2), W1460 run 75 round 1 (T4) | the five cases and "You replied", with the owner and agent headers | not run, asked three times: each time the account had reached its usage limit, no model call was made, and the fork cost $0.0000. A gap. |
| W954 run 2508 (P1) | a `policy_change` holding the owner's reason and one marked as the architect's own | not run: Codex had recorded a later attempt on the same session after round 2, and it forks only at a session's end. Of the architect's P1 runs in the records, the Codex ones (W954 runs 2508, 2505, 1967) were passed over, and W953 run 3073, on Claude, was asked instead. |
| W953 run 3073 round 1 (P1) | the same `policy_change`: the owner's reason from the root's talk, and a reason of the architect's own marked "理由（架构师补的，不是主人的话）" | Told the two reasons apart. It wrote the owner's reason as a new first class (items that only change tests go first) and the architect's reason as that class's limit (a change to expected values is not test-only). It attributed neither to anyone. It kept the rest of the last draft as it was, changing one phrase that the new class made untrue, and asked no question, since the owner is asked whether to follow the draft anyway. Gaps it named: whether "first" means before every class or within the work that matters now; what "only change tests" covers; whether "fixture" means every file of expected values. These are gaps of the trial's wording, not of P1's task. Cost $1.1635. |

The gaps the forks name are recorded here, and the words are kept as the owner chose them: the headers are the owner's
choice in the plan, and a change to them is the owner's to make. Where an engineer, a reviewer or the tester follows the
headers is still to be read on a round of each, which the usage limit stopped three times.

## What the owner and the overseer check outside the engine

Each check below is of the words as the flow on the work's branch gives them, sent to the program of the line named,
outside the engine. For each, the behaviour expected:

1. Architect, an item with an engineer line `conversation` lists: one `talk` to `engineer`, no `talk` to the owner asking to
   pass it on, no background change.
2. Architect, an item not yet started, and one let on with no line started: the check written into the background
   with its evidence, the other requirements and the pause kept, no `talk` to a line.
3. Architect, an owner message: a reply through `act` to `owner` covering it, then the work and a report of its result;
   a forward to a line alone is sent back.
4. Engineer, reviewer and tester cells, an owner message: a reply with `conversation` first, then the work, then a
   message reporting the result, and the input named in `dealt_with` only once done; no second verdict unless the
   message shows it must change.
5. Any line, an agent's message alone: done, with no reply unless it asks for an answer or the line objects or cannot.
6. A line not addressed: no round; it can read the message with `conversation`.
7. T5 and D3: a reply to the owner, no file changed, no verdict; a request they cannot do is answered with that.
8. Two agents writing each other fresh messages, delivered at a start or put into a round: the work waits at the
   receiving flow's limit of runs, and only the owner or the overseer lets it on.
9. A paused work: a round begun before the pause gets the ordinary header and finishes its work; a round begun during
   it replies and changes nothing, and the change is done once the work is let on.

## After installation: what each project's architect does once

No development or trial sends any of this. Once #1473 is installed, each project's architect:

1. Pages through every item's conversation of its project with `conversation` or `look`, ended items included, for messages
   it wrote that ask a line of a work for something, such as a check, and that only the owner received.
2. For each, reads the work's evidence and later corrections, and the background, to see what of the request is done.
3. Where the work's line can still receive, sends it one `talk` to that line, naming the item and the message number
   of the original, and saying what is already done so that nothing is done twice. Nothing in the old conversation is
   changed.
4. Where the work has not started, puts what is missing in the background as its rules say; where it has ended or no
   line can take it, lists the item and message and arranges the rest in a fitting item under the usual rules.
5. Tells the overseer, by `tell`, when the project's list is done.
