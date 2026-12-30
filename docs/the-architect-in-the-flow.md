# The architect in the flow

Each project gets an architect that runs in the engine, as a flow of its own, and keeps the project's items through its
cells' inputs and outputs. It takes the place of the architect session that now runs beside the engine. This is the
design: part 1 is the flow and how the architect and the engine deal with each other, part 2 is the owner's page. The
owner settled part 1 cell by cell; part 2 the assistant designed by common sense, as the owner asked, for the owner to
tune as he uses it. Both parts are built but for what "The order of building" lists as left. The work that builds a
part writes the decisions it makes true.

The owner's assistant stays outside the engine (decision the-assistant-works-outside-the-engine): the owner and the
assistant think designs through and build what the owner tunes by sight. The overseer, a session of its own outside the
engine, does for the architects what they cannot, and mends the system when it is down (section "The overseer").
Keeping the items is the architects' alone.

## Why the architect moves into the engine

Each project is to have its own architect (decision one-architect-for-each-project). Run as sessions beside the engine,
six architects would bring six faults:

1. Each session's context is put together by `architect/assemble.py` (now `overseer/assemble.py`) in the repository it
   starts in, so each project would need an architect directory of its own, and every copy would have to be put together
   again whenever the rules or the settings change. A checkout not brought up to date gave a session old rules once
   already. The engine already puts together each agent's context from the project's declaration
   (`flow/agents/session.toml`): the project's guide, its constitution, the tree's rules and the line's rules. That is
   what each architect needs.
2. The engine cannot count what a session outside it spends, stop it, or show it on the page (Article 1), and what the
   session does is no cell the owner can trace (Article 7).
3. Each session keeps itself awake with a script around `wf-agents wait` that drops what it saw before; item #722 was
   made to mend that.
4. The architect's notebook is a file outside the system, which the owner reads only in git.
5. The owner would talk with six sessions in six conversations.

## What the old architect taught

The engine ran an architect flow from 2026-10-28 to 11-06 (branch `old-main`, flow `architect`): 933 matters, 1,041
item changes made and 832 revised. The owner stopped it on 11-10, when how a project moves still came mostly from his
word, and the assistant had answered 27 of the engineers' 35 questions for him. This design keeps what worked and leaves
out what went wrong:

1. The owner wanted an architect that first understands the whole project, not one pushed only by events. Its first
   agent cell, L1, reads the project and its policy at the start of every session.
2. The policy kept drifting into the architect's own writing. Here P1 drafts a new policy only when one is asked for,
   the engine asks the owner whether the work is to follow it, and it becomes the policy only once the owner answers
   so.
3. A base session forked for each matter forgot every matter before it and had to be given what came since, and the
   queue and the base tangled into two paths the owner could not follow. Here one session runs until its context
   reaches the limit, and there is no queue: the engine's data wake the cell, as they wake every cell.
4. Triggers the assistant added unasked looped: re-planning after every ten reports made 10 of 20 base rereads, which
   with the other added conditions cost $36.9. Here nothing runs the architect but a new version of a datum it watches
   (principle a-cell-knows-only-its-data).
5. Twenty-four states mixed the items' states with the architect's own. Here an item's state is the item's, and the
   architect's state is only where its own work stands.
6. The notebook had several sections and every cell wrote any of them; one section gathered 42 entries nobody handled.
   Here the notes hold at most twenty lines, by rules that say what goes in and when it is deleted.
7. The second eye, a check of each change that could lose something, is left out until a test shows a change it would
   have stopped (principle locate-and-price-the-fix).

## Part 1. The flow

### One architect for each project

Each project has one root item, on the flow `architect`: the project's architect is that item's work. The deliver items
that are the project's roots today go under it, so that the root depends on them. A project has one root, and the engine
refuses a second item on a flow whose items stand at a root, as a root or under an item, whatever has become of the
first one's work (decision `a-project-has-one-root`). The owner adds the root as the project's first item, with `add
--root --flow architect`, and its work starts as any work does: when its item is in the running scope the owner opens
and is not on hold (decision `a-work-starts-by-order-within-the-running-scope`). The root is at the level the
installation's settings give for it, `items.root_level`, so that the architect's rounds always run on the model of that
level: an add that names no level is given it, an add that names another is refused, and so is a change of the root to
another level (decision `a-project-roots-level-is-an-installation-setting`). The root and its work stay for good. The
owner may put the root on hold as any item, which holds every item of the project, the architect's work too; the
architect changes nothing of its root but what it depends on and their order. After the engine starts again, the
architect's work waits for the owner to open the running scope, as every work does. An item that only items of other
projects depend on, which today stands at a root of its own, stands under its project's root.

### The cells

```
S1 Start -> L1 Learn the project -> P1 Draft the policy -> P2 The policy takes effect -> K1 Keep the items
```

A cell's id is its stage's initial and a number (principle cell-numbering): Start, Learn, Policy, Keep. The walk goes
from the first cell and enters the first that has something new (decision the-walk-goes-from-the-first-cell), so a new
session always runs L1 first, and while the policy is being changed, P1 and P2 stand before K1 and K1 does not run.

**S1 Start** (engine). Run by `start`, which the engine writes once, as the owner first lets the root on. It waits for
nothing: the root depends on every deliver item of the project, which never all end. Its act, `place`, makes the
architect's read-only directory and writes `place` (decision a-work-that-follows-main-has-no-branch).

**L1 Learn the project** (agent). Run by `start` in the line's first session, and by `session`, which the engine writes
each time it begins a new session of the architect's line after that, saying why: the context reached its limit, the
guide changed, a round was stopped, the model changed, the architect asked for one. A new policy does not run it; it is given the latest. It is given
the policy, the notes, `place`, `main` and `tree`, and, as every agent cell of the flow is, P1's questions.
Its task asks it to use `look`, and it reads the code and the design tree with its own tools. It writes `notes` and
`policy_change`. Its task:

```
Learn where the project stands before you keep its items. Ask `look` in one return for the project's `items`, what
changed in the last seven days (`recent`), the open pull requests (`pulls`) and the observations no item has taken in.
Read an item whole (`item`) where the list of items or the changes leave you unsure of it. Read the code and the design
tree only where an item needs it. Then read the policy and the notes. Where there is no policy, or an item fits none of
its classes, or the reasoning of a class no longer holds, write in `policy_change` what should change and why. Keep the
notes by their rules, and hand them in whole if you changed them.
```

Its `[do]` for `session`: "Do the whole task: this session holds nothing of the project yet."

**P1 Draft the policy** (agent). Run by `policy_change` alone. It is given the policy, the notes, its last
`policy_draft` and its questions, and its task asks it to use `look`. It writes `policy_draft`, the whole new policy in
at most fifty lines, which the engine holds it to (`most_lines` of the block's file, a return over it sent back saying
how many lines over). It does not ask whether the work is to follow the draft: as each of its runs that wrote a draft
finishes, the engine asks that in P1's questions, named `follow`, in the words of P2's test (below), so that no slip of
an agent's in the question's name, the order of its options, what it recommends or whether it waits leaves the policy
unchanged without anyone seeing why (decision the-engine-asks-the-question-a-test-of-an-answer-names). The question is
asked in P1's questions, beside the draft it asks about, and K1 watches them (decision
a-cell-that-asks-has-its-own-questions): an answer runs a cell only where it changes the option the work goes by
(decision an-answer-that-changes-nothing-runs-no-cell), and the question recommends "Follow", so "Do not follow" runs
K1, which takes the owner's messages to the architect, and "Follow" runs no cell. K1 writes the owner's reasons in
`policy_change`, which runs P1, or asks him for them first; so P1 runs only once his reasons have come, and never for
the answer itself. A return of P1 that asks or withdraws `follow` itself is sent back. The work does not wait for the
answer: only the draft taking effect needs it, and P2 waits for it, while K1 goes on keeping the items by the policy in
force. Nothing withdraws the question: a draft is replaced only by a newer one, which the engine asks about anew. Its
task:

```
Bring the policy up to date for what `policy_change` asks. Read the policy, and the items the change touches. Write in
`policy_draft` the whole new policy, in at most fifty lines: the kinds of work that go first, next and wait for now, in
that order, each with its reason. It holds nothing else: not what the project is, which its documents say, nor anything
your rules say; it names no item, quotes no one, and says nothing of how it differs from the last draft. The owner is
asked whether the work is to follow each draft you hand in; where the owner answered not to follow the last one, keep
what the change says nothing of as that draft has it.
```

Its `[do]`: for `policy_change`, "Draft the policy anew for what it asks."

**P2 The policy takes effect** (engine). Run by a new `policy_draft` where the question `follow` on that draft is
answered "Follow". That is its condition, a named test of the kind `answered`, `tests/followed.toml`, which holds only
where the latest version of the question, asked after the latest `policy_draft`, is answered with its first option. The
test also gives the question's words, which the engine asks it in: what it asks, and the options "Follow" and "Do not
follow", in that order, the second saying that the policy in force stays and that the owner tells the architect what to
change. While the test does not hold, P2 is passed and holds back nothing after it: K1 runs while there
is no draft, while the owner has not answered, and after "Do not follow" once P1 has run for the answer; a precondition
would hold K1 as well. The answer "Follow" runs no other cell, and P2 runs once a round of K1 under way has ended.
Its act, `adopt`, writes that draft, as it is, as the new `policy`, saying which answer of the owner's it follows
(decision the-engine-adopts-what-the-owner-said-to-follow). The engine does it, not an agent, because copying a text
exactly is what a program does without fault (principle mechanical-engine), and an engine step is a cell the owner
sees on the chart (Article 7).

