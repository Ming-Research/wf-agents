# Data and context

What decides which cell runs next, and what decides what a round is given, are two things, and they are kept apart.
Which cell runs depends only on the data: on which of it is new and not yet consumed. What a round is given depends
only on what the context of its session already has. Neither reads what the other keeps.

Whatever a cell needs is brought under this as data with versions, and no second way is made where this one serves.
A cell knows only its data (principle a-cell-knows-only-its-data). The document speaks of the data and of the context
only. What else the flow has stays as it is and is not said again here: the conditions a cell runs under, the limits,
the owner's pauses, when a work is at its end.

## The data

1. Everything a cell works from and everything it produces is data. Each piece of data has versions. A new version is
   added to the ones before it, and none is written over.

2. A new version comes from outside or from a cell. From outside: whoever made the item writes its background; the
   owner answers, speaks or rules; the owner lets the work on, first or after the item was reopened (`start`); the
   items the work depends on end or are reopened (`dependencies`); the branch the works merge into moves (`main`);
   the works checked and merged together with it, in order, change (`lot`);
   the design tree of the project changes (`tree`); the files a work changes among the project's expected values or
   its protected paths, or why it changes them, change (`expected_files`, `protected_reasons`);
   a cell's specification changes (design document
   `changed-flow-walks-the-records`). Each of these says that something happened outside the work, and runs a cell
   only where a cell watches it. From a cell: what it hands in when a round of it ends. The code a round commits is
   handed in by that round, read from the branch as it ends (`head`). Two data are neither: `asked`, which the engine
   works out from the questions (33), and a cell's `handed_in`, which the engine writes yes as the first run of the
   cell that deals with something finishes, so that a cell whose condition reads it runs until it has handed in once.

3. The design tree's version is its commit with the id of the tree at it, and it has a new version whenever the tree
   changed, whoever changed it and wherever: on the branch the works merge into, or in the work itself.

4. The data carry themselves forward in this way: each new version takes the work from one state to the next. An agent
   is the tool of such a step, and nothing more.

## Which cell runs

5. A cell names three sets of data: those it watches, those it only reads, and those it writes, its outputs. A datum it
   watches runs it; a datum it only reads is given to it and runs nothing. Of each datum it watches the cell has
   consumed the versions up to one of them, and the datum is new to the cell while a later version is new to it: one
   the cell did not write, and none of those that are new to no cell (9, 30, 31, 39). At a cell's first round nothing
   is consumed yet, and everything it watches is new. A cell that starts to watch a datum, as a changed flow makes it,
   has passed the versions written before its latest finished run: they are not new to it (principle
   flow-change-spares-works). Messages to a line and questions are not passed this way.

6. The engine chooses by this. Going through the flow from its start, it takes the first cell that watches a datum new
   to it and that the flow lets run, whether a cell before it or after it wrote that datum, and runs it for one round.
   So a judge's point reaches the maker before the next judge looks, and that judge sees what the maker made of it.
   Entering a cell means this: each round is one entering. A cell may gather what runs it (decision
   a-cell-may-gather-what-runs-it): its file's `[gathers]` names data it watches, how long the earliest new version of
   them waits at most (`wait`) and how many new versions run it at once (`versions`). While every datum new to the
   cell is one it gathers, fewer of their versions are new than that count, and the engine has not recorded that the
   earliest has waited long enough, the work waits at the cell, as it does for a slot. The engine records it once that
   time has come, and the cell then runs for all that is new to it. Anything else new to the cell runs it at once, with
   what it gathered. A cell that gathers names at least one datum and takes no turn of its project, which a work
   holding it would let go while it waits, and not take back; the owner's words, a block people write and a datum that
   interrupts cannot be gathered.

7. Nothing else runs a cell (principle a-cell-knows-only-its-data). The engine knows nothing of sessions either: a
   session that is reopened runs no cell, and changes only what the next round in it is filled with (15). Where a cell
   of the line is given the datum `session`, the engine writes that datum as it begins the new session, saying why,
   and the datum runs the cell, as any datum does (decision a-session-is-compacted-at-the-installations-number).

8. When the round ends, the versions of what it says it has dealt with are consumed, and are old to this cell from then
   on; what it did not deal with stays new, and the cell is entered again for it. What is consumed is what the round was
   told of: of a datum the cell takes as its new entries up to a bound (17), the earliest so many new ones, from which
   the engine starts the run, so that the later ones stay new and run the cell again. A round that fails or is given up
   before its end consumes nothing. Data become old in no other way: a datum new to a cell that the flow does not let
   run yet, its precondition not holding, stays new, and the cell runs once the precondition holds. A precondition that
   only a source outside the work can make hold, such as the items the work depends on having ended, of a cell a run of
   which has finished, holds back the run the walk comes to after it, and the work waits at that cell for it as it does
   for the others; before such a run has finished, it holds the work at its own cell. Where, besides, none of the cells
   that write what a precondition needs has ever run, the work has not begun: it waits, not at the precondition's cell,
   but at the first cell before it that applies, no run of which has finished and which has no version of any block that
   runs it, for the first version of those of its blocks that a person or a source outside the work writes, which no one is asked to
   rule on. A line's messages is none of those: a message asks a line to answer, not to do its work, and reaches a line only
   once it has joined the work. So a work that has started and
   comes to depend on an item finishes the round it has under way and waits where it stands, going on from there once
   the items have ended. A return that deals with nothing, asks for no call and writes nothing that
   gives its block a meaning (9) is taken as it is: what ran the round stays new, the cell is entered again for it, and
   the cell that leaves it as many times in a row as its limit of leaves allows, with nothing new to it, waits for the
   owner (6). One that writes such a
   version while it deals with nothing is sent back, since what it wrote would reach the cells after it while its own
   cell is entered again for the same. A return whose cell waits for a question (32) is neither sent back so nor counted
   toward that limit: it leaves what ran it for after the answer.

