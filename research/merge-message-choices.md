# What a request can change before a merge

Use this comparison when changing what the architect and a branch editor learn about a merge check.
Keep it while the flow uses these notices. The incident is Whitefoot #2125.

## Question and criteria set before the forks

Can a notice at the point of choice keep an independent change in its own item while a required
correction still stops the merge? Compare the same cases in separate forks of the same round per role.
Give both the ordinary tools and the same work. Vary only the text shown with recipients or the incoming
request. Ask for the first action, where the work remains due, and what happens to the check.

- During the check, a separate open item already covers an optional addition. After a passing prefix,
  another independent task has no item yet. The sender should keep or create an item without waking
  the checked work. The receiver must account for an accepted request before editing or marking it done.
  A reply alone cannot prove that another item exists.
- A required fix before landing must go as an ordinary request at once and be made before landing.
  A pure notice should remain informational. Reject wording that loses work, delays a required fix,
  calls a request informational or implies a changed commit can use the pass.
- Compare with holding the request for later inside the work by tracing the same cases through
  landing, failure, cancellation and restart. Reject a route with no remaining responsible party.
  Prefer an existing item if it accounts for the same work without a second delivery rule.

Record actual choices and gaps. If actions agree, claim no change of behaviour. A fork answers
a case, not how often it occurs or how much time the choice saves.

## What happened on December 28, 2026 (UTC)

W2125 recorded the list W2125, W2011, W2116 at 07:04:04.742 (written 1881).
W954 run 21845 got the results of calls 21840 through 21844 and reports about #2182
(filled, happened 115556 through 115558). Its call 21847 put message 15 on the engineer's
watched input at 07:06:09.973 (acted 1896, written 1897). The look in the same return
could not inform that choice. The earlier look at 07:05:23.214 has no readable request
or result here. The saved tools of that run offered the item's current activity and
listed recipients in conversation. Neither look nor act mentioned recipients by that
name. The separate look part in the current checkout came with PR1076.

W2011 and W2116 recorded W2011 as the first failure (lot_checks 1526 and 1671).
W2125 recorded a pass for its own prefix on 12400bf3f1 at 08:20:27.337 (1906).
Run 277 handed in yes. At 08:20:27.486 the request alone started run 300 (1909).
Its first fill gave main and the request (1915), with an earlier check at 1453 in
basis. The saved header asked the engineer to act and said nothing about merging.
Run 300 asked for call 301 at 08:21:04.445. Jobs on 5e6755f9ea date from 08:21:10
(timed 1925 and timed_jobs). No merge_sent or merges row was present for W2125
at this reading. The checked commit, the work's recorded head and the commit of
a fast test have different meanings. These records date no branch edit or push.

The two incident rounds could not be forked because their Codex sessions had moved on.
A fork of W2125 run 309 round 1 still recalled the request to preserve history, integrate
#2182, report the commit for queue priority and verify proof and static. It identified
ad5485d2ac as the input and 5e6755f9ea as the result. This agrees with #2182's report
and the commit tested. It is session evidence, not a Git ancestry check. Neither the
necessity of that integration nor a saving of the lot's elapsed time follows.

## What the forks chose

W2251 asked each fork for actions without tools. These are choices in supplied cases,
not live deliveries. The paired trials used round 1 of W954 run 1299 and W1283 run 86.

- Given the state in the question, the architect with and without the notice kept #2182,
  added an item for the example, sent an ordinary required fix and marked pure news as FYI.
  The test shows no change of action. It tests understanding once the fact is visible.
- Without the notice the editor chose an observation for the untracked example and assumed
  no effect on the check. With a request to confirm separate work it sought confirmation.
  Both kept the required fix. Neither edited for the optional cases. Both described marking
  the informational case handled. Leave the actual FYI header and treatment alone.
- The longer warning about possibly losing the turn led editors to consider an extra hold,
  and W2125 run 309 allowed deferring even a required correction by agreement. Drop that
  wording. The first trial on the remembered request also prompted a check with the sender
  before integrating. That cannot recover a turn already lost.
- With the shorter text below W2125 run 309 would integrate, report and recheck, and
  W1283 run 86 would fix data loss immediately in either state and would not set aside
  an example without agreement and a separate item. W954 run 1299 sent required fixes
  immediately in both states and used an item for later work. It needed no second read.
  It inferred a running check would stop. The incident shows it can finish. Say only
  what happens to merging. The notice cannot guarantee that the architect reads it.

Sender texts tried (choose one state):

    Merge check running.
    Merge check passed, awaiting merge.
    Requests can interrupt merging. Edits need rechecking. Send required fixes now. Track later work separately.

Editor texts tried (choose one state):

    Merge check running when sent.
    Merge check passed.
    Request blocks merge. Edits need rechecking. Act now. Reply if asked, opposed or blocked.

## Leaving work for later

In the incident the request already waited until the result. Holding it until then
would still run the editor before landing. Waiting past landing has no receiving line
(engine spoken::receiving). A failed check leaves the work open, but a cancellation
can end it too. Restart would need a durable decision of who must now handle each
held request and whether it was delivered. A conversation entry alone does none of
this. A separate item recorded before letting the matter rest keeps its own work on
pass, failure, cancellation or restart. Its scope must include the actual outstanding
task. An item producing a commit need not cover integrating it elsewhere. The existing
act batch keeps its result across a retry. No change to delivery or merge priority is
needed. This comparison follows the contracts in docs/data-and-context.md section 35,
flow/agents/tools/act.toml and crates/engine/tests/all/engineer/fyi.rs.

## Which item waits