**K1 Keep the items** (agent). Run by `happened`, `owner_waits`, `talks`, `architects`, `policy`, `answering` and the
owner's answer not to follow a draft in P1's questions. It is given the policy,
the notes and `main`, and, as every agent cell of the flow is, P1's questions; of the data that run it, it is given what
it has not dealt with. It uses `look`, `act`, `query`, `version`, `conversation` and `item_text`. It writes `notes` and `policy_change`.
What concerns an item it writes in that item's talk, to the owner or to a line of the item's work. It uses `ask_item`
for choices that belong in an item's talk. The choice appears once among the owner's waits and the owner answers it in
that talk. The answer gives K1 the question, the option chosen and what follows even after the question has moved off
the latest page of the talk. Choosing a direction leaves the work as it stands. A change of policy still goes through
P1. While the owner has not chosen, K1 may withdraw its own question (`withdraw_question`), as when something else
settled it, with a reason: the question leaves the owner's waits, stays in the talk with the reason, and takes no
choice.

A start question asks of an item on hold whether it starts. Unhold takes the hold off, Keep on hold ends the request and
leaves the hold, and Cancel ends the item. The selection, its effect and the entry sent to K1 are kept together.

K1 gathers `happened` (its file's `[gathers]`, decision
a-cell-may-gather-what-runs-it): while only new versions of it run K1, it waits until twenty of them are
new or the earliest has waited ten minutes, and runs once for all that is new to it. A change to `talks`, `architects`, `policy` or `answering`, or an entry of `owner_waits`, runs it at once and brings what was gathered too. A round costs about the same for
one entry as for twenty, which is why it gathers (decision the-architect-gathers-what-happened).
Twenty and ten minutes are values set for a start, not measured. Its task:

```
Keep the project's items as the architect's rules say: their dependencies, their order, their content, and whether
each starts or waits. Deal with each new thing you are given: the owner's messages first, then a red main, then a work
that waits, then the rest. Change items with `act`, and say why. Where an item fits none of the policy's classes, or
the reasoning of a class no longer holds, write in
`policy_change` what should change and why. Keep the notes by their rules: rewrite them as items are added, merge or
move between the policy's classes, and hand them in whole when you change them.
```

Its `[do]`: for `happened`, "Deal with each new entry as the architect's rules say for it."; for `talks`, "For a choice
of the owner's, use the question and the option taken given with the entry, then arrange what follows."; for
`p1_questions`, "The owner answered whether to follow the draft of the policy. Where the answer is not to follow it,
write in `policy_change` what the answer, or the owner's messages in the root's talk since the draft, say to change,
marking any reason you add as yours. Where they say nothing of it, ask the owner what to change with a `talk` in `act`
on the root and write no `policy_change`; asking deals with the answer."; for `architects`, "Another project's
architect or the overseer wrote to you: read the items it names, then act, and answer with `tell` only where it asked you for something."; for
`policy`, "The
policy changed: look at the items the change touches, and hold, unhold or move them as the policy now says."; for
`owner_waits`, "Mark the batch dealt with once each current wait is cleared, handed to the owner, or marked with what it awaits." Two
architects that each answered every word of the other would run each other's K1 without end, so an architect answers
only where it was asked for something.

An answer, release or write that clears a delivered owner wait breaks K1's streak of calls without progress. A plain
remark on the current question or a talk linked to the wait also counts where the flow permits leaving the wait to
the owner. When project rules or an owner's decision reserve a question, K1 records that basis in an explicit
reservation on its current version. That remark also serves before the question blocks the work. The owner still sees
and answers the question at its original place. The engine does not deliver the reserved version to the architect
again, and takes any copy already delivered as handled.

When new authority changes who decides, K1 looks up the open reservations and revisits the affected questions. It
answers where it can, or records that a reservation ended and says why, even with the answering switch off. The
owner can still answer with the switch off. A standing question whose reservation ended
runs the architect again if an earlier copy was already acknowledged. A fresh question version has its own status.

Where the architect has asked for what an answer needs, or keeps a merge hold it set, its remark names what the
question version awaits (`awaits`): the overseer, another project's architect, or an item. The wait then counts as
dealt with, so K1 is not run again for it, while the question stays unanswered and the page shows what is awaited.
When the awaited party writes to the architect, or the awaited item ends or one of its lines writes to the architect,
the engine records the event against the exact mark. The notice says what made the wait due again. A message and a
notice for a question already blocking are written together, so K1 can read both. If the question is busy with
something else, the cause is kept and the notice is given when the question blocks again. A restart or flow install
does not make a marked wait due. A new mark supersedes any trigger for the earlier mark, and a new question version or
a reservation that hands it to the owner ends the mark.

The engine checks the current waits in the batch when K1 names it as dealt with. It returns every outstanding reference.
A live answerable question needs a current reservation or an answer. Ordinary remarks, linked talks and evidence of a
reservation that ended cannot acknowledge it. A reservation counts as progress if it is active when its batch
commits, even if a later batch ends it.
The check is declared by the block's file (`verifies_dispositions`). It does not judge waits while the switch is off,
while their work is running, or where no architect's act touches them. At a limit, the wait detail shows what is still
due, or that a reference cannot currently be checked. Earlier send-backs keep what was found when they were written.

Every cell's streak of calls without progress is also broken by a request new to the cell's row of calls, and, of a
cell that may change the work, by a change of the work's branch. The row is the
cell's runs in a row that dealt with nothing and asked for calls, up to the run whose return is being taken. As the
engine takes that return it compares each request of a tool whose file says `new_request_is_progress` (`query`,
`version`, `look`, `item_text`, `act`, `run_tests`) with the requests asked in the row and earlier in the return: the same tool and the same JSON,
whatever the order of its keys. If any is new, it keeps one `NewRequests` entry in the call evidence, before the run's
finish, and the walk and the history of the limit read only that entry, so a flow of a later day does not judge past
runs again. `fork` is not such a tool. A request the tool will refuse counts as new, since no result
exists as the return is taken. The same words can run changed code, which the branch shows: where a round of a cell that
may change the work asks for calls, the carrier reads the git tree of all the branch holds, and the engine keeps it in a
`BranchTree` entry, new where earlier runs of the row kept trees and none this one, so that an empty commit or a change
undone is no progress. A cell that only reads is not judged by the branch, which moves under it by others' doing. Where
every request of a run was asked before and its tree is not new, the run counts toward the limit.
Investigation, fetching earlier records, reporting a blocker and testing changed code are not counted; a cell asking the
same request of unchanged code again and again is stopped at the line of its history.

A message to the architect in an item's talk reaches K1 with the item whole, given by the engine with the entry, so
that K1 reads the item before it answers. On 2026-12-06, in the talk of #721, the architect answered the owner without
reading the item, answered wrongly, and the owner had to tell it to look. Each message is given as its title, which
says who sent it to whom and ends with a header that says what to do with it, then its words (decision
a-message-says-what-to-do-with-it): of the owner's, "Message 5, from owner to architect. Reply now with `talk` in `act`.
If it asks for work, do it, then report the result.", or, where the architect's answers on the item cover it already,
the header "You replied; now do what it asks, then report the result."; of a line's, the header "Act on it. Reply only
if it asks for an answer, or you object or cannot." A message to the
architect is put into K1's round under way, right after its next use of a tool (`put_in` of `talks`, decision
words-are-put-into-a-round-under-way), and else reaches K1's next round; it stops no round under way, as no entry of
`happened`, `owner_waits`, `talks` or `architects` does: their files beside the flows say no `interrupts`. P1 and L1 do
not watch `talks`, so a message that comes while one of them runs waits for K1's next round. Unlike what happened, the
messages and what the overseer or another architect says to the architect are not gathered: they run K1 at once, so a
release the overseer relays for the owner waits no ten minutes.

### The data

| Datum | Written by | What it is | What a round is given of it |
| --- | --- | --- | --- |
| `start` | the engine | the work first came to run: its item in the running scope and not on hold | one version |
| `running` | the engine | whether the item runs, is on hold (by its own hold or by the holds of every item of its project that depends on it) or is outside the running scope; while it does not run, the work begins no round of an agent's cell | the latest |
| `place` | S1 | the architect's read-only directory | one version |
| `main` | the engine | the head of main, which the directory is moved to before each run | the latest |
| `answering` | the engine | whether the owner has switched on that the architects answer the questions put to the owner, in the work of each project's root | the latest |
| `session` | the engine | a new session of the line begins, and why | the latest |
| `policy` | P2 | the kinds of work that go first, next and wait for now, each with its reason | the latest; at most fifty lines |
| `policy_change` | L1, K1 | what of the policy should change, and why | the latest |
| `policy_draft` | P1 | the new policy, waiting for the owner's answer | the latest |
| `p1_questions` | the engine, P1, the owner | the engine's question whether to follow the draft, any question of P1's, and the owner's answers | to every agent cell: those open, and the one answered since the cell last ran; K1 watches them |
| `notes` | L1, K1 | the architect's notes: the class of each item not ended, and what no item can hold | the latest; at most twenty lines |
| `happened` | the engine | what in the project needs the architect, one entry each | those new to K1, the earliest hundred; why it runs names them by the first, the last and how many |
| `owner_waits` | the engine | per-work waits on the owner handed to the architect when the switch is on; each occurrence of a wait (an engine pause, a question's version, a limit) is handed once, with another delivery when a reservation ends and the wait is no longer queued, when what a remark says it awaits writes or ends, or at a handoff (the switch turned on, a flow installed); a reserved question is the owner's through all such handoffs | those new to K1, the earliest twenty |
| `talks` | the engine | each message addressed to the architect in the project's items, the root's included, by the owner or a line, and each option the owner chooses of the architect's questions there | those new to K1, the earliest three, each with its item once, at most 96 KB of items |
| `architects` | the engine | what other projects' architects and the overseer said to this one | those new to K1, the earliest twenty |
| `tree` | the engine | the design tree's files that changed | the files that changed |

A question is a tool for a decision, not a place to keep what was decided: once the owner answers, the architect
writes what follows into an item, the notes or the policy, and the answered question is given no more and not shown on
the root's window. The same holds of a talk: what is settled there goes where it belongs, and only the messages new to
K1 are given. Every agent cell of the flow is given P1's questions (`[every_agent]` of the flow's file), in the kind
the table says, so that what the owner answered is known to the whole work (decision
a-cell-that-asks-has-its-own-questions), and a work that never ends is not given more of them each round. What the
owner says to one role is given to that role alone, and the others read it with `conversation` where they need it (decision
the-owner-speaks-to-a-line).