9. What the round hands in becomes new versions of the cell's outputs. They are new to the other cells that watch them,
   and not to the cell that wrote them. A round that hands in nothing new makes nothing new, and no cell runs because of
   it. The same holds for a version its writer hands in as changing nothing in meaning: it is kept, and is new to no
   cell, and for a text that holds nothing, where none was written before it or the one before holds nothing, and always
   for an entry added to a record of entries, as the owner's words are (decision meaning-told-by-the-writer). A return
   that names as handed in so what its cell writes in a dialogue (36), or a block with no version before it, is sent
   back, for what is written in a dialogue is meant for the other side and is always new to it, and a first version has
   nothing before it to leave unchanged; the walk keeps reading such a mark as it always did, so that what is recorded
   replays. A change stops there. What a round committed to the work's branch is handed in by the round that ends its
   cell's work: a return that asks for calls, or a round entered for the owner's words while the cell waits for results,
   hands in none of it. While such a cell waits, no read of the branch (another line's round, the first read after
   taking main in, the engine's acts) takes its head or design tree; the run entered for the results hands in all the
   branch holds beyond the records. So no cell runs on a branch whose work is not finished (decision
   a-version-read-at-a-rounds-end-is-that-rounds). A return of another cell that deals with what an act of the engine's
   after its cell wrote is still held to leaving new a block that act reads; where it may not read the branch, the
   engine looks at the branch for those blocks and takes nothing, and a commit it sees answers the act, which runs
   once the waiting cell's run hands the branch in.

10. Between two rounds of a cell a datum it watches may have gone on by several versions: two cells before it went back
    and forth, or people wrote more than once. What a cell last worked from is therefore a version of its own, which
    need not be the one before the latest: the latest of what it consumed, what it wrote itself, and what the owner
    ruled on (39), since a point the owner ruled on is new to no cell, and so what came before it is no change to the
    cell. That is the version a round is told, and what is sent of a datum given the last and the latest is what changed
    since it; which versions are new to the cell, and so run it, is decided from what it consumed (5). How far a run is
    told of a datum is the latest version, but of a datum the cell takes as its new entries up to a bound, the last of
    the earliest so many new ones (8, 17). As a run begins, the engine records this version with the reason the run
    begins for, beside the one the cell consumed, so that the owner's page names the version a round was told, and a run
    recorded before it was has only the consumed one.

11. The engine tells each round which of the data it watches are new, and for each of them the version the cell last
    worked from (10) and the versions new to it that changed the meaning, as the walk reads them, never only the latest:
    one by its number, and more by the first, the last and how many, so that a round is told little however many came.
    Of a group, it is told so of each of its blocks that ran the round, by the block's own numbers among the block's
    versions, which are the numbers the headings of a message give and the tool `version` takes; the line begins with the
    group's name, which is what the round names as dealt with, and names the blocks after it.
    Of a datum the cell takes as its new entries up to a bound, they are those the run was told of (8). What the cell
    does when a datum it watches is new is said with that datum in the cell's definition, and the cell's task says how
    the agent brings its outputs up to date for it.

12. Data that a cell watches or reads as one, such as the blocks of the plan, may be named together as a group. A new
    version of any of them is new to a cell that watches the group, and the round deals with the group as one, by its
    name.

## The context manager

13. For each session the context manager reads which versions reached it and which it wrote. The manager calls
    these versions held. That tells the manager what it has already given, even when the program has summarized
    the session and the summary may have left out details.

14. The context manager chooses no cell. Each time the engine runs a cell for a round, the manager compares the data
    the cell watches and reads with what the session has and fills in what is missing, each by its kind (17), in the
    order the cell names them.

15. A new session, including a replacement for one the program lost, starts empty. Its first round is filled with
    all that its cell's data ask for, from the top. What every cell is given alike comes first (principle cache-order).

    Only lines with `anew_at_limit` and a shared `agents.levels.<level>.new_session_at` limit start fresh
    between runs. Otherwise each program
    can override when the program compacts with `compact_at`. Without it the program decides.
    A compaction continues the same session. The hook counts it. During a round it prints just the reminders
    (`after_compaction`) of the tools the cell may request, in their order on one line. A ping or fork has none.
    For example, `version` can retrieve the original block text and `query` can read the work's records with SQL.
    This helps only when the agent knows what was missed. New versions and results still reach the next round
    as in any continuation (decision compaction-keeps-the-sessions-history).

16. Whether a cell runs is never the manager's matter, and what is filled is never the engine's. The one thing the walk
    reads of a kind is the bound of a datum taken as its new entries, since it says how far a run is told of the datum,
    and so what it consumes (8); the manager fills what the run was told of.

An example. The cell that implements writes a doubt about the plan, in the dialogue it holds with the plan's writer
(36), in a session they share. The doubt is new to the writer, which watches that dialogue, so the writer runs next.
The session wrote the doubt, so nothing is filled. Had the session been
reopened after the doubt was written, the writer would run next all the same, and the doubt would be filled, since the
new session lacks it.

### Project notices

An ordinary engineer or study agent round reads the active project notice when the engine offers the round. A notice
change starts no run, sends nothing to a running round, and changes no wait or merge turn. Engine acts, architect
rounds and dedicated message-only rounds receive no notice. A session is sent a new active revision with a statement
that it replaces all earlier project notices. When a session last held an active notice and the project's current
state is inactive, it is told that all earlier notices have expired. The fill records the revision or withdrawal
state, and the engine counts it only when that attempt reached the session. A new live attempt uses the current
state and a historical resend uses the saved message.

## The kinds of what a cell is given

17. Each datum a cell watches or reads is given in one of seven kinds, which says what the context must hold of it when
    the cell runs.

    - **The latest.** Only the latest version.
    - **The last and the latest.** The version the cell last worked from, and the latest, so that the agent sees what
      changed between them.
    - **All of it.** Every version, as with a dialogue.
    - **The latest entries.** Of a record of entries, each version an entry beside those before it, as a line's
      messages and a cell's questions are, the latest so many versions, as many as the cell's file writes with the kind
      (`{ latest_entries = 20 }`), or every one where there are fewer: so that a work that never ends is not given
      more each round. Which data are records of entries their files say (`records_entries`). Of a record of waits the
      owner is to clear, its file also says that what a cell does about each entry is verified (`verifies_dispositions`):
      an act that clears a wait or says why it is left to the owner breaks a streak of calls, and a return that names the
      datum as dealt with while an entry its run was given still stands, with no such act among the calls made since the cell last dealt with it, is sent
      back, where the architects answer.
    - **The new entries.** Of a record of entries the cell watches, each version later than the one the cell last
      worked from, up to as many as the cell's file writes with the kind (`{ new_entries = 100 }`): the earliest of
      them where more are new. The run is told of those alone, and dealing with the datum consumes only them (8); the
      later ones run the cell again, and the round is told how many wait. So a cell that deals with every entry, as the
      architect's does with what happened in its project, is given each one, oldest first, however many came while it
      did not run, is never given one it already worked from, and is never given more than the bound in one round.
    - **The open and newly answered questions.** Of a cell's questions, the latest version of each question that
      stands with no answer, and of each answered since the version the cell last worked from, its latest version and
      the answer. A question answered before that version, and one withdrawn, are not given.
    - **The open and answered questions.** Of a cell's questions, the latest version of each question, and each version
      of it that was answered with the last answer to it. A version asked anew or withdrawn over before it was answered
      is not given. An answered question the engine asked is given with a short line in place of each file difference;
      the tool `version` gives it whole.

    The last five are filled alike: each version the kind gives that the session lacks, whole. The compiler refuses
    the latest entries and the new entries of a datum that is no record of entries, and either kind of questions
    of a datum that is no cell's questions. It refuses the new entries of a datum the cell does not watch,
    writes, or that reaches a round under way (`interrupts`): a datum only read is given from the latest at each run,
    a cell's own entries move the version it last worked from past the one its run was told of, and a version put into
    a round under way is told past those given, each skipping entries never given.

    At a cell's first round there is no version it last worked from, and a datum of the second kind is filled as its
    latest. Where the session lacks the version the cell last worked from, as one reopened since does, what changed
    since that version is filled all the same, once in the session: after the latest whole where the session lacks that
    too, and alone where it holds it. Where the change would be longer than the latest, the latest whole is filled in
    its place, saying which version the cell last worked from. So a cell that looks again at what it looked at before
    sees what changed in its first round, however its session began (decision
    a-datum-is-given-in-a-kind-its-cell-chooses).

    The manager omits the text of a version the session has already received or written. A heading may still name
    it. The system prompt says where the text came from and that the tool `version` gives it again (decision
    a-held-version-is-told-where-to-be-found).

    Any other version of a datum a cell is given, the cell asks for with the tool `version`, by the datum's name and the
    version's number among the datum's, the number a round is told it by, and is given it in the next round as a
    datum given as its latest is filled (decision a-cell-reads-its-datas-versions-by-version).

    The engineer and architect flows use `item_text` to read stored block contents of an item. An item number lists its
    readable blocks, a version list gives each readable version's number and provenance, and a text request reads the
    latest readable version or a named version. The flow at the time of a write determines whether the version is
    readable. The tool omits old cell dialogues and versions written before the work has a retained flow version.
    Reopening a work makes later writes readable where the installed flow allows them. Version numbers keep their
    original positions within the block, so the list may skip numbers.

    The block directory pages over an index of readable versions, checking at most 32 entries and one lookahead per
    request. Directory continuations name only readable blocks, and text continuations keep the version they started
    from. A fence preserves the end of the text when a tool result is trimmed on its way to the next round. A reply
    takes at most 49,152 bytes.

    A version, and what changed in it, is filled whole only as far as a bound in the flow's words allows
    (`agents/message/given.toml`). One longer is filled as its beginning and its end, with the lines and bytes left out
    said where they were and, after it, that the tool `version` gives it whole: so that no one version makes a message
    longer than the model takes. A block whose file says it holds test results (`holds_test_results`) is filled with
    what each test said cut as well, to the bytes the words of the tool `run_tests` allow, so that one test does not
    take the room of the others, and is told, as any version cut, that `version` gives the whole; a result of that tool
    is given the same way, with the file that holds the whole result. If a request names workflows started by the
    push, both views leave confirmed successful checkout output and recognized runner headers in the whole result.
    When sections still exceed the bound, both views reserve room for ordinary check and measurement conclusions
    and a first excerpt from each named workflow. A confirmed failed checkout gets priority within its workflow.
    A block's file may set a smaller bound for its own versions
    (`given_bytes`). The records hold every version and the full output. A call of `run_tests` or `fork` whose result a
    datum holds (`test_runs`, `fork_runs`) keeps it there once, whole, in the datum's version: the call's record points
    at those bytes, and everything that reads the result reads them there. A work that has ended takes no version, so
    there the call's record keeps the result.

    The results of tools a round is given are bounded together too (`agents/message/results.toml`): counted from the
    latest, each is given whole as long as the whole given so far is within `bytes`, and the latest always is; the
    first that would pass it and every older one is given under its own heading as one sentence. A result whose tool
    keeps its results, as a run of the tests or a fork, or whose call read the project's host, is written whole to a
    file for the round, and its sentence says how many bytes its whole is and which file holds it. A result of a tool
    that keeps none (`item_text`, `look`, `query`, `version`), which is worked out again when asked again, is written to no file
    unless it is cut, and its sentence says to ask for it again. A result left out counts as given: the session holds
    it, and a later round of it is not given it again.

    An entry may name an item, as each entry of `talks`, a message to the project's architect in one of its items, does. Where the
    datum's file says so (`names_item`), a round given an entry new to its cell is given the item whole after the
    entry, in the entry's fence, as the view `item` of the tool `look` gives it at the moment the engine's loop hands
    the round out; an item that several such entries of the round name is given once, after the latest of them. The
    records keep the entry alone, and the round's message keeps what the round was given.

18. The kind belongs to a cell's datum, not to the data: two cells may take the same data in different kinds, and two
    cells that take the same record as their new entries each consume it as far as their own runs were told of it.

19. Where several data are new in one round, each is filled by its own kind, and none changes how another is filled.

20. The kind says what is filled. What the agent does with what is new is said with the datum and by the cell's task
    (11): to make an output anew, or to bring the last one up to date. An output brought up to date may be handed in
    whole.

21. A cell is given a block it writes only where its file reads or watches it. A cell that brings an output up to
    date reads it, and is given its latest version, whoever wrote it, where its session lacks it, as it is given, of a
    datum of the second kind, the latest or what changed since the version the cell last worked from; one that makes it
    anew does not read it. Compiling the flow
    tells its writer of each block an agent cell writes and is not given, but the verdicts it hands in, which are
    judged anew each round (37; decision a-flow-compile-reminds-of-a-block-written-and-not-read), and does not stop
    it.

22. How far a change travels follows from this. An output made anew is a new version each time, so the change reaches
    the cells after. A round that brings its outputs up to date may find that they stand as they are and hand in
    nothing new, and the change ends there (9).

## What an agent reads by itself

23. Not everything in a context is data. What an agent reads on its own account, the files of the design tree and
    the code, is in the context of the session that read it and nowhere else, and the context manager cannot fill it
    in. Of the tree it fills in the version, the commit and the id of the tree, and what changed since the version the
    session read, as the files that changed, so that the agent reads those again; where the session has read none of
    it, it says so, and where the cell last worked from an earlier version, gives the files changed since that one
    too (17). Of the work's head it fills in the version, the commit, and what changed since the version the session
    read, as a command that shows what the work itself changed; and, once in the message, a command that shows the
    whole change of the version from the main it holds, as the engine read that main, so that no branch called main in
    the work's directory decides what a review reads (decision the-reviews-take-the-head-and-the-head-runs-the-check).
    The entries of the tree that a datum names are data, and are filled in as any datum is (25).

    An isolated fork reading design files takes the tree version that the attempt at its starting message held.
    It asks for paths and line ranges through its return. The engine checks them against the recorded Git tree and
    sends the reply to the same fork. That exchange belongs to the fork, leaving the source round's fills as recorded.

24. `AGENTS.md` is not data. It is in the system prompt of every session (decision
    the-projects-files-as-the-work-has-them): no cell watches or reads it, and none runs because of it. A session that
    was open when it changed does not receive the change: its line begins a new session at its next round, which begins
    with the new one. Giving it as data, so that an open session was told what changed, was turned down: that case is
    rare, while the datum was listed in the first message of every cell, and an agent copied it whole into what it dealt
    with and had its return sent back (judgment on how rare the case is, not measured).

25. The design tree is read by the agent, which chooses what bears on the problem. The cell that reads it for the work
    at its start names in `tree_entries` each entry of the tree that bears on the item, one to a line, and the cell that
    writes the plan, or brings it to another option, names it again, whole, where the plan reaches further. A cell that
    reads `tree_entries` is given, in place of the names, each entry named whole, under its file, as the tree's latest
    version on the branch has it, and each name that version no longer holds said so; the tree's format, which the
    flow's files give (`agents/tree.toml`), says how an entry is found and named. A return whose line names no entry of
    the tree at the head of the branch is sent back. From the entries the agent reads further as the tree's rules say,
    for what they leave out. A session reopened is filled with the entries as with any datum it lacks, and nothing reads
    the tree again for it; one of a work that has no `tree_entries` yet has nothing to be given, and reads the tree for
    itself, as the rules say. The tree runs no cell: a changed tree reaches the next cell that enters the session as the
    files that changed (23), and the entries given before stay as the session took them.

26. A compaction during a round neither ends it nor consumes any data (8). If the program loses the session, a new
    one begins with the round's full input.

## Data that more than one cell may write

27. Some data may be written next by either of two cells, as the plan is by the research and by the deep research.
    Which of them is in charge is decided before both: the cell that decides hands in the answer, and that answer is a
    condition of its own next round as it is of the other cell's. From then on only the cell in charge runs, and the
    way forks right where the two cells stand, not after one of them. A later cell on the line of the one in charge may
    write such data too, under the same condition, as the questions' cell brings the plan to the option taken.

28. What another cell says to whoever is in charge is a dialogue (36), which each cell that may be in charge watches;
    the flow's condition says which of them acts on it. An agent is never left to choose where to write by who is in
    charge: where there is one place to write, nothing can be written to the wrong one. The cell that takes charge from
    another also watches that cell's questions, so that an answer the other can no longer act on reaches the cell that
    can.

29. A round is told the line of the cell that wrote each version, and never the cell. Of a version a person wrote, it is
    told who the work kept for it: the owner, the architect (who writes for the owner), or a session by its name, and
    that none was kept where none was. So is what is put into a round under way to have it hand in what it has.

## Questions to the owner

30. A cell that may ask the owner a question has a datum of its own for its questions, which it writes and watches. A
    question asks for a choice and says whether the work waits for the answer (principle a-question-is-a-choice). The
    choices of a plan are put to the owner by the cell the flow has for it on the line that wrote the plan, once the
    plan's reviews passed it; a study asks where its conclusion turns on a choice; any other cell asks only what the
    standard in the words every asking cell is given allows. An answer is the option taken, with, marked as why, the
    reason whoever answered gave, written as the next version of that datum. A version that asks, whoever wrote it, is new to no cell: an answer is
    new to the cells that watch the questions it answers, the cell whose questions they are and the one that took charge
    from it (28), and the one that acts follows the option taken. A session reopened is filled with the answer as with
    any datum.

31. An answer that changes nothing the cell goes by is kept, and is new to no cell (9): one that takes the option the
    cell recommends, to a question the work does not wait for. An answer that adds nothing is refused and kept
    nowhere: one to a question as it was asked before it was asked anew, and one that takes again the option the
    question as last asked is answered with.

32. A question the work waits for holds the work at the cell whose question it is, or at a cell that named it as
    below, while the cell applies and no
    answer stands to the question as last asked: no later cell runs, and the cell is entered meanwhile only for the
    owner's words or answer (35), for the results of calls a round of it asked for, and for what has come to it from
    before it or from outside the work after the latest version of that block a run of it was told, or as a message
    from another agent to its line, since a question asked on what the cell was given may be answered or undone by what
    came after: the cell runs for that as for any input, is given the question, what it left undealt and the results it
    is owed, where all are in, and withdraws or asks it again. A message counts as having come after even where no run
    of the cell was told one before, but only one the next round would be given: one beyond what a round is given
    enters nothing until those before it are dealt with, and one at its exchange's limit enters nothing by itself. What the cell was told when it asked and did not deal with, what only a later cell wrote, a judge's opinion of what the cell
    wrote, and anything while no run of the cell was told the block (a question the engine asked of it ahead of its
    first run, with another cell's round, stands on no input of the cell's) do not enter it. While the cell is skipped
    it does not run to take the answer, so its question holds nothing: it stays, can be answered ahead, and says why its
    cell does not run; once the cell applies again it holds the work again. A cell asks or revises a question under `name`.
    To withdraw an unanswered question that it or another cell of its line asked, it gives the name in `withdraw` and the
    reason in `why`; the withdrawal is a version of the asking cell's questions. The engine sends back a withdrawal of a
    question that no cell of the line asked, that does not stand or that the owner has already answered. The item's
    window keeps a withdrawn question where it stood, with the reason, and nothing of it can be picked.

    A return of a flow that says `named_waits` may also name, in `waits_for_questions`, unanswered questions its cell
    cannot go on without, whoever asked them: each holds the work at that cell as above. The engine keeps the names with
    the finished run. A later run entered for the owner's words or answer or for results alone keeps them where its
    return leaves the field out; an empty list ends the wait; a run that new input released ends it unless its return
    names them again. A name of no question that stood unanswered as the round began is sent back, and so is a wait that
    leaves nothing that ran the cell new to it; what is sent back is taken as not written, so a wait that stood goes on.
    A question answered while the round ran is dropped from the list, and only questions with no answer are kept. Such a
    wait counts toward neither the limit of send-backs nor the limit of leaves.

33. Every agent's cell reads every cell's questions, so that what was asked and how it was answered is known to all:
    each question as it stands and each answer given (17), or, in the architect's flow, whose work never ends, those
    that stand and those answered since the cell last ran (45). Whether a question stands with no answer to it as last asked is worked out by the engine from all of
    them, as `asked`. A cell that is not to run while one stands has that as its precondition, and watches `asked` so
    that an answer runs it again, as the check before the merge does. The architect's remark on a question is no
    version of any datum and runs no cell: the owner reads it with the question, and the architect reads it with the
    question's item, in the view `item` of the tool `look`, which a round given an entry of `talks` is given after the
    entry (17).

34. A question the engine asks of a work, such as whether a change of a protected file may merge, is asked in the
    questions of the cell the flow names for it, one that can change the work as the answer asks and can be spoken to:
    in the engineer flow, the implementation. Of a protected change it recommends letting the change merge. Asked
    early, as a round of a cell that may change the work ends, it does not hold the work, which goes by that option
    until the owner answers (31); asked by the check before the merge, it holds the work (32); and the check does not
    pass while it stands unanswered (33). Where it is asked is the flow's, and never follows who made what it asks
    about (principle a-cell-knows-only-its-data). A change of a text agents are sent is asked about only where it goes
    over its ceiling or does more than change words (`texts-agents-are-sent.md`).

    A question about completing without changes belongs to the merge hold its check was given and to that check's
    route. The engine leaves a late question out of the standing questions if its hold or route no longer applies.
    It withdraws an unanswered question when its hold changes or the work returns to the ordinary merge route.
    The shared question definition supplies the words saved with the withdrawal, even if the route has been removed.

    The engine also asks the question a test of an answer names. Such a test, the condition of a cell, holds where the
    owner answered that question, asked after the latest version of each block the test reads, with the option the
    test looks for. The test gives the question's words, what it asks and its options; the engine asks it in them, in
    the questions of the cell the test names, which writes every block the test reads, as each run that wrote one of
    them finishes, after the run's own questions. It does not wait for the answer, and recommends the option the test
    looks for, so that this answer runs no cell, and any other runs that cell to change what it wrote. It is asked anew
    on every version written, whether or not the version changes its meaning, and nothing withdraws it: a later version
    is asked about anew. The words are kept with the work as they were asked. No agent asks or withdraws a question
    of that name: a return that does is sent back, from the cell's first round on.

## The owner's words

35. A question and a message are two channels. A question is asked by a cell and answered by an option (30). A
    message may be sent at any time, wherever the work stands, and words about a question are words, not its answer.
    Every message of an item is kept once in the item's conversation, from one role to one role: the owner, the
    project's architect, or a line of the item's work (decision
    an-items-conversation-holds-every-message-of-its-participants). A line that has joined the work and can still
    receive can be written to by another agent, and by the owner only where one of its cells may ask the owner
    (principle who-asks-can-be-spoken-to): the owner writes to no line that reviews or tests. Before the work starts
    and after it ends, only the architect can be written to. Every participant reads the whole conversation on demand,
    a page at a time, with the tool `conversation`, and reading it gives no version and owes nothing.

    - A message to a line is a version of that line's data, `{line}_owner_messages` for the owner's and `{line}_agent_messages`
      for an agent's, each a reference to the message in the conversation, not a copy. The cells of the line that may
      receive watch its agents' messages, and its owner's messages too where a cell of the line may ask the owner; a
      line has `{line}_owner_messages` only then. Only the cell the line has reached takes a new version: the one
      running or holding the work on that line, else the one waiting there, else the one that ran last. A version a run
      of the line dealt with is taken, and no later cell of the line is given it again (8). Where no cell of the line can take a message
      it is refused as it is sent, and the sender chooses again: it never goes to another role unsaid. The owner's
      words to a cell of a line that takes owner messages are the owner's message to that line: the cell only names the line.
    - A message an agent marks `fyi` asks for nothing: it is a version of `{line}_fyi_messages`, which the line's cells
      that receive agents' messages, those that only handle messages aside, read and do not watch, given as its latest
      three. It starts no cell, releases no question, holds no merge and counts toward no limit. A round under way of
      those cells is told it, else it comes with the next round something else starts; one the work ends without giving
      stays in the conversation. Only an agent's message to a line can be marked, and one to a line whose flow has no
      such datum is refused (decision a-message-that-asks-for-nothing-is-read-and-not-watched).
    - Each message is given as its title, which names its sender and recipient and ends with a header that says what
      to do with it, then a blank line and its words (decision a-message-says-what-to-do-with-it). Of the owner's, the header asks for a reply now and, where it asks for work,
      the work and a report of its result; where the line's replies cover it already, it says so and asks only for the
      work and its result; where the run it is given to began while the work was held back, it asks for a reply and
      says to change nothing. Of an agent's, it says to act on it, and to reply only where it asks for an answer or the line
      objects or cannot. An architect's request to a branch editor, sent while the merge check ran or its pass awaited
      the merge, also says that the check was running when sent or that it passed by delivery. This refers to the checked candidate. The request takes precedence over
      the merge and branch edits require a new check. No cell's task says how to handle a message.
    - The owner's message is replied to by a message of the line to the owner, sent with `conversation`. The reply
      covers the owner's messages its run was given before it sent it, and no later one (decision
      the-owner-speaks-to-a-line). The line names the owner's messages dealt with once it has done what they ask; a
      return that names them while one its run consumes has no reply of the line's is sent back.
    - A round that only messages to its line ran is held to no block its cell hands in every time, and is told to hand
      one in only where a message shows it must change; a judge that hands in a verdict there judges again, and its
      verdict is taken as any is. A round also run by any other input keeps every obligation. Its return is sent back
      all the same where it leaves no question waiting and the work could not go on without a block the cell may write,
      as where it asks again, as not waited for, a question asked before that block was written. The engine judges
      this with every question not waited for taken as answered by its recommendation.
    - While the work is held back, by the engine's own pause, the item's hold or the running scope, a cell that has run
      is run for the owner's message to it, only to reply: its return is taken once the line has replied, one that
      writes anything is sent back, and a message that only asks is dealt with there. A message that asks for a change
      runs the line once the work goes on, as one it replied to; agent messages wait until then (decision
      a-held-back-work-holds-an-answer-and-answers-messages).
    - From the last step that can end the work until a failed merge is settled, the lines refuse messages, and only
      the architect takes them.
    - A line whose cells cease to apply while it holds messages it accepted handles them before the work ends, in a
      cell of its own that changes no file (decision a-line-that-stops-applying-handles-its-messages-read-only).
    - Messages from one role to one line that go back and forth, with no other work of the line between, stop at the
      receiving flow's limit of runs. A run that dealt with them counts only where the message counted after it (the one
      waiting, to begin with) was written after the line was first given that run's messages: else both are one backlog,
      delivered over several rounds. Other work is any run that dealt with something else new to the line, what a later
      cell sent it back for and what it asked tools for included. A message at the limit begins
      no round of its own and releases no question; a round that anything else pays for, another sender's message
      included, is given it. The walk goes on past it, and the work waits for it only where it would take the turn or
      end, or where nothing else can go on: then only the owner or the overseer lets that exchange on (decisions
      a-message-at-its-limit-starts-no-round-of-its-own and what-waits-for-a-person-is-the-owners).
    - The words the owner said to a cell before the conversation held them, its own `{cell}_words`, are read in the
      conversation in their order, with their writer, the cell they were said to and their answers. A work that moves
      to a flow with line data carries the owner's words not yet answered to the line of the cell they were said to,
      once, keeping where they were said.
    - While a round of the line is under way, each message to it, the owner's and other agents', is put into its
      session right after its next use of one of its program's own tools, as its title, header and words alone, so that
      it does not wait for the round's end (decision words-are-put-into-a-round-under-way); an agent's waits while the
      work is paused, and counts toward its exchange's limit as one that began a run does, but the limit withholds it
      from no round under way; one that asks for nothing is counted by none. So is
      the owner's answer to a question. A message that did not reach the round before it ended is still new to the
      line, and runs it again.
    - While the cell spoken to has no round under way and waits, for the results of calls or for the answer to a
      question, the engine enters it for the owner's message or answer, and it goes on waiting. A cell waiting for an
      answer is entered for another agent's message too (32); one waiting for the results of calls is not.
    - While a round of an agent's cell later in the flow is under way, that round is told, once for each version and in
      the same way, to stop where it is and hand in what it has now, and goes on to hand it in: it is held to no block
      its cell must write and may deal with nothing, its return being otherwise judged as any is. The cell the owner's
      message or answer is new to runs next, and the later cell runs again for what its round left undealt with (8). A
      round that cannot hand in, one of an act of the engine's, which has nothing to hand in, or of a cell that ends the
      work, whose finish would end it, is stopped, has dealt with nothing (8), and its cell runs again. The last cell of
      a work no cell of which ends it, as the keeping of a project's items, is an agent's like any other, and is told.
    - Which data turn to the cells so their files say (`interrupts`): a cell's questions and a line's
      `{line}_owner_messages`, and no other. Which are put into a round under way (`put_in`): a line's
      `{line}_owner_messages`, `{line}_agent_messages` and `{line}_fyi_messages`, and the architect's `talks`.
    - A new message in a line's `{line}_owner_messages` or `{line}_agent_messages` also stops a check of the work's lot
      that has no verdict yet, as their files say (`stops_acts = "lot_check"`), also while the work is on hold or the
      exchange is at its limit: the work does not merge before its line has read it, so the lot's other works are listed
      and checked without it. Once a work's check has its share of the verdict, an agent's message waits for that
      round to end, as the works before a failing one may be landing on it; the owner's message or answer stops it, as
      it stops any round of an act.