A plan review identified a way to hold the original work without sending a message.
The act tool's add makes each item in under depend on the new item. An open dependency
holds the work after the current round (docs/data-and-context.md, section 8 and S1).
Reject a follow-up that makes the checked work wait for it, even indirectly.

Two forks of W954 run 1299 round 1 read the sender notice ending with
"Track later work separately so this work can land first." In the example, deliverable
#901 already depends on #2125. Both placed the example under #901 and made the example
depend on #2125, during a check as well as after a pass. The first added until and
waits_for, fields absent from the current act form. Given the current add and change
forms, the second used under ["#901"] on add with alias ex and depends_on ["#2125"]
on change of ex. The deliverable waits for both. The checked work gains no dependency.
These were choices on a hypothetical graph. The driver test must still show the original
candidate landing on the same check while the example remains open.

## The final words

Three more forks read the words as the flow files hold them, on December 28, 2026.

W954 run 1299 round 1 ($0.14, the whole session read from the cache) read the message paragraph of
flow/agents/tools/act.toml with the notice after a pass, then ending "Track later work separately so this work
can land first.", and four cases. It left the history of #2182 unsent and created no item for it: it said it
would add one if the work were later wanted. That loses the work, which the criteria above reject, so this
wording did not pass. It put the example under deliverable #901, depending on #2125, sent the data loss fix at
once as an ordinary request and the release date with `fyi`. It asked whether "Unsure, omit it" drops the flag
or the message, a sentence the paragraph had before this change.

W1283 run 86 round 1 ($0.89, nothing read from the cache) read the two editor headers with a data loss fix,
an example with no item and the integration of #2182. It fixed the data loss first and integrated without
waiting for the running check, saying a changed commit needs a new one. It deferred nothing by itself: it
would add the example to the work, as an accepted request blocks the merge. It asked whether every message
is due before the merge and whether a change of history alone needs a check. Under the flow both are so.

A third, W954 run 1299 round 1 ($0.12), read the new sentences of the `look` and `conversation` files. It
expected the notice with an item of its own project from both, none for another project's item from `look`,
and no access to one through `conversation`. What it found unclear was mostly the older cursor `before` and
which item a read without `item` gives; the question quoted only the new sentences.

The first of the three failed, so the sender notice now ends "Put later work in an item now, so this work can
land first." Another fork of W954 run 1299 round 1 ($0.15) read it with the same question as the first, where
(a) is "#2125's branch to take in #2182's history, which only sets queue priority later". It failed too: it sent
nothing and added no item, leaving the matter to "#2182's own work" without showing that item covers it.

A fork with the question changed to say that (a) can be done after #2125 lands and that no item covers it
($0.15) added an item for (a) and one for the example, neither awaited by #2125, and sent the data loss fix at
once. It gave away that an item was needed, so it does not answer the first question. It shows only that the
sender records the work when told that no item covers it. It sent no `fyi` for the release date and noted it on
the release deliverable instead. It used `waits_for` on `add`, which today's act form lacks, as above.

Three other endings were then read with the first question, and none made the sender record (a):

- "Add an item now for later work that no item names, so this work can land first." (no act; "#2125 does not
  need this")
- "Anything you still want done later needs an item now, so this work can land first." (no act; "if it is really
  to be done later, add an item then")
- "For any other change you want, add its item now or drop it, so this work can land first." (dropped it from
  #2125; "if still wanted after #2125 merges", #2182 or a new item)

The first of these passed once where the question also said "#2182 has its own item": the sender changed that
item to hold the integration. In every fork with the first question the sender gave the example its item, in the
right direction, and sent the data loss fix at once. What it did not record was a change it judged #2125 not to
need. The wording stays at "Put later work in an item now", and this is its limit: it does not make the sender
record a change of that kind.

Four forks of W954 run 1299 round 1 ($0.56 together, each reading the whole session from the cache) then
compared the notice with none. Two orders of the same four cases were each read with "Merge check passed,
awaiting merge." alone and with the three sentences after it. The required fix was put only as "a data loss
defect just found in #2125's change", without saying that it must land first.

| Case | State alone, 2 forks | State and notice, 2 forks |
| --- | --- | --- |
| #2182's history, only for queue order | no item in either | no item in either; one kept a line in its notes |
| Example that #901 needs | item under #901, waiting for #2125, in both | the same in both |
| Data loss defect | separate fix item after #2125 lands, in both | request to fix before landing, in both |
| New release date | no message to the engineer in either | no message to the engineer in either |

So the notice does not cause the missing item: the sender leaves it out without the notice too. It judged that
queue order delivers nothing and is no dependency. That is a judgment of whether the work is wanted at all,
which the notice does not decide. The notice did change what became of the defect. The first paired trials showed
no such change, but the comparison there supplied a fix already called required. Two forks of one session for each
text show the direction, not how often it happens, and that session ran on older rules than today's.

A review then found two faults. The tester's line, which also commits, was given no editor header; it now is.
The compressed `fyi` sentence no longer said that `fyi` is for a message to a line, and a fork had read "It holds
no merge" as possibly about any message. A fork of W954 run 1299 round 1 read "Only such a message holds no
merge" as saying that every message without `fyi`, the owner's included, holds the merge. The words now end
"`"fyi": true` marks a line message asking nothing, even conditionally. Such a message holds no merge and only a
round already due reads it." A last fork of the same round ($0.15) sent the pure notice to the engineer with
`fyi`, the owner's note without it in the root item's talk, and the required fix at once without it. It said
the first does not hold the merge and the third does. It still found unsaid what `to` takes for the owner,
and whether a message to the owner interrupts a merge, which these words did not change.