K1 is given the new entries (`new_entries`), oldest first, up to a hundred of `happened`, three of `talks` and twenty
each of `architects` and `owner_waits`.
What K1 gathers decides when it runs, not how much it is given: twenty new versions of `happened`
run it, and a run is then given them with the bounds above.
Where more are new than that, as after days in which the engine was stopped and K1 did not run, its run is told of the
earliest so many alone, and dealing with the datum consumes only those; the round is told how many later ones wait, and
they come in K1's next runs. A backlog of ten with a bound of eight gives eight, then two, then each new one as it
comes. Why K1 runs names the entries it was told of by the first, the last and how many. Each of the owner's words in a
talk comes with its item whole, at most 32 KB, so three bound the items a round is given to 96 KB, what one request of
`look` gives.

### What happened in the project

The engine usually writes a `happened` entry with the change that caused it. K1 gathers until there are twenty new
entries or ten minutes have passed since the earliest new entry was written. Anyone's words, a new policy, the
owner's switch or a work's immediate wait can run K1 sooner. K1 acknowledges the entries it dealt with in its
return. The rest stay new for a later run.

The engine filters out changes made by the architect's own acts. It tells the architect what follows from those
acts, such as the items put on hold with an item it put on hold, as only items on hold of their project depend on them. At startup it
writes changes caused by the startup, such as a pause for a refused look or a newly installed flow revealing a stuck
work.