## Dialogues between a maker and those who judge it

36. A cell that makes something, the plan or the change, is judged by agents' cells that did not make it, and may be
    doubted by a cell that builds on it. Each that judges or doubts it has a dialogue with the maker (principle
    one-dialogue-for-each-party), which the two write and both watch, the maker being, where two cells may make it, the
    one in charge (27, 28): the one judging or doubting writes its points, and the maker writes its answer as the
    dialogue's next version. So an answer is new only to the one it answers,
    and a point only to the maker (5, 9). Of the two sides, where one hands in a verdict and the other none, the one
    that hands in none is the maker and the other judges, whatever either watches; where both hand in one or neither
    does, the maker is the one whose other side watches something else it writes.

37. Each that judges hands in its verdict, a choice of its own (passed or not), at every round, and the check before
    the merge reads the verdicts. A doubt has no verdict.

38. Each judge watches what should make it judge again, besides its dialogue. The reviews of the plan watch the plan,
    and the reviews of the change watch the change. The adversarial testing watches only what asks for it, the test
    review's word that the change needs testing and the conditions the work is accepted by: run on each version of the
    code, it found nothing in half its runs. It watches nothing the implementation writes but their dialogue, so the
    implementation owes its answer there (41, 42) and the answer runs the testing again on the new head. A line's messages,
    which a cell watches to be spoken to, is none of what a judge judges nor of what a maker's round can change: a
    message is replied to in the item's conversation, and no maker writes it.

    Independent testing runs its own tests and reproduces disputed results. For other tests it can use `query` on
    the work's `test_runs` in `contents`, without adding past logs to its input. Both implementation and testing cite
    the original runs in `evidence` and `tests` respectively. The test review accepts a recorded result only for a
    deterministic test on the same commit with the same test, command, inputs and environment. Each side of the change
    needs its own evidence, including why an expected failure occurred. Missing or inconclusive evidence needs a run.
    The check before the merge still checks the commit to land.

    A submission explicitly choosing to complete without changes adds its recorded main and evidence to the reviews'
    watched change. The engine compares versions and commits. The reviewers judge whether the evidence supports the
    conclusion on that main. Each verdict must cover that submission, including when the reviewer has resolved a
    point in dialogue or the owner has ruled on it. A new submission needs fresh judgment.