No entry tells of a free slot: the engine gives a free slot to the first item in the project's order that runs and
waits for nothing, with no act of the architect's (see [Slots](#slots)). While an item of the project is on hold, the
engine tells the architect which, with the reason of each hold, every four hours from the latest policy the work
adopted and as it adopts one (`holds_review_hours` of the flow's file), so that each hold is looked at again against the
policy and none is forgotten.

| What happened | What K1 does |
| --- | --- |
| A work merged, by the engine or outside it | Narrows the items it delivered part of, and sees what its parent still lacks |
| A study ended | Reads its conclusion and adds parts under the item that waited for it |
| A work failed, or the engine judged it Stuck or Broken | Finds where it is stuck; changes the item where the item is at fault; where the switch is on, lets a work that made progress on, or, of a fault of the engine or the flow, observes it, tells the overseer and holds the item until its answer; a work with no progress whose item cannot be done is cancelled |
| An engineer found a work far more than its item expected (the question named `split`) | Decides whether it goes on whole, is narrowed or is split, adds the parts of a split as items, and answers the question, whether or not the switch of the architects' answers is on; for an item the owner asked for, by the owner's choice |
| A question to the owner was asked or asked anew | Reads the question and the work. With the switch on, answers the questions the rules allow, adding any outside step it needs as a dependency. Explains why it leaves a question to the owner in a remark on the latest version, or in the item's talk for a question on its own root item. |
| Anyone added an observation | Sorts it by the rules' section 7: a repeat goes with the first, the work's own state is deleted, and the rest joins its topic's work item |
| Main went red; a nightly workflow failed, or did not run as usual | Makes an item to mend it, first of all |
| An item of another project that one of this project's items depends on was cancelled | Sees whether this project's item can still be done |
| An agent's rounds of a work went past the lines the engine draws from its cell's past rounds | Sees whether the item is of the wrong scope |
| Someone else put an item on hold | Reads the reason, keeps the hold, and answers in the item's talk where it is asked |
| Items of the project are on hold | Looks at each hold again against the policy, and takes off a hold the policy no longer asks for and no person set |

When an engineer's run finishes, the first occurrence of each full report text in that work becomes a numbered
observation. The round history keeps every report as handed in. An engineer who may be repeating a finding checks
earlier reports from the same work and gives new evidence with enough context to use it. Different full texts are
registered separately, even when their previews match.

Each time K1 wakes for new input, it also sorts the oldest observations no item has taken in, as many as one look
gives, even while every slot is taken. Section 7 of the architect's rules says how it sorts each.

### The notes

The notes hold what the architect keeps from one session to the next to keep the items by the policy, and what no
item, item talk or hold can hold: which class of the policy each item that has not ended stands in now, something to
look at again at a later moment that no hold or dependency of an item can say, and a promise it made to the owner or
another architect that no item tracks. They may name items, but say of each only its class: what an item waits for is
in the tree, and what is still to be settled of it goes in its background or talk. They hold no rule and none of the
owner's words. Each line says what it is, why it is kept and when it may be deleted. The notes hold at most twenty
lines, which the engine holds them to as it holds the draft to fifty, and are handed in whole. They are the architect's
own, rewritten whenever what they say changes, as items are added, merged or move between classes, and no one answers
them. Each rewrite checks every line, and a line is deleted when its condition has passed or an item has taken it over.
The architect's rules say so, in their section 10.

### The session

The architect's line allows a fresh session with `anew_at_limit`. All programs share the optional
`new_session_at` setting in `[agents.levels.<level>]`. Without a limit the
architect continues through compaction like any other line. With a limit the engine checks it between runs.
When the context reaches it, the engine starts a fresh session and writes `session`. L1 reads the project,
policy and notes again before K1 goes on. The program can still compact during a round
(decision a-session-is-compacted-at-the-installations-number).

What a new session begins with grows with the project: the system prompt holds its rules, constitution and principles,
and L1 reads the project again. Where a session begun anew at the limit reaches the limit too after at most one turn of
work after L1, the line goes round, beginning session after session with room for one turn of K1 at most. A turn of work
is a run of a cell of the line other than L1, with each of its rounds tried again or sent back; a run of K1 started for
the results of the calls an earlier run asked for goes on with that run's turn, unless it takes in a version of a datum
later than the one that run was told of, such as a new entry of `happened`, which is new work. The engine says so in an
observation of its own project, reported by the item's project, with what the session held once L1 ended, the limit and
the size of the system prompt it began with: once for each such session, and none while the last it said of the work and
line is not handled. The engine looks for it as it takes each event, after the event's step. Where the engine stops
between the step that began the next session and writing the observation, nothing is lost: the line goes on round, and
the next session it begins anew is found again.

### What the architect is given

The system prompt of the architect's line is made as every line's is (`flow/agents/session.toml`): the project's guide,
its constitution, the tree's rules, the line's rules and how a cell returns, and besides them the project's principles,
whole. A line's file names the kinds of the design tree's entries whose files its system prompt holds whole
(`entry_kinds`, each a kind of `flow/agents/tree.toml`), and the architect's line is to name `principle`. Its system
prompt then holds, after the constitution, every Markdown file under the principles' directory of the project's tree
(`tree` of its declaration), each under its path, in the byte order of the paths. They are read from the work's
directory as the session begins, as the guide is, never through a symbolic link, and a change of them on main reaches
the line as a change of the guide does: the round that moves the work's directory to that main still runs in its
session, and after it the line begins a new session, since the system prompt a new one would begin with is not the one
its session began with.

The line's rules are `general` and `architect` (`flow/agents/rules/architect.md`): the global architect's rules of
`architect/rules.md` (which became the overseer's, `overseer/rules.md`), with what only a session beside the engine
needed taken out, the policy in place of the notebook,
the roots as deliver items under the project's root item, and the notes' rules added. The settings of the installation
they name (`owner.language`, `items.children_warn`, `items.title_max`, `agents.levels` and `engine.project`) are given
with their values beside them, as `flow/agents/installation.toml` names them. Four rules that hold for every agent
moved from `engineering` to `general` (on this branch): say whether a claim is a goal, a proposal, an implemented
capability or a measurement on a given day; old material is evidence only; read the design tree first to learn why, and
read a named address with `query` or git; a reference leads to its target and a cited passage supports the claim.

`flow/agents/how_you_work_here.md`, which every agent is given, now tells only what an agent needs to read what it is
given (on this branch), and nothing of the flow around it (principle an-agent-knows-only-its-task): what a block is,
that each message gives a task or points to an earlier one, what a message holds, that what asks for the owner is put as
a question which whoever answers it decides for the owner, and to work from what is new. Its
last line says what the current directory is, by the line (`flow/agents/your_line.toml`): the worktree of the work's
own branch, or, for the architect, whose line says `follows_main`, the head of main as the engine knew it when it sent
the message that began what the agent is working on, on no branch, since the engine moves the directory to main's head
before each new run.

### The tools

The architect deals with items all day, and `query` cannot give where a work stands, which the engine works out and
does not store, nor read talks and remarks, which are hidden from agents; putting an item together by SQL takes several
rounds and goes wrong. The architect uses `look` for views the engine works out and `act` for changes, both asked for
in its return (decision tools-are-asked-for-in-the-return). It shares `item_text` with the engineer flow to find and read
numbered block text. The earlier `look` text view uses the same block reader.

- `look` only reads; `act` changes items, and each act is kept with the architect of the project, the round, and why.
- Each tool's file says how many requests of it one return holds (`requests`): one of `act` and one of `look` by
  design, as one batch makes every act and one request of `look` holds ten views; 32 of `query` and 8 of `version`,
  above the most any return asked (`research/requests-per-return-measured.md`). The form of a return holds each tool's
  list to it, and the engine sends back a return that asks more, saying how many. The agent is told the limits twice:
  the line `Maximum requests per return:` of the tool introduction in its system prompt lists each tool's `requests`,
  and the opening of `look` shows a return of one request of two views, `{"tools":{"look":[[{"item":721},{"items":0}]]}}`,
  so that the number of requests and the number of views in one are not taken for each other.
  The `look`, `item_text`, `query` and `version` requests of a return run after its batch of `act`, and see what it made. A `look`
  request holds at most ten views.
- What `look` gives is worked out by the engine at that moment, by the same code as the page. What the engine does not
  know is said as not known, never as none or as normal.
- Bounds are in bytes, as every tool's are; one return's views come to at most 96 KB, and a view past the total is not
  run and is named. A cut says how much is left and how to ask for it. A round is given its results whole within 100 KB,
  counted from the latest, which is always whole; each older one past it is given as one sentence (principle
  what-grows-is-read-in-bounded-parts). A result of `look`, `item_text`, `query` or `version`, which is worked out again when asked
  again, is written to no file, and its sentence says to ask for it again; the result of `act`, of a `look` that read the
  project's host and of any tool that keeps its results is written to a file for the round, which its sentence names.
  One exception stands until the engine keeps, with the work in the store, which calls read the host: after the engine
  starts again, a `look` that read the host before is told to be asked again as any other `look` is, and asked again it
  reads the host again.
- `look queue` reads GitHub only when asked. It lists configured repositories under the asking project's GitHub owner
  and counts distinct jobs GitHub marks `queued` in their active workflow runs. It gives the UTC read interval,
  separates self-hosted, other and missing labels, and names gaps. A partial read gives an observed subtotal when
  job data was available. Labels do not establish that jobs share capacity. The reading exposes no individual jobs
  or runs and uses the installation's existing GitHub App access. The asking round's flow version decides which
  `look` views are available and supplies their bounds and words.
- Each result begins with the moment it was worked out, and a time is written as a moment with how long ago it was.
- Talks and remarks are given of the project's own items only; a search of another project reads titles and
  backgrounds.
- The flow gives every agent cell the same tools (`tools` of its `flow.toml`): the
  form of a return and the system prompt are the line's, the same on every call of a session (principle
  one-form-of-return-for-a-session), and every cell is given the same tools. L1's and P1's tasks ask only for `look`.

| View | What it gives, in order | Bound |
| --- | --- | --- |
| `item #n` | The head: number, title, project, level, flow, tags, who added it and when. Now: the cell its work is at, what it waits for and from whom, since when; a pause's author, reason, since when; whether it is on hold, by which item's hold and why, or outside the running scope; an end, when, how and why. The latest ten talk messages, numbered, each with who said it as the work kept it and at most 1,500 bytes, before the card, so that a long card does not push them out. The data its flow's card shows, the background first, each latest version with its number and writer, each at most 4 KB. The other blocks: name, versions, size, writer. The items it depends on and those that depend on it, one line each, other projects' marked. Open questions: name, version, what is asked, options, recommendation, remark, age. Its course: added, changed, put on hold, taken off hold, moved in an order, paused, let on, written, merged, cancelled, with when, who and why, the latest twenty, and each earlier twenty on request, as `item #n course` before the time of the oldest given. Its current open pull requests on the placed work’s exact branch into the project’s main, with the previous recorded request when it differs. A request for one item reads its branch; one including the open pull request list shares that list. The view does not read the files the work changed. The latest ten runs: cell, end, the first line of why, how many rounds and calls went past the engine's lines, cost and time | 32 KB; each part continues on request, as `item #n talk <from>` |
| `items [#n]` | The project's tree from its root, or from #n: one line an item, indented by depth, with its state (the cell it runs at, what it waits for, on hold, outside the running scope, paused with the first 80 characters of its reason and for how long, not begun), how long it has been still, and a mark where a round went past the engine's lines. Ended items are counted on their parent's line; a deliver item's line gives its progress: merged, open, and Stuck or Broken. An item several wait for is drawn once and pointed to elsewhere; other projects' items are marked | 48 KB, the deepest levels folded past it; Whitefoot's 142 open items come to about 34 KB, worked out from a recorded list |
| `recent [days]` | What happened in those days, newest first, one line each: when, which item, what (added under which, changed, put on hold, taken off hold, moved, paused, let on, merged, merged outside, study ended, cancelled, reopened), who, and the first 160 characters of why, those made together at one moment by one maker for one reason saying who and why once; seven days unless told | 24 KB, continued from a moment |
| `order` | The project's items not ended but its root, in the order free slots go to them, each with its level and how it stands: holding a slot or running with none and what its work does now, waiting for items it depends on, on hold by its own hold or by another's with the reason, or outside the running scope. It also gives whether main is red, and the project's slots and how many are free | 16 KB |
| `layer #n` | The items #n depends on, in their order: first those not ended, each with its place in the order, its flow, its level and how it stands as `order` says it, then those that have ended, with no place and how they ended. An item of another project is marked. `layer 0` gives the root's | 16 KB |
| `search <text>` | Matches in titles, backgrounds, reasons given for changes, the project's talks and observations, one line each with 100 characters either side; the project's items not ended unless told | 16 KB, with the total |
| `observations [tag] [oldest [after n]]` or `observations On` | Observations available to take in, newest first, or oldest first with `oldest` and then only those above `after`, at most `count` where given. Each entry gives its number, title, tags, who reported it and its whole text. Given a number, the detail gives the observation and its current taking item, if any. If the last taking item was cancelled, the detail names it in parentheses after the current state. | 16 KB |
| `item #n recipients` | The roles the architect can currently reach in its own project and the latest talk number, zero for no messages. A send still checks its recipient and uses the position the sender read | Item view bound, with a retry request when the list fits by itself. If it still exceeds the limit, use `conversation` for the same item with `before: 0` to read the full list |
| `messages` | The project's numbered talk messages, including ended items. Each row gives its item, message number, UTC milliseconds and recorded roles. Optional sender and recipient filters take the names used in talk. `since` is inclusive and `before` exclusive. Continue by item and message number until the view says it is complete, even if a page has no matches. Use a fixed past end for an audit because the pages are separate reads | 16 KB and a bounded range of items and message candidates per read |
| `text #n <block> [version]` | A block of an item whole, the latest unless told, with its version, writer and time. `numbered` labels physical lines from one, counts blank lines and repeats a label where a long line continues. The continuation names the same version and an original byte offset | 48 KB a piece, continued on request |
| `pulls` | The project's open pull requests: number, title, branch, the item that continues it (by the work's recorded pull request, the item's `continues`, or an exact branch of a placed work in the same repository for a request into main), how long still; then the project's branches on GitHub with no pull request and no item, with their last commit. The host is read once for the request that asks, off the loop, before its views are worked out: the open pull requests and the branches (one `git ls-remote --heads`) side by side. Past the bound it gives the request for the rest: `after` a pull request's number, or `after_branch` a branch's name, the branches in the order of their names | 16 KB |
| `main` | Main's head and verdict. The tests, checks and workflows currently failing, with an ID for each failure. The range of merges between the last passing head and the first failing one, and the works waiting for main. Each nightly workflow's latest run and result, including failed jobs, or whether it is turned off on GitHub or not yet due | 16 KB |
| `owner` | What in the project waits on the owner, from the one list the page counts: questions, works the engine paused, protected changes, cells at their limits. The item's `now` part gives its reference when the project list is cut. Given `wait`, checks a delivered reference. It says whether that reference still stands or ended, with the current work state. Only a delivered reference counts as progress for the calling run. | 16 KB |
| `accounts` | The accounts the agents' programs run under, of every program and every project. Each account shows its name, program, whether it is in use or open to moves, its current limit and when it ends, and the provider's measurements and resets. The reading identifies a hold caused by an owner's ceiling. A program that says no usage is said so. The head names the account in use and whether the engine may move at a limit. The reading shares the Settings view's account data and includes no credential information. | 16 KB |

The item's current view, recipient lookup and conversation show a notice while its merge check is running or its
passing candidate awaits merge. Read the current state before requesting work. Send a correction required for this
merge as an ordinary request. If the work can land first, track the rest in an item that covers it and leaves the
checked work free to land. Put the follow-up under a deliverable that needs it and make the follow-up depend on the
checked work if it uses that result. An item placed under the checked work would make the checked work wait.

For a `change`, `insert` supplies a writable block, its current version number, the physical line after which to add
text, and the addition. Use the version and line shown by numbered `look text`. The engine checks the version and
line against the batch's current copy and saves the resulting whole text as a new attributed version. An invalid or
unreadable target refuses the whole batch. The same change cannot both insert into and replace one block.

The exact owner wait and item views of one request share the engine's reading of what holds work. A write reference
names the block and its version. If more than one condition could have waited for that version, the reference leaves
the original condition uncertain.

An observation detail can shorten a long taking item's title to leave room for the text. If even a preview of the
title or the other fields will not fit, a shorter heading marks omitted fields and the omitted title with ellipses.
It gives the observation number and says which item currently holds it, by number, or that no item holds it. If the
former taking item was cancelled, the heading gives its number and marks it cancelled. Ask for `item #n` to read the
taking item's full title.

The notice asks for the same view alone if that request would restore the omitted fields. Otherwise it gives the
view's byte limit. When text remains, the view gives only the notice if the shorter heading and notice cannot fit
with either the remaining text or one complete character and a continuation. A continuation gives the next byte to
read.

The acts, each by name: `add`, `change`, `hold`, `unhold`, `order`, `order_layer`, `resume`, `go_on`, `cancel`, `reopen`, `follow`,
`remark`, `answer`, `talk`, `observe`, `observations`, `tell`, `close_pull`.

- `add` gives a title, level, flow, the item it goes under, background, tags and what it continues; the item is added
  last in the order of each item it goes under, and starts by that order. A deliver item is added in the same batch as
  the items under it: one that depends on nothing when its work starts is delivered at once, and an add under it after
  that is refused. `hold` puts an item on hold, with a reason, and `unhold` takes off the architect's own hold; neither
  reaches the root. `order` moves an item among what an item it goes under depends on: before another, first or last.
  `order_layer` puts what an item depends on and has not ended in the order its `items` name, each of them once, and
  refuses the batch, naming them, where one is left out or named that is not of the layer; it makes the fewest moves,
  each kept as the move of one item, and none where the layer stands so already.
  `change` changes the title, background, level, tags, dependencies, the main dependency,
  what it continues, or ends it as merged outside the engine by a pull request the project's host says is merged into
  main, asked as the command line's change asks it, before the batch is made: a program is started for it, as the watch
  of main's commits holds only the commits it last read, and a pull request merged before those would be refused.
  `resume` keeps a reason, and is refused for a work the provider's safety check
  refused a round of. `go_on`
  names an item and keeps a reason too: it lets the work go on past the limit of a cell or of its run that it waits at,
  and the engine refuses it where the work waits at no limit or the owner's switch of the architects' answers is off.
  If earlier request acts that pass validation remove the work's initial limit, the refusal names the original cell
  and those acts by their request numbers.
  `remark` names the question and its version; `talk` names the item and the latest message read; `tell` names a
  project, or `overseer` to ask the overseer, and takes at most 4 KB of words, since another project's architect is
  given twenty such entries in a round; `answer` answers a version of a question, keeping the batch's reason as the
  answer's, and the work keeps that the architect made it: any option of the engineer's question named `split`, whether
  or not the owner's switch of the architects' answers is on; of any other question any option, only while the switch
  is on, the engine refusing the act otherwise and saying why. The engine also refuses the question of a hold before a
  merge that the project's architect did not set (`owner_only` in the file of the engine's questions) and any question on the root, where the question whether
  to follow the policy stands. A question that asks for a password, a key or another credential is the rules' to
  refuse, since it is read from what the question says; `close_pull` closes a pull request with a comment, which
  GitHub can undo.
- To give a repair's measurements priority on a shared machine, use `change` with `repairs_main` set to the failure ID
  from `look main` for that project. The engine gives priority while it can confirm that failure. A pass ends the failure,
  so a later failure of the same check has a new ID. Set `repairs_main` to `""` to remove the link.
- An `add` may carry a label (`"as": "a"`); later acts of the batch name the new item by it, and the result says which
  number each label got.
- The acts of a batch share one reason, `why`, which is kept as the reason of each act that keeps one; a hold also has
  its own words on what it waits for, `reason`, and a pull request closed has the words said on it, `comment`, or else
  the batch's reason. No key of an act is named `why`, so that each name has one meaning (principle
  one-name-one-meaning). A batch is all done or none, and every refusal is said at once, with the engine's warnings,
  such as an item with more open children than `items.children_warn`. What the store judges by what the whole batch
  leaves, the batch judges so too, whatever the order of its acts: an observation taken into an item the batch cancels
  is refused, and so is a close of a pull request that an item the batch adds continues. A change the store still
  refuses as the batch is kept refuses the batch, nothing being kept, and does not stop the engine. Each reason is
  judged on the items as the batch's acts before it, and the whole batch, would leave them, not as they stand: an
  `answer` and then a `remark` on one question is refused at the remark, with the reason that the question is answered
  already, though the answer was never made. So the result of a batch the driver refused says so after the refusals, and
  names each act of the request that no refusal names as not made. A request refused as it is read says neither, as its
  acts were not judged.
- The loop carries a batch out in one step, as it does `fork`, and keeps the batch and its result, with the number
  each of its adds gave its item, under the call that asked for it, in the same store transaction as its changes, so
  that a call given again after a stop gets the same result and nothing is done twice (principle
  effects-known-as-done). A batch that closes pull requests is kept in that transaction with what its result says of
  it and the pull requests to close, keyed by the call; the host is asked after the transaction, and the call is
  answered once the host has said what came of each close, so that the result says only what is known. After a stop
  the call is given again, its batch is not made again, and the host is asked again; it finds closed what it closed.
- An act reaches only the project's own items. On the root it may only say something in the talk and add or remove the
  deliver items under it; holding, cancelling or writing the root's background is refused. Of another project's item it
  may only make an item of its own depend on it, never take it as that item's main dependent: a dependency the store
  would make the main one, as on an item that no item of its own project depends on, is refused too. It may also
  take an observation of its project into another project's item, which changes nothing of that item.
  It adds no item on the flow `architect`.
- It cannot merge, install, change the settings, answer a question to the owner other than `split` while the owner's
  switch of the architects' answers is off, or any question the switch does not reach (the question whether to follow
  the policy, a hold before a merge it did not set, a question the rules keep from it), unfollow an item or clear what is new. While
  the switch is on, an answer to a question about protected files lets the change merge, as the owner's does. While it
  is on, the architect can set a merge hold, or clear its project's own hold before the first merge check starts. No act
  of the architect names an account: which account an item's work runs under is the owner's, so a request of `act`
  that carries `account` is refused whole. The architect answers the merge release question of a hold its project's architect set; the owner answers any other. The architect can ask for
  a new session on one line from its next round. The item's Record shows who asked and why as soon as the batch is
  saved. The line's session notice waits for any round under way to return. The engine admits rounds after the whole
  batch is saved, with its final hold and session records. While it is on, `resume` also lifts the engine's pause
  of a work (after a spent budget or a failed round, but not one a refused round made, below) and reopens one the engine held, and `go_on` lets a work go on past
  the limit of a cell or of its run; with it off, `resume` of such a work and `go_on` are refused and the hold stays
  among what waits on the owner. `resume` leaves a limit as it is and `go_on` lifts no pause, so that each act has one
  meaning. These are let-ons, not answers: the batch's reason says what the architect saw of the work's progress, and
  the engine tells K1 in `owner_waits` of each work that waits at a limit or an engine pause, or in `happened` while the
  switch is off. What the owner is to decide of an item on hold is asked in its talk (`ask_item`), and its options may
  take the hold off, keep it or cancel the item. The engine puts no count on let-ons: the architect may let the same
  work on each time the engine stops it, and the reasons it gives are what the owner reads afterwards to judge whether
  the spend was worth it. A provider safety refusal pauses the work on the first refusal, as any failed round that
  trying again cannot mend does, and the line of the refused round begins a new session at once, since the message
  refused stays in the session that holds it. Nothing is held beside the pause but who may let it on: the engine reads
  from the rounds that the pause came from a refused round, and refuses the architect's `resume` of it, so that the
  same content is not sent again to the service unseen; the owner or the overseer decides whether to let it on, with
  another account if they pin one by the command line, and the wait is counted as the owner's alone. Anyone who may
  cancel a work may cancel it. A project architect that was refused is a pause of the project's root, which no act of
  the architect reaches: the owner or the overseer pins and lets it on by the command line.

### The switch of the architects' answers

The owner turns one switch for every project, in the bar at the top of the page, named "Architects answer" whether it is
on or off, so that nothing in the bar moves when it is turned; each turn is kept with who turned it and when, and it
stands off until it is first turned on. The engine tells each project's architect how it stands in the datum
`answering`, written into the work of the project's root as a new version at each change and for a root added later, and
first written when the switch is on. K1 watches it, so a turn wakes K1. The engine writes current waits with the
switch on enablement, and hands off existing waits once when an installed flow gains the watch with the switch on.
When a work moves onto a changed flow while the switch is on, the engine hands off the waits it finds on the new flow.
A wait already queued for a future run needs no second copy. A run which already has the wait may consume it with
the switch off, so the engine hands that wait on again if it still stands. K1 checks the work's live state, clears
each wait it can and records why it leaves a question to the owner.

With the switch on, the architect answers each question except a request for credentials, the decision to follow
the policy, a hold before a merge that its project's architect did not set and any question the owner expressly kept. The architect checks
who made a decision before treating it as the owner's own. Advice from the overseer and earlier answers given
on the owner's behalf do not reserve a question. For a recorded answer, match `answers.work` and `answers.at`
to `acted.work` and `acted.place`. If there is no matching entry, the author is unknown.

The architect chooses the solution even when it takes an outside step. It makes the work depend on an outside item for
that step before it answers. The overseer handles the step, asking for any approval it needs. The architect decides how
much the works spend. While the switch is on, it may let a work continue past a cell limit, a spent budget or the
engine's pause after a failed round. The page shows each answer the architect gave and its reason. The owner may choose
another option, which runs the cell that asked the question as any such answer does. How the owner finds what the
architect answered after returning is not built.

### Slots

Each project has its own number of slots (decision slots-in-the-scheduler). Within a project the architect sets the
order: each item keeps the order of the items it depends on, and the engine walks the tree from the root by it, giving
a free slot to the first item it reaches that is in the running scope, is not on hold and waits for nothing it depends
on (decision the-order-is-each-items-order-of-what-it-depends-on). The architect puts a layer in order with `order_layer` and reads it with `look layer`, moves one item with `order`,
and keeps an item from starting with `hold`. The architect's own cells take no slot (`takes_slot = false`), so it can plan while
every slot is taken. A project's slots may be 0: then of its agents only the architect runs, and it keeps the policy
and the items while no other work of the project does (decision a-project-may-have-no-slots). A hold on the root still
keeps the whole project back, the architect included.

### What grows for as long as the architect runs

The root and its work stay for good, so whatever grows with each round, message or event has a live part with an upper
bound, which is all that a round is given, a new session is filled with and a look at the page reads at first; what
passes out of it is kept in the store and read only when someone asks for what came earlier. The bounds of what a round
is given are in the data's table above; the page's are in part 2.