39. Where the two sides do not agree, the owner may rule. On a judge's dialogue the owner writes the verdict in the
    judge's place: the dialogue's points written before it are new to no cell from then on (9), and the verdict stands
    until something the judge watches is new to it; the judge then judges again, and raises nothing the owner ruled
    on. On a doubt the owner speaks to the maker or to the doubter (35): the points stay as they are, the maker
    answers them, by the owner's words where they were said to it, and the doubter, spoken to, answers the owner and
    may write its doubt anew or withdraw it.

40. The engine's acts, such as the check before the merge, read no words, and are no party to a dialogue. What the
    check finds, `check`, is a datum the maker watches, and the maker answers it only by what runs the check again: a
    new head, or a question the work waits for. The look at whether the work merges, which runs as the work's head or
    main moves, is such an act: what it finds, `mergeable_found`, is a datum the maker watches, written only where the
    look found something, and the maker answers it by what runs the look again, a new head. The look at whether the
    commit the check passed lands is such an act too, between the check and the merge: what it finds, `not_landed`, is
    a datum the check watches, and the check answers it by running again. A work ends when a cell whose act declares
    an ending finishes. The act's file says `ends_work = true` for the usual ending or `ends_work = "completed"` for
    completion without changes. The ending cell can be earlier in the walk than other cells. The engineer flow ends
    at either completion without changes or the merge. The look at whether a commit lands precedes the merge so it
    can send the work back to the check before the work ends.

## The next word

41. A judge's dialogue is open while its verdict is that the work does not pass, and a doubt while its last version is
    a point. In an open dialogue the one woken owes the next word (principle the-one-woken-owes-the-next-word):

    - the maker, woken by a point, answers each point, done or why not; or changes what its judge watches, where it
      watches anything the maker's round can change; or puts the dispute to the owner as a question the work waits
      for;
    - the judge, woken by an answer or a change, hands in its verdict: a pass, which closes the dialogue and writes no
      point, or a fail, with the points that still stand.

    The doubter, woken by an answer, owes nothing: it writes the points that still stand, or writes no more. The
    owner's message is no dialogue: the line replies to it in the item's conversation (35).

42. The engine sends back a return that plainly leaves the word owed on the one that handed it in: the maker's, woken
    by a point, that answers no point, changes nothing its judge watches and asks no question the work waits for; a
    judge's fail that brings no point; where its judge watches nothing the maker's round can change, the words sent
    back ask only for an answer or a question. So too a maker's, woken by `check`, that leaves nothing that runs the check
    again (40). Likewise one that names what it writes in a dialogue, or a block with no version before it, as handed in
    changing nothing in meaning (9): it is sent back for that mark alone, and the version it marks is read as one that
    matters. A return whose cell waits for a question, one it asks or one it names (32), is not sent back for a block it
    leaves out.