- The work's records: the engine reads a work's records through an index kept with them, which each reading brings up
  by the entries added since and checks for those alone (decision
  the-deciding-code-reads-the-records-through-a-kept-index). The records' lists are only added to: an entry is changed
  in place only through one method, which empties the kept index, so a reading with nothing added takes the index as it
  is kept, and a debug build holds an index caught up to one built anew at its first catch-up and every third after
  (decision
  records-change-only-by-entries-added-or-through-one-path-that-empties-the-kept-index). The copy of the records each round, ping or call is
  handed out with shares the index, which keeps what grows with the work in structures a copy shares whole and a
  change copies only in part (crate `decide`, module `shared`): the next change of the held work's index copies the
  nodes on the paths it changes, each of at most 32 entries, and not the index. The same index reads them as they stood before a place,
  as what a round was told as it began and the versions a round is given are read (`decide::told`, crate `carry`, the
  context manager), and with a return's finish supposed, as the blocks a return leaves out are tried
  (`decide::stuck_blocks`), with no copy of them. Read as a run began, which what a run was told is at each of its
  returns, the records cost what happened since the run began: the cost is bounded by how long a run lives, not by the
  work's history. Each list of the records can hold its entries from a place on (`Records::hold_from`, crate `decide`,
  type `List`): a position stays counted from the list's first entry, so the kept index reads on from where it read;
  each list holds its last entry, which the next place and the next name are read from; and a reading that reaches
  before what is held is refused, a panic in every build, as is a change that would leave a list holding none. The index
  kept of the records and its check are brought up to them before they are held, so that they have read what is dropped,
  and the entries added after are checked alone. Only records in order and at no fault are held, as others are read
  through their whole lists. An index built anew reads every entry, so it is refused of records held: after a change in
  place, or new entries out of order or at fault. So is a reading back to an entry dropped, such as the start or the
  returns of a run that finishes after, or the earlier versions of a question answered after. The work holds its own
  lists and maps kept by place with its records (`Work::hold_from`, crate `work`; type `Map` for a map, crate `decide`):
  each list from the place on, but its last entry; the moments from the one that covers the place, so that every entry
  held has its time; and each map kept by the places of a list's entries (why the item was cancelled or reopened, what
  was asked as a run finished, who acted in a moment) from the first entry its list holds, where that comes before the
  place. A map held from a key refuses, in every build, a reading or a change below it and a reading of the whole map.
  What the work keeps by a run, a call or a block, and its observations, are held whole, and a work whose records are
  not held is kept whole. Nothing holds a work so yet: W2-6b6 drops what lies before the window after each save, keeps
  the entries still to be read back to, and reads the work whole again from the store where the index must be built
  anew. Before it does, it bounds each reading that a held work would refuse: the store's seam, which looks in the work
  for the last entry it saved of each table, so a work is held only right after a save, and which reads a table it holds
  nothing of from its first entry (`store` `after`, `placed_after`); the maps kept by place, which do not yet keep the
  entry of their highest key, as the seam reads it (`acted`, `asked_at_finish`); the page's search and plan, which read
  why the item was cancelled and reopened whole; the driver's watching, which looks for a cancel among every cancel;
  the pauses after a work's end, found by halving (engine `letting_go_failed`), which a held work is to hold back to;
  and the turn, which starts over from the first moment.
  `Work::untimed` reads every list too, and only the store's whole load reads it, before a work is held. What still
  reads the whole records on the engine's paths, each to be brought to the kept index (the turn's stretches, the time
  bar and since when a work has waited on the owner read each past moment through the kept index before the moment's
  place, with no copy, by `decide::decide_before` and the readings beside it; only where the turn keeps a run at rest
  from its next round in a room that keeps the work from the turn is the work read from a copy of what it recorded
  before the place, as the engine reads a whole work):
  - what the context manager reads as a round is entered: of each block the round's cell is given, the versions the kind
    it is given in may give (`decide::versions_from`): those since the version the cell last worked from, the latest so
    many of `latest_entries`, every version of `all` and of `open_and_answered`, and of `open_and_newly_answered` those from the earliest version a
    question open, or answered since the version the cell last worked from, was written in, the questions open read
    through the kept index and those answered since from the answers since
    (`decide::questions::open_or_answered_since`); of a block it writes and is not given, the latest, or the version its
    return would write over. A datum given its latest is read from the version the cell last worked from however far
    back that is: the architect's P1 is given `notes` and `policy` as `latest`; K1 writes `notes` in its rounds, and P1
    runs only when a change of the policy is asked for, so each round of P1 reads every version of `notes` since P1's
    last finished run, a run of P1 having a round for each answer and each word of the owner. Bounding it is a piece of
    its own: the index keeping each block's versions that change its meaning, so that the test of what is new is one
    halving. The first version read has its meaning read back to the latest that gave one (the piece named below). The
    version the cell last worked from is read through the kept index: the cell's latest finish and that run's rounds,
    the block's version before that round, the latest a run of the cell wrote, read back from the latest, and the latest
    point the owner ruled on, read back from the owner's ruling. The cell of a run and the versions put in to a run
    (`Records::told`) are read through the kept index too. What the session holds (`held`) is read from the session's
    start on: the sessions back from the latest, and the rounds, fills, readings and versions put in since, each run's
    rounds, returns and finish through the index; where the line recorded no session, from the work's first entry. So a
    line of a work that never ends must begin its sessions anew, as the architect's does at the limit of its session
    (`anew_at_limit`): a line that only compacts records no session of its own after its first, and is read from that
    one each time. A check that a flow that never ends begins each line's sessions anew belongs to the flow's compiler,
    and is a piece of its own. The number of a version among its datum's (`Records::number`, `place`, `next_number`) is
    read through the kept index, and a question as it stood before a place by halving its versions and answers. The
    carrier works out only what the round may be given (`context::needs`): the results of the calls its run's rounds are
    given, the cut of each version of test results its kind may give, and what changed in each datum of the branch from
    the version the cell last worked from. It writes the file of each of those results that is cut, for that round
    alone, and a fork of an old round writes again the files of that round's cut results from what the work holds: a cut
    result's file is for the round it is given to (decision a-cut-results-file-is-for-the-round-it-is-given-to). A fork
    lacks the file of a result whose text the work no longer holds, and of a result of `version`, whose file is made by
    the compiled flow of the version the work is on, which a fork is not given;
  - the walk's meaning of a block's version, read back from the version to the latest that gave the block a meaning
    (`decide::walk`, `Meanings::meaning`). The engine writes each version of a cell's own questions as changing
    nothing, and so too the owner's answer that takes the option the question recommends, which is the commonest
    answer. So each walk reads every version of the questions back to the latest answer that took another option.
    Keeping each version's meaning needs the flow, and is a piece of its own, after W2-6b7;
  - what the judgments of a flow's rounds and calls read (`judged::Part::of`, `judged::judged`): every round and call
    of each work on the flow, worked out when the judgments are read, once for each time a work grew: by the page and
    the command line; by the architect's own `look` at items (crate `web`, `look/items.rs`), which reads every flow's,
    its own whole history among them, at each look after its work grew, about once a round; and by the architect's
    watching as a step of a work it watches ends, which reads the works of that work's flow and never the architect's
    own, on a flow of its own. Each round and call is to be worked out once, as it ends (W2-8a2).

  The engine's own taking of the things a work that never ends takes most reads through the same index what it asks of
  one run or one call: a run's start, rounds, returns and halts (the run's log as a round comes back among them), a
  call's entry and each time it was held, the calls held until a wait, the questions that stand unanswered, which is
  what a run is told of them, and of another a return names, that one by its name, and a block's latest version, the
  runs under way and the calls with no result, by which what is pending, unwanted, let go or at rest is worked out; and
  the next name from the last start and halt alone. Of a work that has ended, where it ended, whether it is stopped and
  whether letting go of what it holds failed or is done are read from the last cancel, reopen, merge outside the engine,
  release, finish, return and abandon, the first answer that its merge landed, which the index keeps, and the pauses
  after its end alone; records not in the order of their places are read whole (crate `decide`, test module
  `walk::ends`, and crate `engine`, `engine_loop::ending`). A run of CI, the cut of a call's tests and a call made again
  are each looked for among those kept since what they follow, and a clear is held to the last clear, which reaches
  furthest. What is new in an item is read from the last clear and the clears of everything the index keeps, and the
  follow that stands is the last; the message the owner marks is found by its number in the talk, or as a run's write at
  its place through the index. A test holds what is read to be the same before and after a turn of every kind, for each
  of these kinds: the owner's request, a round's try and its measures, a return that hands in, a failure and the pause
  it makes, the owner's pause and letting on, a return that asks for a call, the call held, its wait, its cut, its run
  of CI and its result, the host's question whether a call waits, two questions asked, of names new in every turn, and
  their answers, one of which takes the other option than the one recommended (see the meaning above), and the owner's
  words and the answer in them, and the owner's and the architect's messages in the talk, the owner's marks of a message
  and of a reply and the owner's clear (crate `engine`, test module `bounded`). The driver's part of a step reads
  through the same index, the work's tally and what is caught up beside it as the work grows: whether a round is under
  way on a line, where the work can come back to, the sessions it keeps warm by the latest round of each session that
  called the model and the pings since, the prices the reports tell (`prices::Learned`), the turn's stretches, and who
  acted on the work. A test of the driver holds what each step of one more request to a work that never ends reads to be
  the same after three requests as after two (crate `driver`, test
  `a_step_reads_as_many_entries_of_a_long_history_as_of_a_short_one`).
- The save after each step: the store reads of a work only where each of its tables ends, and writes what the work
  holds after that, so that a save costs the same however long the work's history (decision
  a-save-writes-what-comes-after-where-the-store-ends). What a work keeps by a key that is no place (what each round
  was given and took, each call and its result) it keeps in the order the keys came, which is the order the store
  numbers its rows in.
- What the work did: the runs that did something, a call of `act` or a finish that wrote a version holding something,
  are kept by the tally in the order of each one's latest doing, as the records grow (`history::Detail::did`). The page
  reads them a page at a time (`GET /api/v1/works/{work}/did`), found by halving that list, each with what woke it, its
  batches and its writes; the first page reaches back to the oldest run the owner has not read, at most a hundred, and
  three read before them. A run that did something again moves to the end, which moves only the runs that did something
  during its own life, and a catch-up of many entries at once orders them as one entry at a time does. Whether a batch
  was made, and the item each of its adds made, the store keeps under the call as the engine answers it (tables
  `act_batches` and `act_adds`), never read from the words of its answer, which change as the tool's file is reworded; a
  page reads them, and the owner's words its talks' entries name, once for the whole page. Every text an agent wrote is
  cut, a block gives at most ten batches and thirty acts across them, and so a block at every bound takes about 96 KB
  and a first page of a hundred and three about 10 MB, which a test holds under 10 MB; a page is a few KB as a rule.
- A part of the work's history (`GET /api/v1/works/{work}/steps`): the latest 50 runs, or the 50 before a place, read
  back from the cut over the steps alone, with the versions its steps name (the version each run started from and the
  one its meaning is from, and each write's), each read through the records' index by its place. Each block's count of
  versions and of those that hold something is read through the index, and the one cell that wrote those is kept by the
  tally (`history::Detail::writers`). What the rows of the part read from before it comes with it: when each of its
  cells ran before it, found among the cell's starts the tally keeps in order (`history::Detail::cell_starts`), and the
  calls made before it whose results started a run of it. The work's page gives its latest part, with of each block
  the versions the part names and those the page reads beside them (each block's latest, its latest that holds
  something, and the version the owner read of a section new to them); and the page reads each part before at the owner's press on the history chart's row of earlier runs,
  joining the parts read (`client/src/works/history-parts.ts`). It reads a part again only once a run it held open has
  ended; and as the latest part moves on with the work, it reads the part right before it, which fills the gap above
  the parts held, or drops them where that part does not reach them. The walk's view of a work still holds every version of every block (`decide::View::blocks`), which each read of
  the work's page builds whole, a leftover with no work named.
- The item's record: its changes are kept by the store's item in the order of their times as each is made
  (`store::Item::changes_by_time`), and the entries its work holds, what a person did to it and the owner's words and
  answers, by the tally as the records grow (`history::Detail::record`), with the pauses the engine made beside them. A
  page of the record finds where it begins in each by halving and walks back over both together, so that it reads its
  own entries and the versions of the blocks its writes name, and no other; its count is the lengths of the two. Look
  gives the course a page at a time before a time, the latest first, found by the same walk over the record and the
  engine's pauses together; it counts them all and names the view that gives the page before. What is kept grows by an
  entry for each, in memory, as the records do.
- The roots line of the console: since when an item has stood at a root is read from one entry of the latest end of an
  item of its project that depends on it, worked out once a read, and one of the latest time an item of its project
  stopped depending on it, which the driver keeps as each change of an item is made (`Driver::released_since`), not
  from every change of every item. That one grows by an entry for each item and project such a change named.
- The System view: each work's part of it is carried on from its part before as the work changes, and a read of the
  view takes of each part only what its span can show. Each list a part keeps is in the order of its times, put in its
  place by halving as it comes, so that a step back of the clock leaves it in order, and a read halves it from the
  span's start; the stops and the stretches a work held a slot and ran in keep their own order, and are read from the
  first whose latest end up to it reaches the span. A read visits the parts of works going on and of works whose part
  holds something at or after the span's start, and no other, the works whose waits are not known counted among those;
  the list of a project's works that the commits of its main are compared with still names every work
  (`outside::read`), and the parts are brought up to date by looking at the revision of every work the driver holds at
  each read (`Parts::bring_up`), each still growing with the installation's life. All time, the span of every week
  since the first thing recorded, still reads each part whole; it is read once as the owner picks it and again only as
  the owner picks it again, the view's line saying when, and meanwhile the Now part reads the week under way as changes
  come (decision the-system-views-all-time-is-read-as-the-owner-picks-it).
- The history of the lines: what each round of the work adds to it, and what the work spent in all, is worked out once
  as the round comes back and kept, not read again from every round at each step (decision
  a-rounds-history-is-worked-out-once-as-it-ends). So is what it tells its line's session: each step reads from it, as
  it reads the work before the walk, whether a line begins a new session, what its session was begun on and last
  held, the round a line tries again, and whether the round that ended missed its session's cache; the page reads the
  misses of a part of the history from it too. What is kept grows by a few entries for each round, in memory, while the
  work is held whole; the store keeps none of it, and a work read again from the store has it worked out again.
  The lines a round is judged by, the line of an act and the limit of calls are drawn from the history of every work on
  the flow: the driver keeps each flow's values in order, smallest first, each put in its place as a work's tally adds
  it, and a line reads its places with no sort (`history::InOrder`). A read after one more round reads that round's
  values alone; only where a tally starts over, as where a work under way is read again from the store, or a work leaves
  the flow, are that work's values taken out and put in again. A read asks only the works that changed since the read
  before how far their tallies stand, and the values of an ended work stay in their places once its records are let go
  (decision an-ended-works-records-are-held-only-while-read).
- The waits every work shares: what they read of each work's rounds (the latest round that came back under each
  account, each round that did not, and when each began) is caught up with the entries the work adds after each step,
  not read again from every round (`outage::Rounds`); what came back of a round that failed is shared with the work,
  not copied, and read again whole where the work is read again from the store. What is kept grows with each round: by
  its time; by the places it began and ended at, with whether it came back; by the account of its last try; and, for
  a round that did not come back, by an entry pointing to what came back of it. What the work adds to the judgments
  of its flow (`judged::Part::of`) is worked out from its whole records when the judgments of its flow are read after
  it grew, which no step of its own does; the sessions it keeps warm are worked out from its tally and the index kept
  of its records.
- What holds every work at once, which every work's bar and the time it went to read: the stretches a cause every work
  shares held a service's rounds, the stretches each work held or wanted the turn of its project, and the stops of the
  engine. The driver keeps them as the works change, not worked out of every work at each read. The outside stretches
  take in what each work's rounds took in since they were last read, and are worked out again from the earliest time
  that reaches (`outage::Outside`); only where a work's rounds are read anew, or a work is no longer held, are they
  worked out again whole. The stretches of the turn are kept by each project in the order of their ends, a work's taken
  out and put back from the first that changed (`turn::Turns`), so that a bar reads only the works whose stretches reach
  the work's first moment, or the start of the span it shows. The stops are kept as each is kept. What changed is taken
  in at the first read after a work changed, from the works changed alone, and a read borrows what the driver keeps,
  with no copy (crate `web`, `works::Holding`). As it takes a change in, the driver keeps the earliest time each part
  changed since the System view last asked: what holds every work alike, and each project's turns
  (`held_all::HeldChanged`, `Driver::take_held_changed`). The System view carries a part's stops on to that time and
  reads them again from there, keeping no copy of what holds every work to compare. A test holds the work of one more
  step on these to be the same after a year as after a week, and the driver's test harness holds what is kept to be what
  reading every work whole gives, and the times it says changed to be no later than where a copy before and after first
  differs, after each step of every scripted test. Two readings still pass over every work: what the driver works out of
  every work at once for a read of their state (`Driver::at_once`: the waits through every work's rounds, which works
  take, and the turns of each project), W2-8's and W2-6's; and the architect's `look`, which works out a summary and a
  bar of every item, a piece of its own.
- Tool results: a tool's result is kept whole only where it brings in what the store does not hold (`run_tests`,
  `fork`), as decision a-tools-result-is-kept-whole-and-given-cut says. What the engine works out from its own records
  is not kept again: the records keep what was asked and when. `query`, `version`, `look` and `item_text` say so in their files
  (`kept = false`). The engine holds such a text in memory only until the run given it has finished, so that the
  root's work does not grow in memory for as long as it lives; the page reads it from the message of the round it was
  given in. The result of `act` is kept: it says what its batch made, or every refusal, as they stood when the
  batch was made, which no later reading of the records gives, and a call whose result was not kept would be made again.
- A fork request takes its origin, cache references and tool-result references from the work as it
  stands when the request is made. The work history and the fork use the round's starting version to read its line.
  That version also supplies the line's read-only rule. The driver's tally finds the next attempted round of the
  historical session by a search. The first later attempt and any qualifying ping determine the cache
  reference, whose time the work finds by searching its moments. The tally indexes earlier rounds that received tool
  results and came back without a recorded failure. The fork reads those rounds of its run and the requested round's
  own inputs. Fork requests share the driver's index. The command line reads later rounds the fork left out in
  pages of twenty, in first-try order. Each continuation keeps the upper bound of the original request and reads
  the next page from the index. The driver keeps compensated sums of eligible reports by program and model, in record
  order. A ping supplies a report for the program and model that opened its recorded session. Pings that precede the
  opening try join the model's sums when that try is recorded. When the engine records the fork's first start, it
  gives the carrier a shared view of the sums. Each attempt uses that view to fit only the models with missing
  costs. Fits may differ at rounding and validity boundaries. The carrier marks costs it cannot determine as unknown.
  On restart the driver reconstructs the views of outstanding forks with the work's tally. Each recovery reads the
  files of its start and account retries, ending before the next outstanding start of the same round.
  The engine confirms each recovered charge is saved before starting the next recovery. If the charge is missing
  after the step, startup ends at fault and the next launch reads the outstanding starts from the store.
- A fork takes the credential metadata for the chosen account and its eligible backup from the current account index.
  A fork with a backup compares its session account's latest failure with the last recovery and successful check.
  The carrier compares that failure's reset with the time when the fork starts. Account moves read the latest
  eligible failure for a candidate without a check in the current wait. Settings and `look` read that failure for
  each live account. When a reply or retry moves the recovery position, the driver searches the affected work's
  failure index and updates its latest contribution to the account. A full limit query also finds when the limit
  began by searching for the earliest eligible failure in each work that still contributes one.
- A copy of the work: each round, call, ping and release the engine hands out is given a copy of the work, which
  it holds while it runs. Each text of the work (the content of a version, what a round handed back, the result of a
  call) is held once and shared by the copies, so a copy copies no text. The records and the rest of the work are
  still copied, in proportion to the work's entries. `research/work-copies-measured.md` gives the numbers before and
  after, and why this way was taken.
- How fast the store grows for an architect is measured on the test installation before the real one.
- The flow's limits count within one run or one row of runs, never over the work's life: a return sent back three times
  in a run, a cell's runs in a row that only ask for calls with no verified progress, no request new to their row and
  no change of the work's branch new to it,
  three of K1's runs in a row
  that each ask P1 for a change of the policy with no run of P1 between, the flow's one
  way round, and three of a cell's returns in a row that ask for no call and each leave the same versions of what runs
  it undealt with, with nothing new coming to it (decision every-way-round-has-a-limit).

### The overseer