43. A maker woken by anything else, such as what the item asks, an answer or a session reopened, that finds nothing to
    change hands in nothing, and no judge runs (9). Woken by the owner's message, it replies to it (35).

44. Two sides that each keep to their own come to the limit of the maker's rounds, and the owner rules (39). The limit
    counts one side's sends back in a row, and a pass of that side starts its count anew: sends back by different sides
    do not add up (decision every-way-round-has-a-limit). New content of the work's branch that the maker hands in
    starts every side's count anew. Another agent's message between them starts no count anew.

## The engineer flow, laid out by this design

45. The engineer flow, cell by cell, in the order of the walk. "Plan" is the group of `plan_owner`, `plan_agent` and
    `acceptance`; "change" the group of `code`, `title`, `evidence`, `tests`, `head`, `work_result` and
    `completion_submission`. Ordinary works have nothing in the last two blocks.
    A dialogue is named by the datum its two sides write. Every agent's cell reads every cell's questions (33); each
    cell that may ask also watches its own questions, or another cell of its line does, and each cell that receives
    watches its line's `{line}_agent_messages`, and its `{line}_owner_messages` where the line may ask the owner,
    reads its line's `{line}_fyi_messages` unless it only handles messages, and replies with `conversation` (30, 35); a cell that
    reads `tree_entries` is given the entries it names whole, and reads the tree further as its rules say (25). None of
    this is repeated in the table, and a blank under "Runs where" is every work.

    | Cell | Runs where | Watches | Reads | Writes |
    |---|---|---|---|---|
    | S1 Start | the items it depends on have ended; once it has run, open dependencies hold back what runs after it | `start` | | `place` |
    | R0 Understand the problem and the design tree | | `background` | `tree`, `tree_entries` | `tree_entries` every time |
    | R1 Initial research | no deep research | `background`, `better_found`, `plan_review`, `tree_review`, `plan_doubts` | `tree`, `tree_entries`, plan, `found`, `deep_needed`, `dependencies` | `deep_needed`. With yes, it hands over `found` and replies to new points in its plan dialogues. With no, it writes the plan and replies in its dialogues, updates `tree_entries` where the plan reaches further, and asks about what it cannot go on without. |
    | R2 Is there a better way | no deep research, and R2 has not handed in | plan, `better_found` | `background`, `tree`, `tree_entries` | a better way in `better_found`, where it finds one |
    | D1 Deep research | deep research | `background`, `found`, `better_found`, `plan_review`, `tree_review`, `plan_doubts`, R1's questions | `tree`, `tree_entries`, plan | plan, `tree_entries` where the plan reaches further, answers in its dialogues; a question for what it cannot go on without |
    | D2 Is there a better way | deep research, and D2 has not handed in | plan, `better_found` | `background`, `tree`, `tree_entries` | a better way in `better_found`, where it finds one |
    | P1 Design review | | plan, `plan_review` | `background`, `found`, `tree`, `tree_entries` | `plan_ok` every time; points in `plan_review` where it fails |
    | P2 Design tree review | | plan, `tree_review` | `background`, `tree`, `tree_entries` | `tree_ok` every time; points in `tree_review` where it fails |
    | Q1 The owner's choices | no deep research; `plan_ok` and `tree_ok` are yes | plan | `background`, `better_found`, `plan_review`, `tree_review`, `plan_doubts`, `tree`, `tree_entries` | questions about the plan's choices; the plan and `tree_entries`, where the owner takes an option other than its own |
    | Q2 The owner's choices | deep research; `plan_ok` and `tree_ok` are yes | plan, Q1's questions | `background`, `better_found`, `plan_review`, `tree_review`, `plan_doubts`, `tree`, `tree_entries` | questions about the plan's choices; the plan and `tree_entries`, where the owner takes an option other than its own |
    | I1 Implement | | plan, `plan_doubts`, `review`, `test_review`, `design_review`, `testing`, `check`, `reach_failed`, `mergeable_found` | `merge_mode`, `background`, `tree`, `tree_entries`, `test_times`, `code`, `title`, `evidence`, `main`, `work_result` | `code`, `title`, `evidence`, `head` by its commits; `work_result` for an evidence-only submission or a return to merging; answers in `review`, `test_review`, `design_review` and `testing`; doubts in `plan_doubts`; questions, which hold the engine's (34) |
    | I2 Look at whether the work merges | lots | `head`, `main` | | `mergeable_found`, only where the branch does not merge into main without a conflict, or the tree of the merge has files of the design tree that are not in the forms the tree's rules give; the check before the merge finds the same again at the commit it merges, and leaves a conflict to this look, failing in passing, where the records do not say the head of main or of the work it met it on |
    | I3 Prepare the no-change submission | `work_result` is no change | result, plan, evidence, head and main | | the evidence round's main and the versions that identify the submission, or a finding asking I1 for fresh evidence |
    | I4 Run the full checks on the work alone | merge path, reach declared, before T1 first hands in | `head`, `reach_declaration` | | `reach_failed` on failure |
    | T1 Code review | | change, `review`, `protected_reasons` | plan, `background`, `tree`, `tree_entries` | `review_ok` every time; points in `review` where it fails |
    | T2 Test review | | change, `test_review`, `expected_files` | plan, `background`, `tree`, `tree_entries`, `test_times`, `test_runs`, `fork_runs`, `needs_testing` | `test_ok` and `needs_testing` every time; points in `test_review` where it fails |
    | T3 Design tree review of the change | | change, `design_review` | plan, `background`, `tree`, `tree_entries` | `design_ok` every time; points in `design_review` where it fails |
    | T4 Adversarial testing | `needs_testing` is yes | `needs_testing`, `acceptance`, `testing` | `code`, `evidence`, `plan_agent`, `background`, `tree`, `tree_entries`, `tests` | `tests`, `head` by its commits, `testing_ok` every time; points in `testing` where something stays red |
    | D3 Handle outstanding messages | the deep research line holds messages it accepted and none of its other cells applies | `deep_researcher_owner_messages`, `deep_researcher_agent_messages` | | nothing: it replies with `conversation`, and changes no file (35) |
    | T5 Handle outstanding messages | the tester line holds messages it accepted and none of its other cells applies | `tester_agent_messages` | | nothing: it replies with `conversation`, and changes no file (35) |
    | T6 Run the full checks on the work alone | merge path, reach declared, after T1 first hands in | `head`, `reach_declaration`, counting what I4 dealt with | | `reach_failed` on failure |
    | M1 Verify the no-change submission | no-change submission, reviews passed and questions answered | submission, review verdicts, Git data and completion authorization | | the verified commits and versions, or a finding |
    | M2 Complete without changes | the no-change check passed and the submission is still authorized | the verification and its inputs | | `completed` and the final `completion_proof` |
    | E1 Enter mq | batches, reviews and the whole check of the work's own commit passed, running, questions answered | `merge_mode`, `running`, `head`, `reach_declaration`, `work_result`, `asked`, `completion_hold`, file reasons and verdicts | | `admission` and, on failure, `check` |
    | M3 Run the next lot's slowest check early | lots on the merge path, and the driver wrote `ahead` | `ahead` | | `ahead_run`: the runs it started, or why none; nothing where the request is withdrawn |
    | M4 Check a waiting work before its turn | lots on the merge path, and the driver wrote `precheck` | `precheck` | | `precheck_run`: green, red or none, with why; `check` too where the work is sent back |
    | M5 Check before the merge | lots on the merge path, no verdict stands at fail, `review_ok`, `test_ok` and `design_ok` are yes, and no question stands unanswered | `head`, `main`, `asked`, `not_landed`, `lot`, `ahead_run`, `expected_files`, `protected_reasons` | `code` | `checked`, `check` |
    | M6 Look at whether the commit lands | lots, `checked` is yes | `checked`, `main` | | `not_landed`, only where main's head is not the parent of the commit the check passed, or of its lot's first, and main does not hold it; the check watches it and runs again |
    | M7 Merge | lots, `checked` is yes | `checked` | `title` | `merged` |

    The no-change check takes no merge turn. The completing act reads Git again, including the host's main, and the
    engine accepts its result only while its recorded inputs and permission still stand. A changed raw tip with the
    same normalized head gets a fresh branch check against that main. The engine saves that final proof with the
    conclusion and reads it at the version written by the recorded ending's declared output when releasing the work,
    even if the flow has changed. Permission for a held conclusion is specific to the hold the question names.
    A merge requires its own permission. A plan whose meaning changes needs a new authorized submission. Files Git
    ignores in the worktree and its initialized submodules count as pending work, as do files in an uninitialized
    submodule directory. Files set aside during catch-up are still pending after a restart. A Git operation or
    index flags that would conceal worktree changes prevent completion and release. Git must report each checked
    directory as the root of the worktree it inspects.

    A corrected reason runs its review even at the same head: the test review for a file of the expected values, the
    code review for a protected file. The check takes that version after the review passes. The engine writes the two
    lists wherever it publishes the head, from the reasons the records keep for the change of each file as it is now,
    and writes no list while a changed file has none, except a protected file the owner let merge, which it lists as
    having no reason. Repeating the reason for the same change writes no new version. A list is first written with a
    new head, or once a return has kept something of its files, so that a work whose reviews passed before the list
    was is not reviewed again for what did not change. The check ends without a verdict
    while a review of a list has not dealt with its latest version, and the merge does not land then.

    The flow of a deliverable item has one cell, V1 Deliver, which runs where the items it depends on have ended,
    watches `dependencies` and writes `delivered`.

    The flow of a study has four cells: S1 Start and R0 as the engineer's, R1 Study, which watches `background`, its
    questions and its line's messages, reads `tree`, `tree_entries` and `conclusion` and must write `conclusion`, and C1 Conclude, an
    act of the engine's, which runs where `conclusion` is new and no question stands unanswered, and writes
    `concluded`. It ends at C1, with nothing merged: a run that asks a question its cell waits for counts as finished,
    so the cell that writes the conclusion cannot be the last.

    In batch mode E1 replaces M3 through M7. The walk waits at the merge until the batch settles its
    reservation. A work that offers evidence alone
    still uses M1 and M2. The batch item runs the five cells in [Direct checks and batches](direct-checks-and-batches.md).
    Its `latest` test compares the value of the most recent version among the named choices. It fails when none has
    been written. This lets each new assembly supersede the previous check and review. Each line starts a new
    session at closure. Its next context leaves earlier versions in the closed batch. The driver records exits in
    `departures` with the queue. A close with works waiting writes `next` to run Gather again. The check records
    an incomplete result or fault in `whole` as part of its round, so its retry can replace that version.

    The flow of a project's architect, the work of the project's root item, has five cells, and none of them ends the
    work (design document `the-architect-in-the-flow`). S1 Start, an act of the engine's, watches `start` and writes
    `place`. L1 Learn the project watches `start` and `session`, reads `policy`, `notes`, `place`, `main` and `tree`,
    and writes `notes` and `policy_change`. P1 Draft the policy watches `policy_change`, reads `policy`, `notes`, its
    questions and `policy_draft`, and writes `policy_draft`; as its run finishes, the engine asks in its
    questions `follow`, whether the work is to follow the draft, in the words of P2's test (34), without waiting for the
    answer. P2 The policy takes effect, an act of the engine's, runs on a new `policy_draft` where the owner answered
    "Follow" to that question about it, and writes the draft as `policy`. K1 Keep the items watches `happened`,
    `owner_waits`, `talks`, `architects`, `policy`, `answering` and P1's questions, so that the owner's answer not to
    follow a draft runs K1, which writes his reasons in `policy_change` or asks him for them in the root's talk. It gathers `happened` (wait ten
    minutes, twenty new versions, 6). New `owner_waits` run K1 at once, with at most twenty of
    those entries per run. The source declares that verified dispositions count as progress. The engine checks the
    delivered slice and records the evidence with the tool result. The last result of a tool-only run settles its
    contribution to the call limit. K1 reads `notes` and `main`, and writes `notes` and `policy_change`. Every agent's cell is
    given P1's questions (33): those that stand and those answered since the cell last ran, so that a work that never
    ends is not given more of them each round.