What an act cannot do is no architect's: work on machines and software outside the system, such as installing a
program on a CI machine; GitHub's settings; the engine itself, such as starting it again or installing a new build; and
a fault of the whole system, such as the engine or GitHub being down, an account's limit spent or a token lost, which
an architect in the engine cannot mend, since it stops when the engine does. The overseer does these: a session of its
own outside the engine that the owner talks to, independent of every project's architect, with an AGENTS.md of its own
(`overseer/AGENTS.md`, which `overseer/assemble.py` puts together from `overseer/rules.md`, the constitution, the
principles, the tree's rules and the general rules). It also passes on to the owner what only the owner decides of the
system as a whole, such as the installation's settings or accounts; a matter of a project's own items the
architect asks the owner in the item's talk. It answers such a question for the owner only in the case
`overseer/rules.md` says in section 9. It keeps no item, no policy and no notes.

An architect asks the overseer with the act `tell`, naming `overseer` in place of a project (`work::OVERSEER`, a name
the settings let no project take). The batch keeps the request among the overseer's messages with the project's
architect (table `overseer_messages`), in the batch's scope, so that a batch keeps it with the rest or not at all.
`wf-agents wait` gives a line for each project whose architect has requests the overseer has not answered, worked out
of how far the overseer's words had read. The overseer reads them with `wf-agents overseer-messages <project>` and
answers with `wf-agents tell <project> --after <n>`, `<n>` the latest message it read: its words are kept among the
messages and written to the architect as an entry of `architects` ("The overseer:" and the words), in one scope, and
reach K1's next round. It may tell an architect something unasked the same way. The page shows a request among the run
that made it, as "Told the overseer", and the answer among what woke the next run.

A step no work of the engine can do, such as a setting of GitHub, is an item on the flow `outside` (`flow/outside`),
added under the items that wait for it, which starts by the order as any item does; the engine starts no agent on
it. Its two cells end the work, and its blocks are `outside_step`, written by the overseer with `wf-agents write`
(`done` with what was done, or `owner` with why it could not and what the owner is to do) and `owner_done`, written by the
owner on the page. D2 ends the work once the items it depends on have ended and `outside_step` is `done`. D1 applies
only where `outside_step` is `owner`, and waits for `owner_done`, which the owner's count reads as any block the owner
writes. `wf-agents wait` gives the overseer a line for each work that waits for `outside_step`, whatever else it waits
for: with the items it still waits for and where each stands, and with none once they have ended, which is when the
step is the overseer's to do. A step whose item is on hold, by its own hold or by the holds of every item of its project that depends
on it, has no line until the hold is lifted: the hold says the step is not to be done yet. The engine takes a person's
write of a block whose source is the overseer, and the architect's `act` refuses it (`OutOfReach::NotYours`, its words
`not_yours` in `act.toml`). A cell that ends the work may have a condition where a later cell that ends it has none: the
work always has a last such cell that runs.

When a work needs changes installed in the running engine, it depends on an outside item for the installation and
restart. In one batch the architect puts the required changes under the restart item and arranges the direct and main
dependencies as section 5 of its rules says. The overseer marks the restart done after the required build is running.

The overseer does the first four kinds itself and passes the fifth to the owner. Before any step that cannot be undone,
sends something outward, or touches keys or accounts, it asks the owner first; a pull request on the
project's own repository is not outward. Its rules say what it watches in `wait` and what it leaves to the architects.

## Part 2. The page

### The item window, by flow

The item window keeps its four tabs. The Work, Step and Usage tabs are the same for every flow. The Item tab shows what
the item's flow names, in the order it names it: each flow says in its `card` which of its data stand there, and, beside
the data, which of a few parts the page knows of every work: what the work does now, the rounds it ran with what each
did, and the item's talk. The card may also name a section: a table of the title the page shows over it, as the flow
writes it, the data drawn in it, and whether it starts folded. The first datum of a section is the one it shows; each
later text stands inside it, in a frame of its own, lit against the first, while it was written after the first's
latest version or a question of its cell waits, as a draft stands until the policy is written from it; the cell's
questions stand with it. A cell's words and a line's owner and agent messages are messages of the item's conversation,
drawn there, and the flow's compiler refuses a card that names one. So the page names no flow and no cell (principle
engine-knows-no-cell), and a flow whose work is not one change gets an Item tab fit for it. The engineer's and the study's Item tab stay as
they are.

A block's file may say what the page says of the block in place of the words it says of every block (`[page]`), and the
page shows it as the file writes it (principle definitions-shown-as-written). Of a run's write of the block, among what
a work did, it gives the words and whether the write is one of the big things the work did (`[page.written]`): a run of
P1 that wrote a draft is "Proposed a new policy", its words semibold, all of them, as a big thing the architect did, and
a block whose file says nothing is "Wrote" and its name. In a section of the card it gives the line of the version shown
(`version`, `{age}` how long ago it was written) and the button of the earlier versions (`earlier`, `{n}` how many); a
block whose file gives neither is said in the words of every block: who wrote the version and when, and "Show N earlier
versions". A folded section says in its head how many lines its datum holds, as the
engine counts them for `most_lines`, and when it was written.

### The architect's Item tab

The project's root item opens like any item, and its Item tab shows, in this order:

1. **What it did**: a block for each run that did something, newest first, a run that only read doing nothing and
   standing in none. A block says when the run did its latest thing, which opens the run on the Step tab; what woke it:
   the owner's words in an item's talk, after the item ("The owner said in #43: …"), an entry of what happened or another
   architect's words as the engine wrote them, or a new version of a datum in the words its block's file gives, the
   first three and how many more; every batch of acts it asked for, the latest first, each act on a line in the page's
   words with the item it reaches as a link and its title as it stands today, which pointing at it says, or the title an
   add gave it ("Added #45 Show the policy on the page, under #40"), with what it set beside the item, an observation's
   title in the page's font and names and numbers in the monospace, adding, pausing and cancelling semibold, at most
   thirty acts across the run, the batch's reason, and the engine's answer only where the batch was not made; and each
   version it wrote, in the words its block's file gives ("Proposed a new policy", semibold whole), a link to the
   section of the card that draws it. The runs new to the owner stand on the ground of what is new, the head counts
   them, and the line "Read up to here, 3h ago" stands under them; the page reads them back to the oldest the owner has
   not read, at most a hundred, and three read before them, and the ten before the oldest at each press. As the engine
   says what the work did changed, the runs from the oldest one held that was under way are read again: a run that did
   more stands once, at the top, and the run the owner sees stays where it stands. A text an agent wrote is cut at the
   engine's bound, and says so; the whole is on the Step tab.
2. **Conversation**: the root's conversation, as every item's conversation is drawn: its messages in order, each
   naming who sent it and to whom, what the owner and P1 said to each other of the draft among them, and the item's
   one draft. Its recipient is chosen among buttons, the architect by default, and on a root the architect is the only
   one. Send, or Command and Enter, sends the draft.
3. **Policy**: the policy in force, "In force since 2d ago, when you followed it", and, inside it while the draft is
   not adopted, the draft in a frame, "A new draft waits for you · 40m ago", the word New after it while the engine
   counts the draft new to the owner, the lines that differ from the policy in force lit, and no ground under the draft
   as a whole, with the question `follow`, "Follow this policy?". The earlier policies are a press away, "Earlier
   policies (2)". Answered questions are not shown.
4. **Notes**: folded at first, its head saying how many lines the notes hold and when they were written, and the word
   New after its name while the notes are new to the owner; opened, the notes as they stand, with no ground under them,
   the earlier versions a press away, each with what changed, since the owner can read what an
   agent keeps for its own use (principle what-an-agent-keeps-is-readable).

There is no Now, Rounds or Agents section: the round under way and the state stand in the window's head, and what
waits on the owner in the counts at the top of the page; what the architect did replaces every run; and what the
owner and the architect's line say to each other is in the conversation. The flow's `card`
names these in this order: `@did`, `@talk`, the section `Policy` of `policy`, `policy_draft` and `p1_questions`, and the
section `Notes` of `notes`, folded; the words of the policy section are in the files of `policy` and `policy_draft`. A version
of the flow kept while its card named `@now` and `@rounds` reads them as naming nothing.

What grows is shown by its live part first, with the earlier a press away. On the Console the root stands at the left
of the project's tree, its card saying the architect's state in a few words and counting what it waits on the owner for,
and, in place of how long a work has gone on, which tells nothing of a work that never ends, what the architect spent
over the last 24 hours: the amount alone, in the warning colour where it is past the line of what the architect spent
over each of its own past days, back four weeks, and plain while fewer than the 19 whole past days a line needs have
passed: the first warning can come 20 days after the architect was added, its 19 past days and the last 24 hours (decision
a-work-that-never-ends-is-held-to-no-budget). A line is drawn unless the architect spent nothing on nearly every one of
those days. The architect has no budget, and waits for none of its spend or its time.

### The other items' windows

- An item's talk stays in its Architect section; its answers now come from the project's architect.
- The item's record of changes, which the engine keeps, is shown, each change with who made it and why, so that the
  owner reads the architect's changes where they happened.
- The architect's remark on a question stays where it is.

### Counts, and the Flow and Works views

The question `follow` is counted in the one count of what waits on the owner, and the architect's unread messages in
the blue number, as every cell's are (principle one-count-of-what-waits). The flow `architect` is drawn on the Flow
view as every flow is; on the Works view the architect's work is a row like any other.

## Testing it

The architect is built in the owner's session, beside a test installation, and tuned there before it is installed:

- a data directory of its own, apart from `wf-agents-data`, with a new store, its own port and page, and the engine
  built from the branch the work is on;
- two small test projects, local git repositories with no GitHub, so that two architects can talk;
- cases run one by one, the owner watching: an architect started with no policy asks for one; the owner asks in an
  item's talk and the architect reads the item first; a work merges and the architect narrows its item, and the next one
  in the order starts as the slot comes free; a question comes and the architect writes a remark, or answers it with the
  switch on; an engineer asks how to split a work; one architect needs an item of the other project; the owner has the
  policy changed and the architect moves items for it; the context reaches its limit and a new session goes through L1;
  an architect needs something outside the system, asks the overseer, and acts on its answer.

## The order of building

1. The flow's files: the flow `architect`, its cells, data and line, the rule sets, the tools. Built.
2. The engine's changes part 1 asks for. Built.
3. The test installation, and the cases above.
4. The page. Built, for the owner to tune as they use it.
5. The real installation: each project's root added over its deliver items, its architect started with a policy the
   owner settled, and the architect session and its notebook taken away; the lines of the notebook move into each
   project's first policy. The session beside the engine becomes the overseer's, started in `overseer/`; the untracked
   `architect/.claude/` of the checkout is left there and taken away by hand. `wf-agents wait` then gives only what the
   overseer handles. Pull request 695, whose changes of the architect's rules are in the `architect` rule set, is then
   closed.
