-- The store: the items, the works done for them, and everything kept of each work.
--
-- Records are only inserted. An entry of a work's records is keyed by the work and by its place in the order
-- of what happened to the work (`at`); every other entry by the work and by what makes it unique within the work.
-- Times are milliseconds since the start of 1970, as the driver's clock gives them. A value that is an enum with data
-- is JSON text in one column; a name of a person, a writer or who paused is the name of its variant (`Owner`, `Person`,
-- `Engine`). A boolean
-- is 0 or 1.

-- The migrations of `migrations/` that were done to this database, one row each, by the name of the migration's file
-- (twelve digits for the minute it was written, and words). A new database holds a row for every migration there is,
-- since this schema is what they come to. A database that lacks the row of a migration is brought to this schema by it
-- as it is opened, each in the order of the names; one that holds the row of a migration the program does not have was
-- made by another program and is not opened.
CREATE TABLE migrations (
    name TEXT PRIMARY KEY
);

-- An item: a thing to be done, as it was added. Its number is given by the store, counting from one, one sequence
-- across the projects. Its level is the name of the level of the installation it was given as it was added; null for
-- an item kept before items had levels. Its project is the name the installation's settings give the project it
-- belongs to, whose repository its works run in; null for an item kept before items had projects. Its continues is the
-- branch (`branch:<name>`) or the pull request (`pull:<number>`) its work starts from as it is added, null for an item
-- that continues nothing and starts from the head of main. What happened to an item is in `item_changes`; its one work
-- is in `works`, whose records are the tables keyed by `work`, a block's content in `contents`; why its work was
-- cancelled is in `cancelled`, and how it was ended as merged outside the engine in `merged_outside`.
CREATE TABLE items (
    number INTEGER PRIMARY KEY,
    title TEXT NOT NULL,
    added INTEGER NOT NULL,
    level TEXT,
    project TEXT,
    continues TEXT
);

-- An item depends on another as it is added, one added before it, of its own project or another. Only those it was added
-- depending on are here: what it came to depend on or no longer depends on since is in `item_changes`, and what it
-- depends on now is in `depends`.
CREATE TABLE depends_when_added (
    item INTEGER NOT NULL REFERENCES items (number),
    on_item INTEGER NOT NULL REFERENCES items (number),
    PRIMARY KEY (item, on_item),
    CHECK (on_item < item)
);

-- The main dependency of an item, from this time on: the dependency on it of `item`, the one the owner's page draws
-- it whole under; or, with `item` null, none, as nothing depends on it any more. The latest row of an item says which,
-- and a row is kept each time that changes, by the store itself as each write leaves the items (module `mains` of the
-- crate `store`): an item some item depends on has exactly one main dependency, and an item nothing depends on none.
-- `at` is null for a row marked as the store first kept main dependencies.
CREATE TABLE mains (
    n INTEGER PRIMARY KEY,
    on_item INTEGER NOT NULL REFERENCES items (number),
    item INTEGER REFERENCES items (number),
    at INTEGER
);

-- An item carries a tag, which classifies it, as it is added.
CREATE TABLE tagged (
    item INTEGER NOT NULL REFERENCES items (number),
    tag TEXT NOT NULL,
    PRIMARY KEY (item, tag)
);

-- A change made to an item since it was added, its nth counting from one, at this time (JSON), and why, as whoever
-- made it said: it was given a title, put at a level, came to depend on an item or no longer depends on one, came to
-- carry a tag or no longer carries one, or came to continue a branch or a pull request or to continue none. Changes
-- made together have one time, one reason and one maker. `why` is null for a change kept before changes said why. `by`
-- is who made it, JSON, as `acted` names a maker: the owner (`"Owner"`), a session (`{"Session":"overseer"}`) or the
-- architect of a project (`{"Architect":{..}}`); it is null for a change kept before who made it was kept, which says
-- only that it is not known. What an item is as it stands is what it was added as with each of its changes made in
-- turn: its latest title and level, or those it was added with where it has none, the items it was added depending on
-- with each it came to depend on, but those it no longer depends on, and so its tags and what it continues.
CREATE TABLE item_changes (
    item INTEGER NOT NULL REFERENCES items (number),
    n INTEGER NOT NULL,
    at INTEGER NOT NULL,
    change TEXT NOT NULL,
    why TEXT,
    by TEXT,
    PRIMARY KEY (item, n)
);

-- The dependencies that hold now, one row for each: `item` depends on `on_item`, of its own project or another. They
-- are what each item was added depending on with what it came to depend on since, but those it no longer depends on;
-- those on an item whose work was merged or cancelled are among them.
CREATE VIEW depends (
    item, -- The item that depends.
    on_item -- The item it depends on.
) AS
-- What was said of each pair of items, in turn: the rows as each item was added as change 0, then each change that
-- made or ended a dependency. SQLite takes `holds` from the row that holds the single `max` of the pair.
WITH said AS (
    SELECT item, on_item, 0 AS n, 1 AS holds FROM depends_when_added
    UNION ALL
    SELECT item, coalesce(json_extract(change, '$.DependsOn'), json_extract(change, '$.NoLongerDependsOn')), n,
        json_extract(change, '$.DependsOn') IS NOT NULL
    FROM item_changes
    WHERE change LIKE '{"DependsOn":%' OR change LIKE '{"NoLongerDependsOn":%'
), latest AS (
    SELECT item, on_item, max(n) AS n, holds FROM said GROUP BY item, on_item
)
SELECT item, on_item FROM latest WHERE holds;

-- The work done for an item, on a flow: an item is added together with its one work. Its number is given by the
-- store, counting from one. `flow` is the flow's name; the versions of it the work ran on are in `on_flow`.
CREATE TABLE works (
    number INTEGER PRIMARY KEY,
    item INTEGER NOT NULL REFERENCES items (number),
    flow TEXT NOT NULL,
    added INTEGER NOT NULL
);

-- The work of the item named by a current observation.
CREATE INDEX works_by_item ON works (item);

-- A file of a version of a flow, kept once by the digest of its text, however many versions hold it. A version's files
-- are the flow's own and those beside the flows that its engine says words from: every `.toml` and `.md` file under
-- `agents/`, by its path from the flow's directory (`../agents/...`).
CREATE TABLE flow_files (
    digest TEXT PRIMARY KEY,
    text TEXT NOT NULL
);

-- A version of a flow, kept once as the engine starts with it, named by the digest of its files, which makes a word
-- changed in a file beside the flows a new version: the flow's name, the digest of each of its files by its path from
-- the flow's directory (JSON), and its outline, what reading a work on it
-- needs once another version is installed (JSON: each cell in order with its id, title and line, whether an agent runs
-- it, what it is given, watches and reads, and its own words; the lines, each with the digest of what the version
-- decides of its form; the groups; what the card shows; the table of earlier ids; how a datum is named for a cell).
-- No version is compiled again.
CREATE TABLE flows (
    version TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    files TEXT NOT NULL,
    outline TEXT NOT NULL
);

-- From this place on, the work ran on this version of its flow: as it was added, before every other entry, and again
-- each time it went on with another version installed, or was reopened; null where the version it ran on was not
-- kept, as of a work that had ended as the engine first kept versions. What the records name before an entry reads on
-- its version through the renumberings of the table of earlier ids after the version before, the records keeping every
-- name as it was recorded.
CREATE TABLE on_flow (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    version TEXT REFERENCES flows (version),
    PRIMARY KEY (work, at)
);

-- What the work's time went to from its first round to its last, kept as it ended (JSON: each stretch with when it
-- began and ended, and `model`, `tools`, `owner`, `paused`, `stopping`, `items`, `turn`, `slot` or `other`), and each stretch
-- the work held the turn of its project to check and merge (JSON: each with `from` and `until`, in order), which the
-- time of the project's other works that waited for the turn is read by: null for a work that kept its time before
-- that was kept, which is read as one that never held it. A work reopened and ended again keeps it again; the latest is
-- the work's. `separated` is 1 where the stretches tell a wait for a slot (`slot`) apart from the other waits, and 0
-- where they were kept before that was told apart, whose `other` holds such waits too.
CREATE TABLE kept_time (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    stretches TEXT NOT NULL,
    turn TEXT,
    separated INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (work, at)
);

-- A run of the work began, of a cell, because of what `because` says (JSON: a list of causes).
CREATE TABLE started (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    run INTEGER NOT NULL,
    cell TEXT NOT NULL,
    because TEXT NOT NULL,
    PRIMARY KEY (work, at),
    UNIQUE (work, run)
);

-- The version a run started from, of one block its cell reads or may write: the place of the entry that wrote it, or
-- null where the block had none.
CREATE TABLE basis (
    work INTEGER NOT NULL,
    run INTEGER NOT NULL,
    block TEXT NOT NULL,
    version INTEGER,
    PRIMARY KEY (work, run, block),
    FOREIGN KEY (work, run) REFERENCES started (work, run)
);

-- A round of a run began.
CREATE TABLE rounds (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    run INTEGER NOT NULL,
    PRIMARY KEY (work, at),
    FOREIGN KEY (work, run) REFERENCES started (work, run)
);

-- The round of a run that was under way ended. `calls_allowed` is the line the history of the run's cell gave, as the
-- round ended, for the most runs in a row of the cell, each dealing with nothing and asking for calls with no request
-- new to the cell's row of calls among them and no change of the work's branch new to it, that are usual, at least one:
-- the cell waits for the owner at the first run past it. `calls_samples` is how many such rows of runs gave it, and `calls_whole_flow` is 1 where they are those
-- of every cell of the flow and 0 where they are the cell's own. All three are null where the history gave no line,
-- and the flow's limit of calls stands. `ended` is how the round ended: `came_back` with a return, `failed`, or
-- `guarded`, stopped by the run guard, which only records from before the guard was removed hold. Of a round that
-- failed, `failure` is the kind of the cause (`passing`, `held`, `offline`, and so on), `obstacle` what kept the host
-- from running it where the kind is `held` (`limit`, `fault`, `no_runner` or `network`), and `stopped_after_ms` the
-- time limit at which the engine stopped it, where it did; the words of the failure are not kept here, as they may name
-- paths of the machine. All three are null for a round that came back, and for one that ended before the engine kept
-- them.
CREATE TABLE returned (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    run INTEGER NOT NULL,
    calls_allowed INTEGER CHECK (calls_allowed IS NULL OR calls_allowed >= 1),
    calls_samples INTEGER CHECK ((calls_samples IS NULL) = (calls_allowed IS NULL)),
    calls_whole_flow INTEGER CHECK ((calls_whole_flow IS NULL) = (calls_allowed IS NULL)
        AND (calls_whole_flow IS NULL OR calls_whole_flow IN (0, 1))),
    ended TEXT NOT NULL DEFAULT 'came_back' CHECK (ended IN ('came_back', 'failed', 'guarded')),
    failure TEXT,
    obstacle TEXT,
    stopped_after_ms INTEGER CHECK (stopped_after_ms >= 0),
    PRIMARY KEY (work, at),
    FOREIGN KEY (work, run) REFERENCES started (work, run)
);

-- A run rests at a halt until it has its result: a call of a tool it asked for, a limit it reached, or a wait of the
-- engine's. `who` is the person who gives the result, or null when the engine gives it itself.
CREATE TABLE halted (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    halt INTEGER NOT NULL,
    run INTEGER NOT NULL,
    who TEXT,
    PRIMARY KEY (work, at),
    UNIQUE (work, halt),
    FOREIGN KEY (work, run) REFERENCES started (work, run)
);

-- A halt has its result.
CREATE TABLE done (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    halt INTEGER NOT NULL,
    PRIMARY KEY (work, at),
    FOREIGN KEY (work, halt) REFERENCES halted (work, halt)
);

-- A call of a tool was held: the host could not carry it out for now, for the reason `obstacle` names (`limit`, GitHub's
-- limit on its requests; `fault`, a fault of GitHub's own; `no_runner`, no machine of the project's CI taking the run
-- asked for; `network`, a fault of the network), and the engine made the halt `wait`, a wait of the engine's in the
-- work's run that has its result once the time it waits for has come. The call is asked for again once `wait` has its
-- result.
CREATE TABLE held (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    halt INTEGER NOT NULL,
    wait INTEGER NOT NULL,
    obstacle TEXT NOT NULL,
    PRIMARY KEY (work, at),
    FOREIGN KEY (work, halt) REFERENCES halted (work, halt),
    FOREIGN KEY (work, wait) REFERENCES halted (work, halt)
);

-- A run finished, writing the blocks of `writes`. `dealt_with` is what its return says it has dealt with (JSON: a list
-- of names, each of a block of the run's `basis` or one put in to it, in the order the return named them, empty where
-- it dealt with nothing); null where the return did not say, as none of the form before it did: such a run dealt with
-- every block of its `basis`. `waits_for` is the block written from outside the work, a new version of which what it
-- wrote waits for, where the engine's own act says one; null otherwise. `waits_for_questions` is the questions its
-- cell waits for by name once it has finished, as the engine judged them from its return (JSON: a list of names, each
-- of a question with no answer then; empty where the return ended the wait or every question it named had its answer);
-- null where the return named none and none stood.
CREATE TABLE finished (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    run INTEGER NOT NULL,
    dealt_with TEXT,
    waits_for TEXT,
    waits_for_questions TEXT,
    PRIMARY KEY (work, at),
    UNIQUE (work, run),
    FOREIGN KEY (work, run) REFERENCES started (work, run)
);

-- A block a run wrote as it finished, `n` its place among the run's writes, the first being one: whether the change
-- matters, which is 0 where the run handed the version in as changing nothing in meaning and 1 otherwise, its value
-- where it is a choice, and whether the version holds nothing, with no value and the content kept of it empty
-- or only whitespace.
CREATE TABLE writes (
    work INTEGER NOT NULL,
    run INTEGER NOT NULL,
    n INTEGER NOT NULL,
    block TEXT NOT NULL,
    matters INTEGER NOT NULL CHECK (matters IN (0, 1)),
    value TEXT,
    empty INTEGER NOT NULL CHECK (empty IN (0, 1)),
    PRIMARY KEY (work, run, n),
    FOREIGN KEY (work, run) REFERENCES finished (work, run)
);

-- A run was abandoned. `guarded` is 1 where the walk abandoned it because the run guard stopped its round twice in a
-- row, which only records from before the guard was removed hold. `why` holds the recorded explanation of a discarded
-- act result, where the engine gave one.
CREATE TABLE abandoned (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    run INTEGER NOT NULL,
    guarded INTEGER NOT NULL DEFAULT 0 CHECK (guarded IN (0, 1)),
    why TEXT,
    PRIMARY KEY (work, at),
    FOREIGN KEY (work, run) REFERENCES started (work, run)
);

-- A version of a block (`version`, the place of the entry that wrote it, before this one) was put into the round of a
-- run that was under way, after the round began, so that the round was told of it. `adopted_main` is 1 if the carrier
-- confirmed that the round adopted the version as the base of its merge check, 0 for an ordinary input.
CREATE TABLE put_in (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    run INTEGER NOT NULL,
    block TEXT NOT NULL,
    version INTEGER NOT NULL,
    adopted_main INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (work, at),
    FOREIGN KEY (work, run) REFERENCES started (work, run)
);

-- The round of a run that was under way began to be told to hand in what it has now, for this version of a block the
-- owner wrote (`version`, the place of the entry that wrote it): the owner turned to a cell before the run's. Whether
-- the round was given the telling is a row of `put_in`.
CREATE TABLE hurried (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    run INTEGER NOT NULL,
    block TEXT NOT NULL,
    version INTEGER NOT NULL,
    PRIMARY KEY (work, at),
    FOREIGN KEY (work, run) REFERENCES started (work, run)
);

-- A person or the outside (`writer`) wrote a block: whether the change matters, its value where it is a choice, the
-- cell it is said to where it is said to one, as the owner's entry of the record of what is said is, and whether the
-- version holds nothing, with no value and the content kept of it empty or only whitespace. On a watched
-- input from another agent the two messages roles identify the exchange whose runs are counted.
CREATE TABLE written (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    block TEXT NOT NULL,
    writer TEXT NOT NULL,
    matters INTEGER NOT NULL CHECK (matters IN (0, 1)),
    value TEXT,
    said_to TEXT,
    empty INTEGER NOT NULL CHECK (empty IN (0, 1)),
    message_sender TEXT,
    message_recipient TEXT CHECK ((message_sender IS NULL AND message_recipient IS NULL) OR (message_sender IS NOT NULL AND message_recipient IS NOT NULL AND message_sender <> message_recipient)),
    PRIMARY KEY (work, at)
);

-- A slot notice written for the architect's work, by its version. Phase 0 keeps the candidates and usable slots
-- it was about, phase 1 records a reopening after delivery, and phase 2 ends it when no follow-up should be sent.
-- Hidden from agents.
CREATE TABLE slot_notices (
    work INTEGER NOT NULL,
    notice INTEGER NOT NULL,
    phase INTEGER NOT NULL CHECK (phase IN (0, 1, 2)),
    candidates TEXT,
    usable INTEGER,
    PRIMARY KEY (work, notice, phase),
    FOREIGN KEY (work, notice) REFERENCES written (work, at),
    CHECK ((phase = 0 AND candidates IS NOT NULL AND usable IS NOT NULL AND usable > 0)
        OR (phase <> 0 AND candidates IS NULL AND usable IS NULL))
);

-- A version of a question put to the owner, named by its place: its name, the cell it belongs to, the run whose return
-- brought it, whether the engine itself asked it rather than the run's agent, whether its cell waits for the answer, and
-- whether it withdraws the question. What it asks is kept with what came back from the run's round, or, of a question
-- the engine asked as the run finished, in `asked_at_finish`.
CREATE TABLE questions (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    name TEXT NOT NULL,
    cell TEXT NOT NULL,
    run INTEGER NOT NULL,
    engine INTEGER NOT NULL CHECK (engine IN (0, 1)),
    waits INTEGER NOT NULL CHECK (waits IN (0, 1)),
    withdrawn INTEGER NOT NULL CHECK (withdrawn IN (0, 1)),
    PRIMARY KEY (work, at),
    FOREIGN KEY (work, run) REFERENCES started (work, run)
);

-- What a version of a question asks (`at`, its place in `questions`) where the engine asked it as a run finished: the
-- question a test of an answer of the work's flow names, as JSON, in the words the test gave then, its options and the
-- option it recommends.
CREATE TABLE asked_at_finish (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    question TEXT NOT NULL, -- Hidden from agents.
    PRIMARY KEY (work, at),
    FOREIGN KEY (work, at) REFERENCES questions (work, at)
);

-- Each answer records the question version, the option counted from one and a reason when given.
-- To see who answered, match answers.work and answers.at to acted.work and acted.place and read acted.by.
-- A missing row means the author is unknown.
CREATE TABLE answers (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    question TEXT NOT NULL,
    version INTEGER NOT NULL,
    option INTEGER NOT NULL,
    why TEXT,
    PRIMARY KEY (work, at),
    FOREIGN KEY (work, version) REFERENCES questions (work, at)
);

-- The architect's remark on a version of a question (`version`, its place), such as which option to take and why, for
-- the owner to read with the question; the last on a version is the one that stands. It answers nothing.
-- Hidden from agents.
-- An explicit reservation records who follows up. The project's architect can read the active reservation and its
-- reason through the handoff view. Ordinary remarks stay with the question.
-- `awaits` says what the architect waits for before it can answer the version: `overseer`, the name of another project,
-- whose architect it asked, or an item as `#n`, to end or to write to it; NULL where the remark says none. The latest
-- remark on a version that says one holds, until a later explicit reservation.
CREATE TABLE remarks (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    question TEXT NOT NULL,
    version INTEGER NOT NULL,
    text TEXT NOT NULL,
    reservation TEXT CHECK (reservation IN ('project_rule', 'owner_decision', 'no_longer_reserved')),
    awaits TEXT,
    PRIMARY KEY (work, at),
    FOREIGN KEY (work, version) REFERENCES questions (work, at)
);

-- The owner let a cell go on after it reached its limit.
CREATE TABLE let_go (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    cell TEXT NOT NULL,
    PRIMARY KEY (work, at)
);

-- The owner or overseer let a stopped exchange of agent messages continue. The version identifies
-- the first pending message on this work. The act at this place names the actor and any reason.
CREATE TABLE exchange_releases (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    sender TEXT NOT NULL,
    recipient TEXT NOT NULL,
    version INTEGER NOT NULL CHECK (version < at),
    PRIMARY KEY (work, at),
    UNIQUE (work, version),
    FOREIGN KEY (work, version) REFERENCES written (work, at)
);

-- The engine found a cell's gathering long enough at this place: the cell gathers new versions of some data it
-- watches before it runs, as its file says, and the earliest of them had waited as long as the file says. What the cell
-- gathered before this place then runs it. A version that brings the cell's count up, or anything else new to the
-- cell, runs it with no row here.
CREATE TABLE gathered (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    cell TEXT NOT NULL,
    PRIMARY KEY (work, at)
);

-- Whether a tool-only finish waits for verified progress and the dispositions kept with its results.
-- Hidden from agents.
CREATE TABLE call_progress (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    evidence TEXT NOT NULL,
    PRIMARY KEY (work, at)
);

-- The intent saved before cancelling the first attempt of a run started by a tool call's push, and GitHub's answer.
-- Hidden from agents.
CREATE TABLE workflow_cancellations (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    call INTEGER NOT NULL,
    repository TEXT NOT NULL,
    run INTEGER NOT NULL,
    answered INTEGER NOT NULL CHECK (answered IN (0, 1)),
    state TEXT NOT NULL,
    PRIMARY KEY (work, at),
    UNIQUE (work, call, repository, run, answered),
    FOREIGN KEY (work, call) REFERENCES halted (work, halt)
);

-- Hosted workflow operations kept for recovery of a merge check.
CREATE TABLE check_ci (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    run INTEGER NOT NULL,
    round INTEGER NOT NULL,
    operation TEXT NOT NULL,
    PRIMARY KEY (work, at),
    FOREIGN KEY (work, run) REFERENCES started (work, run)
);

-- The work's item came to be followed (1) or ceased to be (0), as of this place in the work's order; the latest row
-- says which it is, and none that it is not followed. `cause` is why it came to be followed: `added` (it was added
-- with the follow option, which the command line sets), `asked` (someone asked for it, with `why` where they gave a
-- reason), `upgraded` (it was followed as the store was brought to version 41, for a reply the owner had not read),
-- `talked` (the owner said something in the item's talk) or `said` (the owner said something to one of the work's
-- cells). `baseline` is the place after which what is written is new to the owner while the row stands, if no clear is
-- later; NULL where nothing is read.
CREATE TABLE follows (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    followed INTEGER NOT NULL CHECK (followed IN (0, 1)),
    cause TEXT NOT NULL CHECK (cause IN ('added', 'asked', 'upgraded', 'talked', 'said')),
    why TEXT,
    baseline INTEGER,
    PRIMARY KEY (work, at)
);

-- The owner cleared what was new in the work's item at this place in the work's order: all that was written up to the
-- place `upto` is read, of what `reaches` says: `everything` (the sections of the item's card and its conversation, as
-- every clear kept before conversations were read message by message reaches) or `sections` (the sections of the item's
-- card alone). What is new in a followed item's card is what stands after the latest `upto` and the baseline of the
-- latest follow.
CREATE TABLE clears (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    upto INTEGER NOT NULL,
    reaches TEXT NOT NULL DEFAULT 'everything' CHECK (reaches IN ('everything', 'sections')),
    PRIMARY KEY (work, at)
);

-- The owner marked a message of the work's item's conversation read (1) or unread (0) at this place in the work's
-- order: the message is a cell's reply to the owner's words (`kind` `reply`, by its words `block` and the place
-- `reply_at` of the entry that wrote it) or a message of the architect in the item's talk (`kind` `talk`, by its number
-- `talk`). The latest of a message's marks, the owner's later words and the reads a follow or an earlier clear gave it
-- says which it is.
CREATE TABLE read_marks (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('reply', 'talk')),
    block TEXT,
    reply_at INTEGER,
    talk INTEGER,
    read INTEGER NOT NULL CHECK (read IN (0, 1)),
    PRIMARY KEY (work, at),
    CHECK (
        (kind = 'reply' AND block IS NOT NULL AND reply_at IS NOT NULL AND talk IS NULL)
        OR (kind = 'talk' AND talk IS NOT NULL AND block IS NULL AND reply_at IS NULL)
    )
);

-- A press of Pause all, or the engine's pause of the works going on as it started, at `time`, `n` counting from one.
-- The pauses it wrote are the rows of `pauses` that name it in `batch`, one for each work it paused, by the pauser
-- each row says; a batch has no pauser of its own. Start all lets on the works whose latest pause is one of a batch.
CREATE TABLE pause_batches (
    n INTEGER PRIMARY KEY,
    time INTEGER NOT NULL
);

-- The work was paused (1) or let on again (0), by `pauser` (`Person` or `Engine`; a row kept before who paused was
-- kept says `Owner`, which means the same as `Person`: a person, who is in `acted`), and why where it was paused with a
-- reason: the engine always gives one, a person where they will. `batch` is the batch the pause was written in, where
-- it was one of the pauses of a press of Pause all or of the engine's pause as it started; none for a pause of the work
-- alone and for a letting on. `waits_on_owner` is 1 where a person paused the work for the owner to decide, `why`
-- saying what: the owner, or the overseer for them, lets it on, and it is counted among what waits on the owner. The
-- engine's pause and a letting on have 0, and so has a row kept before it was kept.
CREATE TABLE pauses (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    paused INTEGER NOT NULL CHECK (paused IN (0, 1)),
    pauser TEXT NOT NULL,
    why TEXT,
    batch INTEGER REFERENCES pause_batches (n),
    waits_on_owner INTEGER NOT NULL DEFAULT 0 CHECK (waits_on_owner IN (0, 1)),
    PRIMARY KEY (work, at)
);

-- A request for the owner to decide was withdrawn or replaced by a question, without lifting the pause that made it.
-- `pause` identifies the marked pause. The actor and time are kept in `acted` and `moments`.
CREATE TABLE owner_wait_withdrawals (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    pause INTEGER NOT NULL,
    -- The talk message that replaced this request. NULL records a withdrawal.
    item_question INTEGER CHECK (item_question IS NULL OR item_question > 0),
    PRIMARY KEY (work, at),
    UNIQUE (work, pause),
    CHECK (at > pause),
    FOREIGN KEY (work, pause) REFERENCES pauses (work, at)
);

-- The pause of the work at this place waits for the item of this number to merge or be cancelled: the owner's pause
-- says the items it is made for, and the work waits no more once each has ended. A pause with no row waits for no item.
CREATE TABLE pause_waits (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    item INTEGER NOT NULL,
    PRIMARY KEY (work, at, item),
    FOREIGN KEY (work, at) REFERENCES pauses (work, at)
);

-- The work's item was cancelled, with why where whoever cancelled it said. A work has a row for each time it was, each
-- after it was last reopened.
CREATE TABLE cancelled (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    why TEXT,
    PRIMARY KEY (work, at)
);

-- The work's item, which was cancelled, was reopened, for this reason: the cancel before it no longer stands, and the
-- work goes on from its records once it is let on.
CREATE TABLE reopened (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    why TEXT NOT NULL,
    PRIMARY KEY (work, at)
);

-- The work's item was ended as merged by pull request `pull` on the host of the project's repository, which was merged
-- outside the engine, with why where whoever ended it said. A row stays: an item so ended is never reopened.
CREATE TABLE merged_outside (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    pull INTEGER NOT NULL,
    why TEXT,
    PRIMARY KEY (work, at)
);

-- A switch of the installation was turned on (1) or off (0) at `time`, by `by` (`Owner`, or `Engine` as it started with
-- works going on), `n` counting from one over every switch: the latest row of a switch says how it stands, and none
-- says its default. `keep_warm`: the sessions of works that wait are kept warm; on by default. `moving_on`: the engine
-- may move to another account at the usage limit of the one in use; off by default. `architect_answers`: the
-- architects answer the questions put to the owner, as their rules say; off by default. Only the owner turns them on or
-- off. `everything_paused` is retired: it said whether every work was paused. Its rows are kept as what was, and
-- none is written now. The switches are the installation's, not a work's, and the engine's own state and no setting,
-- so that a change takes effect at once.
CREATE TABLE switches (
    n INTEGER PRIMARY KEY,
    switch TEXT NOT NULL CHECK (switch IN ('keep_warm', 'moving_on', 'architect_answers', 'everything_paused')),
    is_on INTEGER NOT NULL CHECK (is_on IN (0, 1)),
    by TEXT NOT NULL CHECK (by IN ('Owner', 'Engine')),
    time INTEGER NOT NULL
);

-- The running scope changed at `time`, `n` counting from one: the item `item` was opened (`open` 1), so that it and
-- every item it depends on, directly or not, run, or closed (`open` 0); a row with no item closes every item, as the
-- engine writes as it starts after a stop whose `works` is `Held`. The items open are those opened since the latest row
-- with no item and not closed since; nothing of an item outside them runs. `by` is who changed it (JSON, as an actor is
-- kept in `item_changes`); none for the engine. It is the installation's, not a work's.
CREATE TABLE run_scope (
    n INTEGER PRIMARY KEY,
    time INTEGER NOT NULL,
    item INTEGER REFERENCES items (number),
    open INTEGER NOT NULL CHECK (open IN (0, 1)),
    by TEXT,
    CHECK (item IS NOT NULL OR open = 0)
);

-- The engine was asked to stop at `time` (`what`: `Asked`, once what is under way has ended, or `Now`, at once), or
-- started again after a stop (`Over`), `n` counting from one: the latest row says whether a stop stands, which it does
-- while that row is `Asked` or `Now`, and none that none does. While a stop stands no new agent round begins. It is
-- the installation's, not a work's. `works` is what the owner chose for the running scope when the engine starts again:
-- `Held`, which the start does for every start that follows no such choice, closes every item (`run_scope`), so that
-- nothing runs until the owner opens it again, and `GoOn` leaves the scope as it stood; the latest row's choice is the
-- one the next start reads, a row kept before the choice existed reads as `Held`. Before the running scope, `Held`
-- paused the works going on in a batch of the engine's for the owner to let on.
CREATE TABLE stops (
    n INTEGER PRIMARY KEY,
    what TEXT NOT NULL CHECK (what IN ('Asked', 'Now', 'Over')),
    time INTEGER NOT NULL,
    works TEXT NOT NULL DEFAULT 'Held' CHECK (works IN ('Held', 'GoOn'))
);

-- An account the agents' program may run under was added, removed, or taken by the owner as the one the agents run
-- under, or marked open or closed to moves (`what`: `Added`, `Removed`, `Taken`, `OpenedToMoves` or `ClosedToMoves`), by
-- the name the owner gave it, at `time`, `n` counting from one. Its credential is kept outside the store, under the
-- name: a token in the login keychain, or a login directory in the data directory, which `kind` says of a row that adds
-- the account (`Token` or `Login`) and of no other. `program` says of a row that adds the account, and of no other, the
-- agents' program it was added for, by the name the settings give the program: a row of any other kind belongs to the
-- program of the latest row that added its name before it. The account in use is the latest taken that was not removed
-- since; with none, the agents run under no account and no round begins. An account is open to moves, which is whether
-- the engine may take it at a usage limit, as the latest of the rows that add it and mark it says: the row that adds it
-- says it is open, so that an account added again starts open.
-- It is the installation's, not a work's, and it is the engine's own state and no setting, so that a change takes
-- effect at once. `taker` says who took the account, the owner or the engine, which takes one only at a usage limit
-- where the owner has switched that on; `left_resets` is, for an account the engine took, when the usage limit of the
-- account it left resets, where that was said; `left_ceiling` names the window and percentage when that limit was
-- set by the owner.
CREATE TABLE accounts (
    n INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    what TEXT NOT NULL CHECK (what IN ('Added', 'Removed', 'Taken', 'OpenedToMoves', 'ClosedToMoves')),
    time INTEGER NOT NULL,
    taker TEXT NOT NULL DEFAULT 'Owner' CHECK (taker IN ('Owner', 'Engine')),
    left_resets INTEGER,
    kind TEXT CHECK (kind IN ('Token', 'Login')),
    program TEXT CHECK (program <> ''),
    left_ceiling TEXT,
    CHECK ((what = 'Added') = (kind IS NOT NULL)),
    CHECK ((what = 'Added') = (program IS NOT NULL))
);

-- Each change to an owner's ceiling, keyed to the row that added the account and the provider's window name.
-- A null percentage clears the ceiling.
CREATE TABLE account_usage_ceiling_edits (
    n INTEGER PRIMARY KEY,
    account INTEGER NOT NULL REFERENCES accounts(n),
    window TEXT NOT NULL CHECK (window <> ''),
    percent REAL CHECK (percent >= 0 AND percent <= 100)
) STRICT;

-- A window of an account's usage as a program said it, kept where its utilization, the time it resets, its length or
-- whether it refused calls differs from the row before of the account and the window, so that how the window stood over
-- time is known. A row says what was true when it was read and is never taken as what holds now. `utilization` is from
-- 0 to 1, `resets` and `time` are in milliseconds since 1970 and `length` is the length of a cycle in milliseconds;
-- each is NULL where the program did not say it.
CREATE TABLE account_readings (
    n INTEGER PRIMARY KEY,
    account INTEGER NOT NULL REFERENCES accounts (n),
    window TEXT NOT NULL CHECK (window <> ''),
    time INTEGER NOT NULL,
    utilization REAL,
    resets INTEGER,
    length INTEGER,
    refused INTEGER NOT NULL
) STRICT;
CREATE INDEX account_readings_of_a_window ON account_readings (account, window, n);
CREATE INDEX account_readings_by_time ON account_readings (time);

-- The active edit and last valid reading of each configured window, including its established deadline.
-- Hidden from agents.
CREATE TABLE account_usage_ceilings (
    account INTEGER NOT NULL REFERENCES accounts(n),
    window TEXT NOT NULL CHECK (window <> ''),
    edit INTEGER NOT NULL REFERENCES account_usage_ceiling_edits(n),
    reading TEXT,
    PRIMARY KEY (account, window)
) STRICT;

-- Provider limits still holding an account when its last ceiling was cleared. One private cache row per addition.
-- Hidden from agents.
CREATE TABLE account_retained_provider_limits (
    account INTEGER PRIMARY KEY REFERENCES accounts(n),
    limits TEXT NOT NULL
) STRICT;

-- The slots of `project`, which bound how many rounds of agents of its works go on at once, were set to this number at
-- `time`, as the engine started with them or the owner changed them, `n` counting from one: the latest row of a project
-- says how many it has, and a time before its first has none recorded. A row with no `project` (NULL) was kept while
-- every project shared one number of slots, and says that number, of every project together, until the rows of the
-- projects that follow it.
CREATE TABLE slots_set (
    n INTEGER PRIMARY KEY,
    slots INTEGER NOT NULL,
    time INTEGER NOT NULL,
    project TEXT
);

-- The text of the installation's settings (`install.toml`) as the engine read it as it started, once for each text, by
-- its digest (SHA-1, in hexadecimal). It holds the paths of this machine, so agents are not given it: the owner and the
-- assistant read it from the store's file, and an agent sees which launches ran with the same text by `launches.settings`.
CREATE TABLE settings_texts (
    digest TEXT PRIMARY KEY,
    text TEXT NOT NULL -- Hidden from agents.
);

-- The engine ran on this store from `time`, `n` counting from one in the order of the starts: one row for each start
-- that got as far as running, with the program as it names itself (`program`: its version and the commit it was built
-- from, as `wf-agents --version` says them, `unknown` where the build was given none) and the digest of the settings
-- text it read (`settings`, a row of `settings_texts`; null for an engine that ran on a script, which reads no
-- settings). A start refused before the store was opened (a settings file that does not read, a data directory another
-- engine holds) is in no row: the engine's log says it. It is the installation's, not a work's.
CREATE TABLE launches (
    n INTEGER PRIMARY KEY,
    time INTEGER NOT NULL,
    program TEXT NOT NULL,
    settings TEXT REFERENCES settings_texts (digest)
);

-- The owner saved settings while the engine ran, and the engine put them in force at `time`, `n` counting from one in
-- the order they were put: one row for each time, with the launch that ran them and the digest of the settings text put
-- in force (`settings`, a row of `settings_texts`). The settings in force for a thing the engine took is read from its
-- moment: the moment's `applied`, a row of this table, or, where that is null, the settings of the moment's launch
-- (`launches.settings`). The time of a row is never matched against the time of a thing.
CREATE TABLE settings_applied (
    n INTEGER PRIMARY KEY,
    launch INTEGER NOT NULL REFERENCES launches (n),
    time INTEGER NOT NULL,
    settings TEXT NOT NULL REFERENCES settings_texts (digest)
);

-- The version of each flow the launch installed, by the flow's name: a row of `flows`.
CREATE TABLE launch_flows (
    launch INTEGER NOT NULL REFERENCES launches (n),
    name TEXT NOT NULL,
    version TEXT NOT NULL REFERENCES flows (version),
    PRIMARY KEY (launch, name)
);

-- How a launch ended, where the engine could say: `Stopped` (the stop the owner asked for, which `stops` says was asked,
-- ended it), `Signal` (the program was sent TERM, INT or HUP; `why` names it), `Fault` (the engine's loop failed, or
-- the engine could not go on from the store, which `why` says) or `Server` (the server of the pages ended first). A
-- launch that has no row here and is followed by a later launch ended without saying how: it was killed, the machine
-- lost power, or it failed past saying so. The latest launch with no row may be running.
CREATE TABLE launch_ends (
    launch INTEGER PRIMARY KEY REFERENCES launches (n),
    time INTEGER NOT NULL,
    how TEXT NOT NULL CHECK (how IN ('Stopped', 'Signal', 'Fault', 'Server')),
    why TEXT NOT NULL
);

-- What the engine read of a nightly workflow of a project (`[ci.nightly]` of its declaration) on the main branch, at
-- `read_at`, `n` counting from one: a row is kept only where the reading differs from the one before it of the same
-- project and workflow, so the latest row of a workflow says how it stands. `state` is `Passed`, `Failed` (the latest
-- run that judged anything failed), `NotRun` (it never ran, ran less lately than it usually does, its recent runs were
-- cancelled or skipped and judged nothing, or GitHub shows it in a state other than active; `why` says which and names
-- that state), `CadenceUnknown` (it ran once and passed, so there is no gap to tell by), `Unreadable` (GitHub could not
-- be read for it: `why` says why, `held` whether the cause passes by itself), `Off` (the owner turned the workflow off
-- by hand on GitHub, so it is not expected to run) or `NotDue` (it has no run yet and its first scheduled run is not
-- due: `why` says when). `run`, `url` and `head` are the run the reading rests on, its number, its address and the
-- commit of main it ran on, and `at` when it ended where it failed and else when it began; all four are null where the
-- workflow never ran or could not be read, and `run` may be set for `Off`. `found` is JSON: for a failed run each job
-- that failed with its address and, for a job with no failed test of its own, the end of its failed step, and the tests
-- that failed or why they could not be read. It is the installation's, not a work's, so that a failed nightly run is
-- known on a night when no work is going on.
CREATE TABLE nightly_reads (
    n INTEGER PRIMARY KEY,
    project TEXT NOT NULL,
    workflow TEXT NOT NULL,
    read_at INTEGER NOT NULL,
    state TEXT NOT NULL CHECK (state IN ('Passed', 'Failed', 'NotRun', 'CadenceUnknown', 'Unreadable', 'Off', 'NotDue')),
    run INTEGER,
    url TEXT,
    head TEXT,
    at INTEGER,
    why TEXT, -- Hidden from agents.
    held INTEGER NOT NULL CHECK (held IN (0, 1)),
    found TEXT -- Hidden from agents.
);

-- Each start of a nightly workflow that the engine asked GitHub for, for the workflows a project declares it starts itself
-- (`ci.nightly.start_every`): a row `asked` kept before the request is sent, and a row `accepted` or `failed` once it is
-- answered, so that a start is not made again after the engine stopped between. It is the installation's, no work's.
-- `after_run` is the number GitHub gives the latest run of the workflow on main that the start was due after, 0 where it
-- had no run: the version the start is for, so that one start is made for each run the workflow's period or its failure
-- follows. `at` is when the row was kept. `answer` is `asked` (the engine was about to send the request), `accepted`
-- (GitHub took it) or `failed` (the request did not succeed: GitHub refused it or gave no answer, so whether it did
-- anything is not known; `why` says how). `why` is null for the other two. Rows are only added to.
CREATE TABLE nightly_starts (
    n INTEGER PRIMARY KEY,
    project TEXT NOT NULL,
    workflow TEXT NOT NULL,
    after_run INTEGER NOT NULL,
    at INTEGER NOT NULL,
    answer TEXT NOT NULL CHECK (answer IN ('asked', 'accepted', 'failed')),
    why TEXT, -- Hidden from agents.
    CHECK ((answer = 'failed') = (why IS NOT NULL))
);

-- What the work held outside the engine was let go, once it had ended and nothing of it was under way: a row each time
-- it ended and did, a work reopened ending again.
CREATE TABLE released (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    PRIMARY KEY (work, at)
);

-- The content of a version of a block, the version named by the place of the entry that wrote it. The bytes it takes are
-- `sum(octet_length(content))`, one sum for each block asked about: a `GROUP BY` of the blocks fails.
CREATE TABLE contents (
    work INTEGER NOT NULL REFERENCES works (number),
    block TEXT NOT NULL,
    version INTEGER NOT NULL,
    content TEXT NOT NULL,
    PRIMARY KEY (work, block, version)
);

-- The versions of a work's blocks by the place that wrote them, so that the latest is found as one row.
CREATE INDEX contents_by_version ON contents (work, version);

-- What a round of a run was given (JSON), the first round being one. Of a return sent back, the next round was given
-- why, `{"SentBack":[...]}`, each entry a kind's name or `{"Kind":{..}}`; some are too long to read but with
-- `part('given','given',rowid,1,n)`. One sent back with no next round is not here.
CREATE TABLE given (
    work INTEGER NOT NULL,
    run INTEGER NOT NULL,
    round INTEGER NOT NULL,
    given TEXT NOT NULL,
    PRIMARY KEY (work, run, round),
    FOREIGN KEY (work, run) REFERENCES started (work, run)
);

-- The rows of a work in the order the store kept them, the order of their row numbers, so that the one kept last is
-- found as one row (`work::Keyed`).
CREATE INDEX given_in_order ON given (work);

-- Something was filled into the session of a try of a round of a run, the round's first being one and the try's first
-- in its round being one: `filled` is what (JSON: a list, in the order it was filled, of which work and item the
-- session is for, the cell's task with the digest of its text, a version of a block whole or as what changed since an
-- earlier one, or the results of halts), empty where the session lacked nothing.
CREATE TABLE filled (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    run INTEGER NOT NULL,
    round INTEGER NOT NULL,
    attempt INTEGER NOT NULL,
    filled TEXT NOT NULL,
    PRIMARY KEY (work, at),
    FOREIGN KEY (work, run) REFERENCES started (work, run)
);

-- What came back at the end of a round of a run (JSON), the first round being one. A round that ended after its run
-- was abandoned has none: what came back from it was dropped. Why a return was sent back is in `given`.
CREATE TABLE back (
    work INTEGER NOT NULL,
    run INTEGER NOT NULL,
    round INTEGER NOT NULL,
    back TEXT NOT NULL, -- Hidden from agents.
    PRIMARY KEY (work, run, round),
    FOREIGN KEY (work, run) REFERENCES started (work, run)
);

-- The rows of a work in the order the store kept them, the order of their row numbers, so that the one kept last is
-- found as one row (`work::Keyed`).
CREATE INDEX back_in_order ON back (work);

-- What a halt is (JSON): what an agent asked for, a limit the run reached, or a wait of the engine's.
CREATE TABLE halts (
    work INTEGER NOT NULL,
    halt INTEGER NOT NULL,
    what TEXT NOT NULL, -- Hidden from agents.
    PRIMARY KEY (work, halt),
    FOREIGN KEY (work, halt) REFERENCES halted (work, halt)
);

-- The rows of a work in the order the store kept them, the order of their row numbers, so that the one kept last is
-- found as one row (`work::Keyed`).
CREATE INDEX halts_in_order ON halts (work);

-- Each call of a tool an agent asked for, a row for each halt that is one; the halt itself holds the request, which a
-- query may not read. The run that asked is in `halted` (join on `work` and `halt`), its cell in `started`.
CREATE TABLE tool_calls (
    work INTEGER NOT NULL,
    halt INTEGER NOT NULL,
    tool TEXT, -- The tool asked for, as `query` or `run_tests`; NULL where the name is no tool's name.
    -- The earliest call of the same tool and request among those compared: this return's, and those of the cell's latest
    -- runs in a row that each dealt with nothing and asked for calls (a run that dealt with something, or asked for no
    -- call, ends the row). The call itself (`halt`) where none of them asked it, else the earlier call it repeats. Of
    -- the calls made before this was kept, only those then recorded as new requests have a value, their own `halt`; the
    -- others are NULL, not judged, which says neither that they were new nor that they repeated.
    first_asked INTEGER,
    PRIMARY KEY (work, halt),
    FOREIGN KEY (work, halt) REFERENCES halted (work, halt)
);

-- The rows of a work in the order the store kept them, the order of their row numbers, so that the one kept last is
-- found as one row (`work::Keyed`).
CREATE INDEX tool_calls_in_order ON tool_calls (work);

-- The result of a halt. A call of a tool whose file says its results are not kept (`kept = false`), as a query of these
-- records, has none here: `done` keeps that it was answered and when, and the round given its result holds it in its
-- message. A result kept before such calls kept none is here as it was.
CREATE TABLE results (
    work INTEGER NOT NULL,
    halt INTEGER NOT NULL,
    result TEXT NOT NULL, -- Hidden from agents.
    PRIMARY KEY (work, halt),
    FOREIGN KEY (work, halt) REFERENCES halted (work, halt)
);

-- The rows of a work in the order the store kept them, the order of their row numbers, so that the one kept last is
-- found as one row (`work::Keyed`).
CREATE INDEX results_in_order ON results (work);

-- A call of a tool whose results are not kept was made again, and its answer taken at `at`: it had its result, which
-- the engine lost as it read the work from the store again, as when it starts again, before a round was given it.
CREATE TABLE made_again (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    halt INTEGER NOT NULL,
    PRIMARY KEY (work, at),
    FOREIGN KEY (work, halt) REFERENCES halted (work, halt)
);

-- Each round the owner or the overseer asked to end, at the place of their act: who asked, and why, are the row of
-- `acted` at the same place. The round is stopped, and fails for it.
CREATE TABLE end_asked (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    run INTEGER NOT NULL,
    round INTEGER NOT NULL,
    PRIMARY KEY (work, at),
    FOREIGN KEY (work, run) REFERENCES started (work, run)
);

-- Each measurement of a call of `run_tests` that the owner or the overseer cancelled, by its place among those the
-- request names: who cancelled it, and why, are the row of `acted` at the same place.
CREATE TABLE measure_cancelled (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    call INTEGER NOT NULL,
    place INTEGER NOT NULL,
    PRIMARY KEY (work, at),
    FOREIGN KEY (work, call) REFERENCES halted (work, halt)
);

-- What came of each answer to a `query` call that was taken, the first of a call or one of the call made again, at the
-- place of the entry that took it (its `done` or `made_again`). No row: not kept, as of a call of another tool, one
-- withdrawn, and an answer taken before these were kept.
CREATE TABLE query_outcomes (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    halt INTEGER NOT NULL,
    failed INTEGER NOT NULL CHECK (failed IN (0, 1)), -- 1 where the answer is an error in place of rows.
    -- The tables and views the query named, each with the columns it named of it, as JSON `{"table": ["column", ...]}`
    -- (read with `json_each`): what the statement names, not the rows it touched, a view by its own name and not by what
    -- it reads inside. Of a failed query, what was seen before it failed, which may be part or nothing.
    reads TEXT NOT NULL,
    PRIMARY KEY (work, at),
    FOREIGN KEY (work, halt) REFERENCES halted (work, halt)
);

-- A batch of the tool `act` that asked to close pull requests of its project's repository, kept with the batch at
-- `at`: the work whose call (`call`, a halt of the work) asked for it, which is the project's architect, the project
-- whose repository holds them, and what the call's result says of the batch (`made`). The call waits for the project's
-- host to say what came of each close, and is answered with `made` and that; a batch whose call has its result
-- (`done`) waits for nothing. Each close it asked for is in `pull_closes`.
CREATE TABLE pull_closings (
    work INTEGER NOT NULL,
    call INTEGER NOT NULL,
    project TEXT NOT NULL,
    made TEXT NOT NULL, -- Hidden from agents.
    at INTEGER NOT NULL,
    progress TEXT, -- Hidden from agents.
    PRIMARY KEY (work, call),
    FOREIGN KEY (work, call) REFERENCES halted (work, halt)
);

-- A pull request a batch of `pull_closings` asked to close, its nth counting from one: its number on the project's
-- host, and the words said on it as it is closed, which hold the architect's reason.
CREATE TABLE pull_closes (
    work INTEGER NOT NULL,
    call INTEGER NOT NULL,
    n INTEGER NOT NULL,
    pull INTEGER NOT NULL,
    said TEXT NOT NULL,
    PRIMARY KEY (work, call, n),
    UNIQUE (work, call, pull),
    FOREIGN KEY (work, call) REFERENCES pull_closings (work, call)
);

-- An item a batch of the tool `act` added, its nth add counting from one: the work whose call (`call`, a halt of the
-- work) asked for the batch, which is the project's architect, and the number the add gave its item. Kept with the
-- batch, so that what the batch added is named by its number, an add with no `as` among them; a batch kept before the
-- store kept these has none. It is kept though the added items' `acted` rows name the call too, since reading them by
-- the call would scan a column of JSON no index holds, and could not tell an add from another act of the call.
CREATE TABLE act_adds (
    work INTEGER NOT NULL,
    call INTEGER NOT NULL,
    n INTEGER NOT NULL,
    item INTEGER NOT NULL REFERENCES items (number),
    PRIMARY KEY (work, call, n),
    FOREIGN KEY (work, call) REFERENCES halted (work, halt)
);

-- Whether a batch of the tool `act` the engine answered was made (1) or refused (0): the work whose call (`call`, a
-- halt of the work) asked for the batch, which is the project's architect. Kept in the scope of the store the call
-- opened, so that the owner's page tells a batch made from one refused by it, the call's result being words for the
-- agent, which change as the tool's file is reworded; a batch answered before the store kept these has none.
CREATE TABLE act_batches (
    work INTEGER NOT NULL,
    call INTEGER NOT NULL,
    made INTEGER NOT NULL CHECK (made IN (0, 1)),
    PRIMARY KEY (work, call),
    FOREIGN KEY (work, call) REFERENCES halted (work, halt)
);

-- What a round of a run that ended took, the first round being one: its cost in millionths of a dollar, whether some of
-- its cost is not known (1 where calls of it that the agents' program reported no cost of could not be priced by any
-- earlier report of their model, `usd_micros` holding nothing of them), its tokens (the tokens sent and not read from
-- the cache, sent fresh or written to it; of them, those written to it, NULL where what the round took was kept before
-- the written ones were kept apart; those read from the cache; and those that came back), the context it ended with in
-- tokens (NULL where it is not known), how often its session was compacted, and whether some count of its tokens is not
-- known (`uncounted` 1: each count here is then at least what it took, and none teaches a price; the cost may be known).
CREATE TABLE spent (
    work INTEGER NOT NULL,
    run INTEGER NOT NULL,
    round INTEGER NOT NULL,
    usd_micros INTEGER NOT NULL,
    unpriced INTEGER NOT NULL DEFAULT 0,
    uncached_tokens INTEGER NOT NULL,
    cache_written_tokens INTEGER,
    cached_tokens INTEGER NOT NULL,
    output_tokens INTEGER NOT NULL,
    context_tokens INTEGER,
    compactions INTEGER NOT NULL DEFAULT 0,
    uncounted INTEGER NOT NULL DEFAULT 0,
    -- Of `cache_written_tokens`, those written to be kept an hour; NULL where how long they are kept is not known.
    cache_written_long_tokens INTEGER,
    PRIMARY KEY (work, run, round),
    FOREIGN KEY (work, run) REFERENCES started (work, run)
);

-- The rows of a work in the order the store kept them, the order of their row numbers, so that the one kept last is
-- found as one row (`work::Keyed`).
CREATE INDEX spent_in_order ON spent (work);

-- A new session of a line of the work began, or begins with the line's next round, and why (JSON).
CREATE TABLE sessions (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    line TEXT NOT NULL,
    why TEXT NOT NULL,
    PRIMARY KEY (work, at)
);

-- A try of a round of a run began, the round's first being one and the try's first in its round being one, on this
-- level, model, reasoning effort (NULL where the program ran at its own), directory of the program's settings and
-- sessions (NULL where it ran with its own default directory) and account, by the name the owner gave it (NULL where
-- none was in use, and the program ran on the sign-in of its directory), with the agents' program by the name the
-- engine's binary registers it under (`claude` for a try kept before tries kept their program, which every try then
-- ran with).
CREATE TABLE ran (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    run INTEGER NOT NULL,
    round INTEGER NOT NULL,
    attempt INTEGER NOT NULL,
    level TEXT NOT NULL,
    model TEXT NOT NULL,
    effort TEXT,
    directory TEXT, -- Hidden from agents.
    account TEXT,
    program TEXT NOT NULL DEFAULT 'claude',
    PRIMARY KEY (work, at),
    FOREIGN KEY (work, run) REFERENCES started (work, run)
);

-- What the calls to the model of a try of a round of a run came to, the round's first being one and the try's first in
-- its round being one, as its carrier read them from the agents' program: the tokens of its prompts sent fresh, read
-- from the prompt cache and written to it, those its model thought in (NULL where the program did not say) and its
-- turns; how many calls to the model the session's own agent made (`model_calls`), what its first call read from the
-- cache and its whole prompt (NULL where it made none), the tokens its context grew by over the calls, the characters
-- of its message (`given`; before the run guard was removed, with those of the return before it in the session), what
-- came before the session's messages in its prompt (`before`, JSON: each part by its name, with its value or digest),
-- and, each 1 or 0, whether its program said it took the message in, whether the run guard found its context past its
-- lines (only before the guard was removed), and whether what its round took was priced from its calls, no result
-- saying it; and, 1 or 0, whether its program compacted the session before the first call (`compacted_first`), 0 for a
-- try kept before this was kept.
CREATE TABLE measured (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    run INTEGER NOT NULL,
    round INTEGER NOT NULL,
    attempt INTEGER NOT NULL,
    input_tokens INTEGER NOT NULL,
    cache_read_tokens INTEGER NOT NULL,
    cache_written_tokens INTEGER NOT NULL,
    thinking_tokens INTEGER,
    turns INTEGER NOT NULL,
    model_calls INTEGER NOT NULL,
    first_read INTEGER,
    first_context INTEGER,
    added INTEGER NOT NULL,
    given INTEGER NOT NULL,
    before TEXT NOT NULL,
    received INTEGER NOT NULL,
    crossed INTEGER NOT NULL,
    priced INTEGER NOT NULL,
    compacted_first INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (work, at),
    FOREIGN KEY (work, run) REFERENCES started (work, run)
);

-- A program the engine ran for the work ended by itself and left `processes` running in its process group, one or
-- more, which its carrier stopped before it gave the program's end: no one read what they would have printed, and what
-- they took is counted nowhere else. `of` says which program (JSON: `kind` and its fields): a try of a round of a run
-- (`try`, with `run`, `round` and `attempt`, the round's first being one and the try's first in its round being one),
-- the project's check run by a round of an act (`act`, with `run` and `round`) or for a call of a tool (`call`, with
-- `call`), a keep-warm ping of the session of a line (`ping`, with `line` and `session`), or a fork of the session of a
-- round of a run (`fork`, with `run` and `round`, the first being one).
CREATE TABLE left_behind (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    of TEXT NOT NULL,
    processes INTEGER NOT NULL CHECK (processes > 0),
    PRIMARY KEY (work, at)
);

-- The agents' program of a try of a round of a run, the round's first being one and the try's first in its round
-- being one, said the session it ran in by `id`, the program's own: a program that names the sessions it begins says
-- so, and the line's next round goes on in the session under that id.
CREATE TABLE said_sessions (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    run INTEGER NOT NULL,
    round INTEGER NOT NULL,
    attempt INTEGER NOT NULL,
    id TEXT NOT NULL,
    PRIMARY KEY (work, at),
    FOREIGN KEY (work, run) REFERENCES started (work, run)
);

-- A keep-warm ping of the session of a line, its sessions counted from none, which keeps its prompt cache while the
-- line waits: what it took, its cost and tokens as a round's are told in `spent`, and why it failed where it did (NULL
-- where it did not), which may name paths of the machine.
CREATE TABLE pinged (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    line TEXT NOT NULL,
    session INTEGER NOT NULL,
    usd_micros INTEGER NOT NULL,
    unpriced INTEGER NOT NULL DEFAULT 0,
    uncached_tokens INTEGER NOT NULL,
    cache_written_tokens INTEGER,
    cached_tokens INTEGER NOT NULL,
    output_tokens INTEGER NOT NULL,
    context_tokens INTEGER,
    compactions INTEGER NOT NULL,
    failed TEXT, -- Hidden from agents.
    uncounted INTEGER NOT NULL DEFAULT 0,
    -- Of `cache_written_tokens`, those written to be kept an hour; NULL where how long they are kept is not known.
    cache_written_long_tokens INTEGER,
    program TEXT, -- The agents' program it was started as; NULL where it was kept before this was kept.
    model TEXT, -- The model it was started on; NULL as `program` is.
    account TEXT, -- The account it was started under, by the name the owner gave it; NULL where none was in use too.
    PRIMARY KEY (work, at)
);

-- A fork of a round's session that began, before its program was started: the run and the round whose session it is
-- forked from, and its number among the forks of that round, by which the files it keeps are named. A fork whose end
-- no `forked` entry of its round follows is one the engine ended before it recorded it, and its cost is recorded as
-- the engine starts again. A fork kept before this was kept has none.
CREATE TABLE fork_began (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    run INTEGER NOT NULL,
    round INTEGER NOT NULL,
    n INTEGER NOT NULL,
    reading TEXT, -- Hidden from agents. The isolated call and source before its program starts.
    -- The work that asked for the fork and pays for it; NULL where this work pays.
    payer INTEGER REFERENCES works (number),
    PRIMARY KEY (work, at)
);

-- A fork of a round's session asked a question, whether it answered or not: the run and the round whose session it was
-- forked from, and what it took, its cost and tokens as a round's are told in `spent`.
CREATE TABLE forked (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    run INTEGER NOT NULL,
    round INTEGER NOT NULL,
    usd_micros INTEGER NOT NULL,
    unpriced INTEGER NOT NULL DEFAULT 0,
    uncached_tokens INTEGER NOT NULL,
    cache_written_tokens INTEGER,
    cached_tokens INTEGER NOT NULL,
    output_tokens INTEGER NOT NULL,
    -- The isolated reading trial, as JSON: source, caller, approved paths, ranges and delivery status by start.
    -- Ordinary forks name none. This summary contains no file text or raw answers.
    reading TEXT,
    -- The work that asked for the fork and pays for it, as its `fork_paid` row says; NULL where this work pays. A row
    -- with a payer is no part of what this work spent.
    payer INTEGER REFERENCES works (number),
    uncounted INTEGER NOT NULL DEFAULT 0,
    -- Of `cache_written_tokens`, those written to be kept an hour; NULL where how long they are kept is not known.
    cache_written_long_tokens INTEGER,
    program TEXT, -- The agents' program it was started as; NULL where it was kept before this was kept.
    model TEXT, -- The model it was started on; NULL as `program` is.
    account TEXT, -- The account it was started under, by the name the owner gave it; NULL where none was in use too.
    PRIMARY KEY (work, at)
);

-- A fork a work asked of a round of another work, which it pays for: the work and the run and the round whose session
-- was forked, and what it took, told as in `spent`. What a work spent is its rounds, its keep-warm pings, its `forked`
-- rows with no payer and its rows here.
CREATE TABLE fork_paid (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    forked_work INTEGER NOT NULL REFERENCES works (number),
    run INTEGER NOT NULL,
    round INTEGER NOT NULL,
    usd_micros INTEGER NOT NULL,
    unpriced INTEGER NOT NULL DEFAULT 0,
    uncached_tokens INTEGER NOT NULL,
    cache_written_tokens INTEGER,
    cached_tokens INTEGER NOT NULL,
    output_tokens INTEGER NOT NULL,
    uncounted INTEGER NOT NULL DEFAULT 0,
    -- Of `cache_written_tokens`, those written to be kept an hour; NULL where how long they are kept is not known.
    cache_written_long_tokens INTEGER,
    program TEXT, -- The agents' program it was started as; NULL where it was kept before this was kept.
    model TEXT, -- The model it was started on; NULL as `program` is.
    account TEXT, -- The account it was started under, by the name the owner gave it; NULL where none was in use too.
    PRIMARY KEY (work, at)
);

-- A pull request the host of the work's repository found the work checked through, opening it where the work had
-- none: its number on the host and its address, kept where it is another than the one kept before; the latest is the
-- work's.
CREATE TABLE pulls (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    number INTEGER NOT NULL,
    url TEXT NOT NULL,
    PRIMARY KEY (work, at)
);

-- Every test name that any run of the CI of a project reported, runs of the works' branches included, so that most rows
-- are not tests of main: take the name of a test for `run_tests` from `tests_on_main`, not from here. A test is named by
-- the unit it is in and its own name, kept once for every run that reported it. Its number is given by the store,
-- counting from one. A name is never taken out, so a test that is gone keeps its name and the times it ran in, and a
-- test whose name changed is two rows. A Rust test's unit is its test program as nextest names it (`carry::all`) and
-- its name the test's path in the program; a page test's unit is its file (`src/console/X.dom.test.tsx`) and its name
-- its describes and its title joined by ` > `, so that `name LIKE '%a word of the title%'` finds it. A test whose
-- program was moved or renamed is under two units (`driver::driver` and `driver::all`), each with the times it ran in
-- under that unit. The times of a test are looked for by `timed_tests.test`, which is indexed.
CREATE TABLE tests_ever_reported (
    test INTEGER PRIMARY KEY,
    unit TEXT NOT NULL,
    name TEXT NOT NULL,
    UNIQUE (unit, name)
);

-- A machine the project's CI ran tests on, by the name its jobs gave it (a self-hosted runner's declared name, or the
-- model and image a job on a machine of the host's said it ran on), kept once for every test that ran on it. Its number
-- is given by the store, counting from one.
CREATE TABLE machines (
    machine INTEGER PRIMARY KEY,
    name TEXT NOT NULL UNIQUE
);

-- A run of the project's CI that the host read, and how it came to the work: `asking` is what asked for it (`call/<call>`
-- of `run_tests`, or `run/<run>/round/<round>` of the check before the merge or of the act `precheck`), `source` is
-- `fast` (the fast workflow), `first` (the fast workflow's run of the checks a project runs first, which the check
-- before the merge asks for on the commit beside the full workflows), `full` (the full workflows), `search` (a run, of
-- the fast workflow or of full workflows, that a step of the search of a lot that fails asks for on a commit before the
-- lot's last, of only what failed the last: no reading of main), `main_full` (a full workflow the check before the
-- merge or the act `precheck` runs on main's head, to tell whether main fails it as the commit does: the check's run is
-- a reading of main, where no commit the check judged is, and the act's is none), `measure` (a measurement a call of
-- `run_tests` named: it has jobs and no test and no step), `precheck` (a run of the workflows a project runs on a
-- waiting work, on top of the works being checked or on main alone: no reading of main, and no run of a commit the
-- check judged) or `command` (a host's run of the project's check command, which has no job and no test), `commit_id`
-- is the commit it
-- ran on, and `workflow` is the workflow it is a run of, by the name of its file (empty for a host's command). A run of a
-- measurement says which measurement it is of in `measure`, the name the project declares it by, since every measurement
-- of a project may share one workflow; it is empty for every other run. The same asking of the same source on the same
-- commit, workflow and measurement is kept once; the check before a merge asks for each of the project's full workflows
-- under one asking, so it has a run for each. The check asks for the same tests of one commit again where a test it is
-- judging for its time took longer than the project's limit, and it asks for a full workflow of the commit again, once,
-- as soon as the workflow's own run has ended, where a job of that run did not pass with no failed test of its own to
-- explain it, and once more, for all the full workflows, where the tests that passed were past the history of their
-- machine and nothing else failed, on the machine that was past it (so that a workflow may have several runs under one
-- asking, and the check is judged by the latest); each such run is told from the one before it by `again`: none for the
-- run first asked for, one more for the run again for a job, and four more for the run again for time; a
-- call that names the same measurement more than once has `again` count its entries, so that each is a run of its own.
-- A measurement runs in slices, each a run of its own: `slice` says which slice of the measurement's runs a run is, from
-- 0, and is 0 for every other run. So the same asking, source, commit, workflow, measurement, `again` and `slice` is kept
-- once. A run of the fast workflow, of the checks the project runs first or of a measurement says the commit of main its
-- commit stood on: the newest commit of main its commit contains, `base_commit`, when that commit was made, `base_time`,
-- and the work whose merge made it, `base_work`, from the work line of the commit's message; a measurement's is the
-- commit it was measured against, and its `base_commit` is the one its workflow was given. All three are null for a run
-- that stood on no known commit of main, for a run of the full workflows, and for a measurement kept before it said, and
-- `base_work` for a commit whose message names no work. A run is a work's (`work` and `at`, its place among the work's
-- records, are set and `project` is null) or a reading of main that no work asked for (`source` is `nightly`,
-- `project` is the project whose nightly workflow made it, and `work` and `at` are null): the steps a nightly run
-- measured at a commit of main, one reading for each commit, whose `asking` is `nightly/<the run's number on GitHub>`,
-- whose `commit_id` is the commit measured and the commit of
-- its `base_commit`, with that commit's time and work. A reading of main is kept once for each project, workflow,
-- asking and commit. `reading` is the store's number for the row, which the steps of the run name it by. A run of the fast
-- or the full workflows or of a measurement says the machine the engine placed it on among those its workflow may run on
-- (`picked_machine`, as the project's declaration names it) and why (`picked_why`: `build_here`, the work's build is on it
-- and it had an idle runner; `first`, the first machine declared that was open and had an idle runner; `queued`, none had
-- an idle runner, so the run queued on the machine of the work's build or the first open; `only`, the one machine the run
-- may be placed on (the one declared, the one left where a fault of a step keeps the measurement from the others, or the
-- one a full run again for time is kept to);
-- `from_title`, a run asked for before the engine started again was on it already, which its title says); both are null for a host's
-- command, for a reading of main, and for a run kept before they were. `run_id` is the number GitHub gives the run, which
-- tells a run from every other: a round of the check tried again reads the runs of the round before it, each under an
-- asking of its own, and every reading of one run has its number; it is null for a host's command, for a reading of main
-- and for a run kept before it was. `timed_jobs.machine` is where a job really ran.
CREATE TABLE timed (
    reading INTEGER PRIMARY KEY,
    work INTEGER REFERENCES works (number),
    at INTEGER,
    project TEXT,
    asking TEXT NOT NULL,
    source TEXT NOT NULL,
    commit_id TEXT NOT NULL,
    workflow TEXT NOT NULL,
    again INTEGER NOT NULL DEFAULT 0,
    base_commit TEXT,
    base_time INTEGER,
    base_work INTEGER,
    measure TEXT NOT NULL DEFAULT '',
    slice INTEGER NOT NULL DEFAULT 0,
    picked_machine TEXT,
    picked_why TEXT CHECK (picked_why IN ('build_here', 'first', 'queued', 'only', 'from_title')),
    run_id INTEGER,
    UNIQUE (work, at),
    UNIQUE (project, workflow, asking, commit_id),
    CHECK (
        (work IS NOT NULL AND at IS NOT NULL AND project IS NULL AND source <> 'nightly')
        OR (work IS NULL AND at IS NULL AND project IS NOT NULL AND source = 'nightly'
            AND base_commit = commit_id AND base_time IS NOT NULL)
    )
);

-- Each job of a run kept in `timed` that came to a conclusion: how long it took from its start to its end, in
-- milliseconds, as the host records it (`millis`, NULL where the host gave no time), how long it waited for a runner from
-- when the host created it to when it started (`queued_millis`, NULL where the host gave no usable time of either, and
-- for a job kept before that was kept), whether it passed (`passed`, 1 for passed, 0 for failed, NULL where it came to
-- neither, as one cancelled or skipped, and for a job kept before its conclusion was kept: not known), and whether its
-- name was one of the checks the project's fast workflow runs by name when the host read it (`named_check`, a fact apart
-- from `passed`, 0 for a job kept before it was kept). Where it ran is told by three columns, each NULL where it is not
-- known, which is all they are for a job kept before they were kept: `machine` is the machine as the engine names one,
-- the runner label the projects declare, one name for one machine however many projects share it, or `github` for a
-- machine of GitHub's own, where the job's labels or its workflow's declared runner say so; `runner` is the name GitHub
-- gives the one runner of that machine that took the job (a machine has many runners); `created_at` is when the host
-- created the job, in milliseconds since 1970, so that the job held its runner from `created_at + queued_millis` for
-- `millis`. `machine` is no row of `machines`, which names the machine a test's results say it ran on. `failed_step` is
-- the name of the first step of the job that failed it, as the host gives the steps, NULL for a job that did not fail,
-- one the host named no failed step of, and a job kept before it was kept. A job that ended without judging the code,
-- as one cancelled, is kept too, with `cut_off` 1 (0 for every other job and for a job kept before it was): its
-- `millis` is how long it held its runner, NULL with `queued_millis` where no runner took it (not known), and no length
-- of a finished job; `stopped_step` is the first step it ended in without a verdict, NULL for a job not cut off and
-- where the host names none (not known).
CREATE TABLE timed_jobs (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    name TEXT NOT NULL,
    millis INTEGER,
    queued_millis INTEGER,
    passed INTEGER,
    named_check INTEGER NOT NULL DEFAULT 0,
    machine TEXT,
    runner TEXT,
    created_at INTEGER,
    failed_step TEXT,
    cut_off INTEGER NOT NULL DEFAULT 0,
    stopped_step TEXT,
    PRIMARY KEY (work, at, name),
    FOREIGN KEY (work, at) REFERENCES timed (work, at)
);

-- Each test of a run kept in `timed` that the run ran: whether it passed, and how long it took, in milliseconds, as the
-- run's results give it (`millis`, NULL where the results give no time), and the machine it ran on (`machine`, NULL where
-- the run did not say, and for a test kept before that was kept). `over_line` is 1 where the check before a merge
-- judged the test, one new to the project, with this run's reading, to have taken longer than the project's limit for one
-- test in three readings at the commit: the reading that completes them, over the limit as the two before it were. It is
-- 0 for every test it did not judge and for a reading that completes none; a reading kept before the check judged by
-- three readings is 1 where that run alone was over the limit. A test the run did not run is not here. `test` is the
-- test's number in `tests_ever_reported`, which holds its unit and name: join the two to find a test by name. `machine`
-- is the number in `machines`, which holds its name.
CREATE TABLE timed_tests (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    test INTEGER NOT NULL REFERENCES tests_ever_reported (test),
    passed INTEGER NOT NULL,
    millis INTEGER,
    machine INTEGER REFERENCES machines (machine),
    over_line INTEGER NOT NULL DEFAULT 0 CHECK (over_line IN (0, 1)),
    PRIMARY KEY (work, at, test),
    FOREIGN KEY (work, at) REFERENCES timed (work, at)
);
CREATE INDEX timed_tests_by_test ON timed_tests (test, work, at);

-- Each list of column names a measurement's file has had besides `side`, `round`, `piece` and `took`, kept once for every
-- slice that has it: `names` is a JSON array, in the file's order.
CREATE TABLE measurement_columns (
    list INTEGER PRIMARY KEY,
    names TEXT NOT NULL UNIQUE
);

-- Each slice of a measurement whose rows the engine took to judge it (its run finished with every job passed and its file
-- was read), with the run of `timed` it is (`work` and `at`, which say the call, the measurement, the slice, the commit and
-- the run). `columns` is the list of its file's columns (`measurement_columns`). The slice 0 of a measurement says what it
-- is judged by, the others NULL: the `reference` and `twin` sides, the time its slices may take together (`too_long_ms`)
-- and `metrics`, a JSON object of each metric's `unit` and the `resolution` in force, null where it only reports. A slice
-- has the rule of the slice 0 of the same work, asking, measure and again.
CREATE TABLE measurement_slices (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    columns INTEGER NOT NULL REFERENCES measurement_columns (list),
    reference TEXT,
    twin TEXT,
    too_long_ms INTEGER,
    metrics TEXT,
    PRIMARY KEY (work, at),
    FOREIGN KEY (work, at) REFERENCES timed (work, at)
);

-- Each row of the file of a slice of `measurement_slices`, in its order (`line`, from 0): one side's run of one piece in
-- one round, how many seconds it took by the clock (`took`), and `cells`, the values of the slice's columns as a JSON
-- array. The value of the column `wall` of each row of a work's runs is
-- `json_extract(r.cells, '$[' || c.key || ']')` in `timed t JOIN measurement_slices s USING (work, at) JOIN
-- measurement_columns n ON n.list = s.columns JOIN measurement_rows r USING (work, at), json_each(n.names) c WHERE
-- t.work = ? AND c.value = 'wall'`.
CREATE TABLE measurement_rows (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    line INTEGER NOT NULL,
    side TEXT NOT NULL,
    round INTEGER NOT NULL,
    piece TEXT NOT NULL,
    took REAL NOT NULL,
    cells TEXT NOT NULL,
    PRIMARY KEY (work, at, line),
    FOREIGN KEY (work, at) REFERENCES measurement_slices (work, at)
);

-- Each step of a run kept in `timed` that its commands reported the seconds of: the run (`reading`), the command (`rust`,
-- `page`, `lint` or, for a nightly run, `whole-rebuild`), the step, the unit the step worked on (empty for a step that
-- has none, such as the crate a compile built), the machine the command ran on (null where the run did not say) and the
-- single-thread seconds the step took, in milliseconds. Only steps whose seconds do not depend on which tests a request
-- names are here, so that the same step and unit of two runs can be compared; a step a run did not take has no row.
-- `job` is the job that reported the step, NULL for a step kept before this was kept. `job_passed` is kept only for a step
-- of a reading that has no jobs of its own, a reading of main from a nightly run: 1 where the job is known to have passed,
-- 0 where it is known to have failed and NULL where no pass or failure of it is known; for the run of a work the result of
-- the job is in `timed_jobs.passed`, by the job's name, and is kept once, there. `status` is what the project said of how
-- the step ended, in its file of statuses beside its file of seconds: `ok` for a step that ran to its end, `failed` for one
-- that stopped or exited otherwise; NULL where it said nothing. `machine` is the number in `machines`, which holds its
-- name.
CREATE TABLE timed_steps (
    reading INTEGER NOT NULL REFERENCES timed (reading),
    command TEXT NOT NULL,
    step TEXT NOT NULL,
    unit TEXT NOT NULL,
    machine INTEGER REFERENCES machines (machine),
    millis INTEGER NOT NULL,
    job TEXT,
    job_passed INTEGER CHECK (job_passed IN (0, 1)),
    status TEXT CHECK (status IN ('ok', 'failed')),
    PRIMARY KEY (reading, command, step, unit, machine)
);

-- The list of the tests one whole run of a nightly workflow ran, for the workflows a project declares as listing its
-- tests (`ci.nightly.tests`), which leave out no group of the tests: every test of main at the run's commit. It is the
-- installation's, no work's. `run` is the number GitHub gives the run, `head` the commit it ran on and `run_at` when it
-- began, in milliseconds since 1970 (null where the host gave none). A run that left a unit unbuilt, or whose job
-- failed with no test to say why, is no whole list and has no row. Its tests are in `nightly_tests`. The names main has
-- now are in `tests_on_main`.
CREATE TABLE nightly_lists (
    listing INTEGER PRIMARY KEY,
    project TEXT NOT NULL,
    workflow TEXT NOT NULL,
    run INTEGER NOT NULL,
    head TEXT NOT NULL,
    run_at INTEGER,
    UNIQUE (project, workflow, run)
);

-- Each test of a list kept in `nightly_lists`: whether the run's results say it passed, failed or did not run
-- (`skipped`, as a test that is ignored does not; it is a test of main all the same), how long it took in milliseconds
-- (null where they give no time) and the machine it ran on (null where they say none). A test of a nightly group that
-- no merge touched has its seconds here and nowhere else. `test` is the test's number in `tests_ever_reported`, which
-- holds its unit and name: join the two to find a test by name. `machine` is the number in `machines`, which holds its
-- name.
CREATE TABLE nightly_tests (
    listing INTEGER NOT NULL REFERENCES nightly_lists (listing),
    test INTEGER NOT NULL REFERENCES tests_ever_reported (test),
    outcome TEXT NOT NULL CHECK (outcome IN ('passed', 'failed', 'skipped')),
    millis INTEGER,
    machine INTEGER REFERENCES machines (machine),
    PRIMARY KEY (listing, test)
);
CREATE INDEX nightly_tests_by_test ON nightly_tests (test, listing);

-- The tests main has now, for each workflow of each project that lists its tests (`ci.nightly.tests`): take the name of
-- a test for `run_tests` from here, not from `tests_ever_reported`. They are the tests of the workflow's latest list in
-- `nightly_lists` and the tests of the full workflows' runs, made after that list's run, of the project's works merged
-- since, each by its `unit` and `name` as `tests_ever_reported` gives them. A test a merge removed since the latest list
-- is still here until the next list. A test that a work adds or renames on its own branch is not here until the work
-- merges.
CREATE VIEW tests_on_main (
    project, -- The project's name, as `nightly_lists` has it.
    workflow, -- The nightly workflow that lists the project's tests, by its file's name.
    unit, -- The unit the test is in, as `tests_ever_reported` has it.
    name -- The test's name in its unit, as `tests_ever_reported` has it.
) AS
-- Each join is a CROSS JOIN so that the tables are read in the order written: the merges are few and the times of their
-- runs are looked for by the work, where a plan that began with the names would read the times of every test of every run.
WITH latest AS (
    SELECT l.project, l.workflow, l.listing, l.run FROM nightly_lists l
    WHERE l.run = (SELECT max(m.run) FROM nightly_lists m WHERE m.project = l.project AND m.workflow = l.workflow)
)
SELECT latest.project, latest.workflow, n.unit, n.name
FROM latest
CROSS JOIN nightly_tests t ON t.listing = latest.listing
CROSS JOIN tests_ever_reported n ON n.test = t.test
UNION
SELECT latest.project, latest.workflow, n.unit, n.name
FROM latest
CROSS JOIN merges g
CROSS JOIN timed r ON r.work = g.work AND r.source = 'full' AND r.run_id > latest.run
CROSS JOIN works w ON w.number = r.work
CROSS JOIN items i ON i.number = w.item AND i.project = latest.project
CROSS JOIN timed_tests tt ON tt.work = r.work AND tt.at = r.at
CROSS JOIN tests_ever_reported n ON n.test = tt.test;

-- A step that became slower on a machine from a commit of main, which the engine said in an observation: the commit
-- (`base`), the command, the step, the unit and the machine's name, and the observation that said it. Kept once for each,
-- so that what the engine said is not said again.
CREATE TABLE reported_slow_steps (
    base TEXT NOT NULL,
    command TEXT NOT NULL,
    step TEXT NOT NULL,
    unit TEXT NOT NULL,
    machine TEXT NOT NULL,
    observation INTEGER NOT NULL REFERENCES observations (number),
    PRIMARY KEY (base, command, step, unit, machine)
);

-- A move of a checkout to a new commit that was left unfinished, which the engine said in an observation: the checkout
-- (`checkout`), the commit it was putting in (`candidate`, empty where its record could not be read) and the observation
-- that said it. Kept once for each, so that what the engine said is not said again, though the observation was handled.
CREATE TABLE reported_unfinished_updates (
    checkout TEXT NOT NULL, -- Hidden from agents.
    candidate TEXT NOT NULL,
    observation INTEGER NOT NULL REFERENCES observations (number),
    PRIMARY KEY (checkout, candidate)
);

-- A checkout whose local main stayed behind through updates that kept failing, which the engine said in an observation:
-- the checkout (`checkout`), the commit its local main stayed at (`head`) and the observation that said it. Kept once for
-- each, so that what the engine said is not said again, though the observation was handled.
CREATE TABLE reported_behind_checkouts (
    checkout TEXT NOT NULL, -- Hidden from agents.
    head TEXT NOT NULL,
    observation INTEGER NOT NULL REFERENCES observations (number),
    PRIMARY KEY (checkout, head)
);

-- Each time a slice of a measurement of a work asked for the turn on a machine that one slice at a time runs on, and what
-- came of it, as the engine saw it: the work, what asked for it (`asking`, as in `timed`), the measurement's name and `again`
-- (as in `timed`, which tell the entries of one call apart), the machine (the runner label the projects declare), when it
-- asked (`asked`) and when it took the turn (`began`, NULL where it never did: it was told to stop or failed while it
-- waited, or its run was on the machine already when it was asked and `turns_taken` kept no turn for it; a turn the
-- engine took and lost at a stop, whose run was found again, has the `asked` and `began` that `turns_taken` kept),
-- when it ended (`ended`), the cores its workflow times
-- on as the project declares them (`cores`, NULL where it declares none) and how it ended (`how`): `finished`, `job_failed`
-- (a job of its run did not pass), `cancelled` (its run was cancelled, not by the engine as it ran), `over_limit` (the engine cancelled
-- it for taking longer than its declaration lets), `unended` (the engine cancelled it and GitHub had not ended it a
-- time the run may take after), `stopped` (the engine was told to stop while it waited or ran), `paused` (the work was
-- paused before dispatch and the slice left the queue) or `failed` (the host or its clock failed, or the request was
-- dropped before it said how it ended). Times are milliseconds since 1970. `unseen` is 1 where the engine did not see
-- all that was on the machine in this wait: it found a run of a measurement its turns do not know, or its run was on the machine already when
-- it was asked, so that what was on the machine while the engine was stopped, and where `turns_taken` kept no turn the
-- time before `asked` too, is not known. A stretch in which the machine was held or waited for, with
-- no moment in it in which none was, is the union of the rows' times from `asked` to `ended`, and is not counted
-- where one of its rows is unseen; the line a stretch under way is judged by is drawn from these. A hold under way as
-- the engine stopped is not here until a run of the same slice, asked for again, ends it: its row is then made with the
-- `asked` and `began` of the turn `turns_taken` kept, and where none was kept it is a row with no `began`, since the time
-- the turn was taken is not known. A run on a machine of the host's own, where each run has
-- one of its own, takes no turn and has no row. `disturbed` is 1 where the engine saw, while the measurement was under
-- way on a machine the installation names engine-only, a runner of the machine busy with a job that is none of the
-- measurement's run: its readings may be disturbed. It is 0 for every other turn, for a machine not named engine-only
-- included, where a job waiting at the gate is no disturbance and the engine looks for none.
-- `runner_checks_complete` is how many checks of the machine's runners the engine made, while it held the turn, that were
-- complete: it read which runners are busy, and every busy runner was either one of the measurement's own or could be told
-- not to be. A check that could not be made, or that found a busy runner it could not place, is not counted, so 0 says no
-- complete check, not that none was tried (the result `run_tests` gave says why one was not made), and a turn with
-- `disturbed` 0 and a count above 0 was looked at and nothing was seen. A check is made at least a slow poll after the
-- one before it and only once a job of the slice is seen under way, so a job that is shorter may pass between checks. It is
-- NULL for a turn kept before it was kept and for a turn on a machine not named engine-only; a turn whose run was on the
-- machine already when the engine started again counts only the checks the engine made since, and is `unseen`.
-- `slice` identifies the slice in the measurement, from zero, or -1 for a row kept before it was recorded.
-- `visit` distinguishes separate waits of the same slice, even when they ask in the same millisecond.
CREATE TABLE machine_holds (
    work INTEGER NOT NULL REFERENCES works (number),
    asking TEXT NOT NULL,
    measure TEXT NOT NULL,
    again INTEGER NOT NULL,
    machine TEXT NOT NULL,
    asked INTEGER NOT NULL,
    began INTEGER,
    ended INTEGER NOT NULL,
    cores INTEGER,
    how TEXT NOT NULL CHECK (
        how IN ('finished', 'job_failed', 'cancelled', 'over_limit', 'unended', 'stopped', 'paused', 'failed')
    ),
    unseen INTEGER NOT NULL CHECK (unseen IN (0, 1)),
    disturbed INTEGER NOT NULL DEFAULT 0 CHECK (disturbed IN (0, 1)),
    slice INTEGER NOT NULL DEFAULT -1 CHECK (slice >= -1),
    visit INTEGER NOT NULL DEFAULT 0 CHECK (visit >= 0),
    runner_checks_complete INTEGER CHECK (runner_checks_complete >= 0),
    PRIMARY KEY (work, asking, measure, again, slice, asked, visit)
);

-- Each turn on a machine that a slice of a measurement of a work took, kept as it is taken, so that a turn under way
-- as the engine stops is not lost with the engine's memory: the work, what asked for it (`asking`), the measurement's
-- name and `again` (as in `machine_holds`), the machine, when the slice asked for the turn (`asked`), when it took it
-- (`began`, which is no earlier than `asked`) and the cores its workflow times on as the project declares them (`cores`,
-- NULL where it declares none). `slice` and `visit` have the meanings they have in `machine_holds`.
-- A turn that ended has a row of `machine_holds` with its key; one with no such row is under way or was lost at a stop.
-- The engine started again, finding the run of a slice on the machine, takes the latest unfinished turn of that slice,
-- so that its `machine_holds` row has the time it really asked and took it. The engine says nothing of the machine
-- while it is stopped, so that row is still `unseen`. A run on a machine of the host's own, which takes no turn, has no row.
CREATE TABLE turns_taken (
    work INTEGER NOT NULL REFERENCES works (number),
    asking TEXT NOT NULL,
    measure TEXT NOT NULL,
    again INTEGER NOT NULL,
    machine TEXT NOT NULL,
    asked INTEGER NOT NULL,
    began INTEGER NOT NULL CHECK (began >= asked),
    cores INTEGER,
    slice INTEGER NOT NULL DEFAULT -1 CHECK (slice >= -1),
    visit INTEGER NOT NULL DEFAULT 0 CHECK (visit >= 0),
    PRIMARY KEY (work, asking, measure, again, slice, asked, visit)
);

-- What the engine said in an observation of a machine's load that went past the line of its own history: the machine,
-- what kind it was (`queue`: a run waited for a runner longer than the machine's worst waits of earlier hours; `hold`:
-- the machine was held by measurements longer than it usually is; `beside`: a job that is none of a measurement's began
-- on an engine-only machine the measurement held; `requests`: the fast requests of a project took more of the machine
-- in an hour than the project's own earlier hours did, or one request ran longer than the project's earlier ones) and
-- the observation that said it. Of `queue`, `hold` and `beside` the engine adds no second observation of a machine and
-- kind while the latest of them is not handled. A row of `requests` keeps what was said, handled or not, and the engine
-- says nothing more of the same `project`, `machine`, `judged` (`request`: one request's run time; `hour`: the time
-- the project's fast jobs took of the machine in an hour), `checks` (the checks a request's call named, joined by `,`;
-- empty where it named none, and for an hour) and `job` (the longest job of the request, or the job that took most of
-- the hour, the jobs of one matrix counted as one) until the value goes past `millis` + `line` - `usual`, or, of an
-- hour, the number of requests (`more`) or their median run (`heavier`) passes its own line where the row says it had
-- not, or the row ends: 19 hours with such requests in a row with no value past `line`. `millis` is the value left
-- standing, `line` and `usual` the line and the median it was judged by, all three in milliseconds. These columns are
-- null for the other kinds and for a row kept before them.
CREATE TABLE reported_loads (
    machine TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('queue', 'hold', 'beside', 'requests')),
    observation INTEGER NOT NULL REFERENCES observations (number),
    project TEXT,
    judged TEXT CHECK (judged IN ('request', 'hour')),
    checks TEXT,
    job TEXT,
    millis INTEGER,
    line INTEGER,
    usual INTEGER,
    more INTEGER CHECK (more IN (0, 1)),
    heavier INTEGER CHECK (heavier IN (0, 1)),
    PRIMARY KEY (observation)
);

-- What the engine said in an observation of a looped session: a session of a line whose file says `anew_at_limit`,
-- begun anew because the session before it reached the line's limit, that reached the limit too after at most one
-- round after its load. By the work, the line and the looped session's number, and the observation that said it. The
-- engine says a looped session once, and adds no observation of a work and line while the latest of them is not
-- handled.
CREATE TABLE reported_loops (
    work INTEGER NOT NULL REFERENCES works (number),
    line TEXT NOT NULL,
    session INTEGER NOT NULL,
    observation INTEGER NOT NULL REFERENCES observations (number),
    PRIMARY KEY (observation),
    UNIQUE (work, line, session)
);

-- What the engine said in an observation of a machine's fault: the machine, the workflow, the job and the step of the job
-- that failed on that machine for at least two works of a project, with no run of the same measurement passing there
-- between a failure and the newest of them, and the observation that said it. The project is the observation's
-- `reported_by`. The engine adds no second observation of the same project and four while the latest of them is not
-- handled, and, while it is not handled, runs no measurement of the project that failed at that step on that machine
-- again.
CREATE TABLE reported_machine_faults (
    machine TEXT NOT NULL,
    workflow TEXT NOT NULL,
    job TEXT NOT NULL,
    step TEXT NOT NULL,
    observation INTEGER NOT NULL REFERENCES observations (number),
    PRIMARY KEY (observation)
);

-- What the engine said in an observation of a machine whose runners it could not list in full: the machine, which list
-- of runners it could not read (`repository`: the runners of the repository a project is in, `organisation`: those of the
-- organisation that owns it), whose it is by the repository's full name or the organisation's name, and the observation
-- that named it, one row for each list that observation named. The engine adds no second observation of a machine while
-- the latest of them is not handled, and, once it is handled, adds another only for a list that latest observation did
-- not name.
CREATE TABLE reported_runner_layers (
    machine TEXT NOT NULL,
    layer TEXT NOT NULL CHECK (layer IN ('repository', 'organisation')),
    name TEXT NOT NULL,
    observation INTEGER NOT NULL REFERENCES observations (number),
    PRIMARY KEY (observation, layer, name)
);

-- The text of a project's declaration (`wf-agents.toml` on its main) as the engine read it, once for each text, by its
-- digest (SHA-1, in hexadecimal).
CREATE TABLE declaration_texts (
    digest TEXT PRIMARY KEY,
    text TEXT NOT NULL
);

-- Each reading the engine made of a project's declaration, in the order they were kept (`n`): the project, when
-- (`at`, milliseconds since 1970), the launch that read it, the commit of main it was read at (`commit_id`, whole), its
-- text (`digest`, a row of `declaration_texts`; null where main held no file there that could be read) and why the
-- engine cannot use it (`unusable`; null where it can). The first reading of each project in a launch is kept whatever
-- the reading before it was; a later reading of that launch is kept only where its text or its being usable differs from
-- the launch's last. What a launch runs on is the last of its readings of the project that is usable: where it has none,
-- the project is held, and where its last reading is unusable after a usable one, the engine runs on an older
-- declaration than main's. `observation` is the engine observation that said an unusable declaration read after the start;
-- the start's own reading of an unusable declaration says none, the project being held.
CREATE TABLE declaration_readings (
    n INTEGER PRIMARY KEY,
    project TEXT NOT NULL,
    at INTEGER NOT NULL,
    launch INTEGER NOT NULL REFERENCES launches (n),
    commit_id TEXT NOT NULL,
    digest TEXT REFERENCES declaration_texts (digest),
    unusable TEXT,
    observation INTEGER REFERENCES observations (number),
    CHECK (observation IS NULL OR unusable IS NOT NULL)
);

-- A merge the engine made of the work's branch: the commit the check before the merge judged (`checked`) and the commit
-- the merge landed on main (`commit_id`), both whole. Of a work that lands with others of its lot and is not the last
-- of them, `checked` is its own commit, which the host judged with that last one's commit, made on it (`lot_checks`),
-- and has no run of its own. Kept only where the two have the same tree, so that what the check found of the first holds of the second; a
-- merge whose trees differ, or cannot be read, has no row.
CREATE TABLE merges (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    checked TEXT NOT NULL,
    commit_id TEXT NOT NULL,
    PRIMARY KEY (work, at)
);

-- A merge request the engine sent to the host of the project's repository for the work's pull request (`pull`, its number
-- on the host), asking to merge the commit the check before the merge judged (`checked`, whole). It is kept before the
-- request is sent, and what came of it is in `merge_settled` once the engine knows for certain.
CREATE TABLE merge_sent (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    pull INTEGER NOT NULL,
    checked TEXT NOT NULL,
    PRIMARY KEY (work, at)
);

-- The engine learned for certain whether the merge request kept at `sent` in `merge_sent` landed on main: `landed` is 1
-- where the host answered that it merged, or a later read of the pull request found it merged, and 0 where the host
-- refused the request, or a later read found the pull request open or closed. A request with no row here is not known
-- to have landed or not.
CREATE TABLE merge_settled (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    sent INTEGER NOT NULL,
    landed INTEGER NOT NULL CHECK (landed IN (0, 1)),
    PRIMARY KEY (work, at),
    FOREIGN KEY (work, sent) REFERENCES merge_sent (work, at)
);

-- The engine gave the work a slot of its project (`holds` 1) or took it back (0), at this place of its records: the
-- latest row says whether the work holds one, and a work that has ended holds none. A work holds its slot from its first
-- round of an agent's cell that takes one until it ends, and gives it back only as its item is put on hold, leaves the
-- running scope or comes to wait for an item it depends on; given back, it is given a free slot again before any work
-- that has not begun. A work with no row, as every work kept before the engine gave slots so, held a slot only while
-- such a round of it was under way.
CREATE TABLE slot_holds (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    holds INTEGER NOT NULL CHECK (holds IN (0, 1)),
    PRIMARY KEY (work, at)
);

-- What a verdict on the lot a work was checked in came to, kept as the work's round of the check took its share of it:
-- the run of the check (`run`), the lot's works in order (`works`, their numbers joined by single spaces), the work's own
-- commit (`commit_id`, whole), the lot's last commit, which the host judged in full (`judged`, whole), how it came out
-- for the lot (`passed`; `held` where what failed fails on main as well; `failed` where a commit of the lot failed
-- first), the work whose commit was the first that failed (`red`, only where it came out `failed`), and how many
-- commits before the last were judged to find it (`steps`). A work checked alone is a lot of one. Where the works
-- before a lot's first failing one pass the whole check on the last of their commits, each of them keeps the row of that
-- verdict alone: `works` are those works, `judged` that commit and `outcome` `passed`.
CREATE TABLE lot_checks (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    run INTEGER NOT NULL,
    works TEXT NOT NULL,
    commit_id TEXT NOT NULL,
    judged TEXT NOT NULL,
    outcome TEXT NOT NULL CHECK (outcome IN ('passed', 'held', 'failed')),
    red INTEGER,
    steps INTEGER NOT NULL,
    PRIMARY KEY (work, at),
    CHECK ((outcome = 'failed') = (red IS NOT NULL)),
    FOREIGN KEY (work, run) REFERENCES started (work, run)
);

-- How long a round of a run, the first round being one, waited for the other works of the lot its work merges with, in
-- milliseconds: the history of the round's cell takes the round's time without it, as the round's limit did. A round
-- that waited for none has no row.
CREATE TABLE waited (
    work INTEGER NOT NULL,
    run INTEGER NOT NULL,
    round INTEGER NOT NULL,
    millis INTEGER NOT NULL,
    PRIMARY KEY (work, run, round),
    FOREIGN KEY (work, run) REFERENCES started (work, run)
);

-- The rows of a work in the order the store kept them, the order of their row numbers, so that the one kept last is
-- found as one row (`work::Keyed`).
CREATE INDEX waited_in_order ON waited (work);

-- Main could not be merged into the work's branch as the run started: main's head that did not merge (`main`, whole)
-- and the files in conflict (`files`, JSON). Kept once for each run.
CREATE TABLE main_conflicts (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    run INTEGER NOT NULL,
    main TEXT NOT NULL,
    files TEXT NOT NULL,
    PRIMARY KEY (work, at),
    UNIQUE (work, run)
);

-- A round of a line that changes only the project's tests began on this commit of the work's branch (`head`, whole),
-- which its carrier read and the engine kept before the round's program was started: what the round changed is counted
-- from it. An older row may hold the branch's head without the merges of main on top of it, or NULL where the branch
-- held no change of its own. A round kept before this was kept has none.
CREATE TABLE began_on (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    run INTEGER NOT NULL,
    round INTEGER NOT NULL,
    head TEXT,
    PRIMARY KEY (work, at),
    UNIQUE (work, run, round)
);

-- The engine is to put back the files the round of this number of the run changed outside the project's tests, which
-- is kept before the work's branch is touched: the commit the round began on, as `began_on` holds it (`began`, NULL
-- where that holds none), the commit that holds the agent's version of the files (`agents`, NULL where they could
-- not be looked for) and the files (`files`, JSON; none where they could not be looked for). What came of it is in
-- `restored`; the latest restore of a round with no row there is owed.
CREATE TABLE restores (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    run INTEGER NOT NULL,
    round INTEGER NOT NULL,
    began TEXT,
    agents TEXT,
    files TEXT NOT NULL, -- Hidden from agents.
    PRIMARY KEY (work, at)
);

-- What came of the restore kept at `of_at` in `restores` (`outcome`, JSON): the files were put back, a person changed
-- what the round left, or there was nothing to put back.
CREATE TABLE restored (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    of_at INTEGER NOT NULL,
    outcome TEXT NOT NULL,
    PRIMARY KEY (work, at),
    FOREIGN KEY (work, of_at) REFERENCES restores (work, at)
);

-- A call of `run_tests` whose tests the budget of the project's fast workflow kept from running to their end: the
-- engine refused it before anything ran, its tests known by the medians of their times in the project's earlier fast
-- runs to take longer than the budget, or the run stopped a test as the budget ran out and did not start those after
-- it. `budget` is the request's budget in whole seconds. Kept once for a call.
CREATE TABLE short_of_time (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    call INTEGER NOT NULL,
    budget INTEGER NOT NULL,
    PRIMARY KEY (work, at),
    FOREIGN KEY (work, call) REFERENCES halted (work, halt)
);

-- Each test, the `n`th the request named counting from none, that the budget of a call kept in `short_of_time` kept
-- from its end, by the name it was asked for by: `how` is `stopped` (the run stopped it as the budget ran out),
-- `not_started` (the run did not start it, the budget used up) or `refused` (the engine refused the request before
-- it ran); `millis` is how long a stopped test ran, or a refused test's median in the project's earlier fast runs,
-- and null where neither is known.
CREATE TABLE short_tests (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    n INTEGER NOT NULL,
    name TEXT NOT NULL,
    how TEXT NOT NULL CHECK (how IN ('stopped', 'not_started', 'refused')),
    millis INTEGER,
    PRIMARY KEY (work, at, n),
    FOREIGN KEY (work, at) REFERENCES short_of_time (work, at)
);

-- A thing that happened to the work was taken at `time`, by the launch of the engine `launch`, and its entries begin at
-- the place `place`. The launch that took an entry of any table of the work (a try, a round's beginning, what a round
-- spent, a merge) is that of the latest moment of the work with `place` at or before the entry's `at`; it is null in a
-- moment kept before launches were kept, which says only that it is not known. The settings the engine ran with when it
-- took the entry are those of that moment's `applied`, a row of `settings_applied`, or, where it is null (the engine
-- ran on the settings it began with), those of the launch. An agents' round runs on the settings in force as the loop
-- gave it, to its end, so what its carrier reports of it (a try, what it measured, what it spent, how it ended) is taken
-- in a moment whose `applied` is that application, even where a later one stands by then; what the engine decides after
-- the report, in the same step, is a moment of its own under the application then in force. A round the engine gave
-- again after it opened again was given by the new launch, and is read under that launch's settings.
CREATE TABLE moments (
    work INTEGER NOT NULL REFERENCES works (number),
    place INTEGER NOT NULL,
    time INTEGER NOT NULL,
    launch INTEGER REFERENCES launches (n),
    applied INTEGER REFERENCES settings_applied (n),
    PRIMARY KEY (work, place)
);

-- Who did a thing that a person did to the work, the thing being the one the moment that begins at `place` took: the
-- owner on the owner's page (`"Owner"`); a session, such as the overseer's or the assistant's, by the name it gave
-- itself (`{"Session":"overseer"}`); or the architect of a project, an agent the engine runs, with the work of the
-- project's root item and the run and the call of its round that asked for the thing
-- (`{"Architect":{"project":"wf-agents","work":3,"run":5,"call":9}}`); JSON. `why` is the reason given with a text
-- written to a block or with a letting on, which have none among the work's records; every other thing keeps its
-- reason in its own table. The entries a person made in the thing are theirs: a pause with `pauser` `Person`, a version
-- written by a `Person`, an answer, a remark, a letting go, a follow, a clear, a cancel, a reopen, an end as merged
-- outside the engine and a message of the talk. A thing the engine did has no row, and neither has one a person did
-- before who did it was kept, which says only that it is not known; a pause with `pauser` `Owner` was kept so, and
-- says only that a person paused it.
CREATE TABLE acted (
    work INTEGER NOT NULL REFERENCES works (number),
    place INTEGER NOT NULL,
    by TEXT NOT NULL,
    why TEXT,
    PRIMARY KEY (work, place)
);

-- Each question an agent asked that has an answer, one row for its latest answer: where to look for what was already
-- settled, by a word of what was asked (`asked LIKE '%word%'`). The engine's own questions are not among them.
CREATE VIEW answered_questions (
    project, -- The project of the item the question was asked in.
    item, -- The number of that item.
    title, -- Its title as it was added.
    question, -- The question's name.
    answered_by, -- Who answered, as `acted.by` says it; null where not known. A session may give the owner's answer.
    asked, -- The version that was answered, whole: what was asked, its options and the recommendation.
    answered, -- The answer: the option taken, and why where a reason was given.
    asked_again -- 1 where the question was asked anew after this answer and is still open, so it may not stand.
) AS
-- A version of a question or of an answer has its text in `contents` as the version at the next place. Each join is a
-- CROSS JOIN so that `contents` is read only by its index, for the questions agents asked: a text the engine asked can
-- be over the bound on a value, and a query that reads it fails.
WITH latest AS (SELECT work, question, max(at) AS at FROM answers GROUP BY work, question)
SELECT items.project, items.number, items.title, answers.question, acted.by, asked.content, reply.content,
    (SELECT n.at > questions.at AND n.withdrawn = 0 FROM questions AS n
     WHERE n.work = answers.work AND n.name = answers.question ORDER BY n.at DESC LIMIT 1)
FROM latest
CROSS JOIN answers ON answers.work = latest.work AND answers.at = latest.at
CROSS JOIN questions ON questions.work = answers.work AND questions.at = answers.version AND questions.engine = 0
CROSS JOIN works ON works.number = answers.work
CROSS JOIN items ON items.number = works.item
CROSS JOIN contents AS asked ON asked.work = answers.work AND asked.version = questions.at + 1
CROSS JOIN contents AS reply ON reply.work = answers.work AND reply.version = answers.at + 1
LEFT JOIN acted ON acted.work = answers.work AND acted.place = answers.at;

-- An observation: one a run kept as it finished, one an architect added, or one the engine added; numbered by the store
-- as it is kept, counting from one, as the installation's. Every one has its `text`. One a run kept is the `n`th text,
-- counting from one, of the `observations` of a return the run was taken on or sent back. As a run finishes, it
-- registers the first occurrence of each full text in the work, in round and report order. Each return is kept
-- whole. The row names that return's `work`, `run`, `round` and `n`, with its `text` for queries. Its cell and
-- when it was kept are in the work's records, the project it is of and the one that reported it are its work's item's,
-- and it has no `title`. One an architect added has no work, run, round or `n`; it has `project` (the project it is of:
-- whose architect sorts it, though any project's item may take it in), `reported_by` (the project that reported it),
-- `added_at` and, where it was given one, the `title` it was added with. One the engine added is shaped as an
-- architect's, and has in `engine_work` the work it
-- was added for, a work that had ended or whose records the engine could not read as it started, which had no pause to
-- say what happened to it, or the work whose merge made a step of a run slower, where its commit names one; it is null
-- for every other. One that says a step became slower, of a fast run or of a nightly run, is the engine's with a work or
-- with none, as `reported_slow_steps` names it: a commit that names no work leaves `engine_work` null, and the
-- observation is still the engine's. One that says a move of a checkout was left unfinished is shaped the same, with
-- no work, as `reported_unfinished_updates` names it, and so is one that says a checkout's local main stays behind, as
-- `reported_behind_checkouts` names it. The tags it was added with are in `observation_tagged`, each
-- change made to it since in `observation_changes`; the title it has now is the latest one given in them, or else its
-- `title`: `SELECT json_extract(change, '$.Titled') FROM observation_changes WHERE observation = ? AND
-- json_type(change, '$.Titled') = 'text' ORDER BY n DESC LIMIT 1`.
CREATE TABLE observations (
    number INTEGER PRIMARY KEY,
    work INTEGER,
    run INTEGER,
    round INTEGER,
    n INTEGER,
    text TEXT NOT NULL, -- What it says, for every observation.
    project TEXT,
    reported_by TEXT,
    added_at INTEGER,
    title TEXT, -- The title it was added with, none for a run's; a later title is in `observation_changes`.
    engine_work INTEGER REFERENCES works (number) CHECK (engine_work IS NULL OR work IS NULL),
    UNIQUE (work, run, round, n),
    FOREIGN KEY (work, run, round) REFERENCES back (work, run, round),
    CHECK (
        (work IS NOT NULL AND run IS NOT NULL AND round IS NOT NULL AND n IS NOT NULL
            AND project IS NULL AND reported_by IS NULL AND added_at IS NULL AND title IS NULL)
        OR (work IS NULL AND run IS NULL AND round IS NULL AND n IS NULL
            AND project IS NOT NULL AND reported_by IS NOT NULL AND added_at IS NOT NULL)
    )
);

-- The observations of a work's runs in the order of their numbers, so that the one numbered last is found as one row.
CREATE INDEX observations_of_work ON observations (work);

-- An observation carries a tag, which classifies it, as it is added.
CREATE TABLE observation_tagged (
    observation INTEGER NOT NULL REFERENCES observations (number),
    tag TEXT NOT NULL,
    PRIMARY KEY (observation, tag)
);

-- A change made to an observation since it was added, its nth counting from one, at this time (JSON), and why, as
-- whoever made it said: it was given a title, came to carry a tag or no longer carries one, was taken in by an item,
-- or was deleted. Changes made together have one time and one reason. What an observation is as it stands is what it
-- was added as, or kept as, with each of its changes made in turn: its latest title, its tags with each it came to
-- carry but those it no longer carries, the latest item that took it in, and whether it was deleted, which no change
-- follows.
CREATE TABLE observation_changes (
    observation INTEGER NOT NULL REFERENCES observations (number),
    n INTEGER NOT NULL,
    at INTEGER NOT NULL,
    change TEXT NOT NULL,
    why TEXT NOT NULL,
    PRIMARY KEY (observation, n)
);

-- The live observation keys for page reads, with the latest recorded title change and item that took it in.
-- Rebuilt from the observations and their changes. Hidden from agents.
CREATE TABLE current_observations (
    observation INTEGER PRIMARY KEY REFERENCES observations (number),
    title_change INTEGER,
    taken_in_by INTEGER REFERENCES items (number),
    FOREIGN KEY (observation, title_change) REFERENCES observation_changes (observation, n)
);

-- The tags a live observation carries, kept for selection by observation and for browsing by tag. Hidden from agents.
CREATE TABLE current_observation_tags (
    observation INTEGER NOT NULL REFERENCES current_observations (observation),
    tag TEXT NOT NULL,
    PRIMARY KEY (observation, tag)
);

CREATE INDEX current_observation_tags_by_tag ON current_observation_tags (tag, observation);

CREATE TRIGGER index_added_observation AFTER INSERT ON observations
BEGIN
    INSERT INTO current_observations (observation) VALUES (NEW.number);
END;

CREATE TRIGGER index_added_observation_tag AFTER INSERT ON observation_tagged
BEGIN
    INSERT INTO current_observation_tags (observation, tag) VALUES (NEW.observation, NEW.tag);
END;

CREATE TRIGGER index_observation_change AFTER INSERT ON observation_changes
BEGIN
    UPDATE current_observations SET title_change = NEW.n
    WHERE observation = NEW.observation AND json_type(NEW.change, '$.Titled') = 'text';

    UPDATE current_observations SET taken_in_by = json_extract(NEW.change, '$.TakenIn')
    WHERE observation = NEW.observation AND json_type(NEW.change, '$.TakenIn') = 'integer';

    INSERT INTO current_observation_tags (observation, tag)
    SELECT NEW.observation, json_extract(NEW.change, '$.Tagged')
    WHERE json_type(NEW.change, '$.Tagged') = 'text';

    DELETE FROM current_observation_tags
    WHERE observation = NEW.observation
      AND (NEW.change = '"Deleted"' OR tag = json_extract(NEW.change, '$.Untagged'));

    DELETE FROM current_observations
    WHERE observation = NEW.observation AND NEW.change = '"Deleted"';
END;


-- An item's nth message, from role `who` to `recipient` (Owner, Architect or Line:<name> of this work).
-- `at` is its time and `place` its place among the work's entries. Only a message between the same two roles
-- in reverse can answer it, through `after` (none, 0). The original pair retain their old numbers and places.
-- Hidden from agents: participants read their own item's conversation through its paged reader.
CREATE TABLE item_talk (
    item INTEGER NOT NULL REFERENCES items (number),
    n INTEGER NOT NULL,
    at INTEGER NOT NULL,
    who TEXT NOT NULL CHECK (who IN ('Owner', 'Architect') OR (substr(who,1,5) = 'Line:' AND length(trim(substr(who,6))) > 0)),
    after INTEGER NOT NULL,
    text TEXT NOT NULL,
    place INTEGER NOT NULL,
    recipient TEXT NOT NULL CHECK (recipient IN ('Owner', 'Architect') OR (substr(recipient,1,5) = 'Line:' AND length(trim(substr(recipient,6))) > 0)),
    -- A question a project architect posted to the owner in this message, as JSON. Text messages have NULL here.
    question TEXT CHECK (question IS NULL OR (who = 'Architect' AND recipient = 'Owner' AND text = '' AND after = 0)),
    CHECK (who != recipient),
    PRIMARY KEY (item, n),
    UNIQUE (item, place)
);

-- The furthest answer for an ordered pair, without reading the messages.
CREATE INDEX item_talk_read ON item_talk (item, who, recipient, after);
-- Count only the unanswered suffix sent to the selected role.
CREATE INDEX item_talk_sent ON item_talk (item, who, recipient, n, at);

-- The owner's selected option for the question and version in a message of the work's item. Hidden from agents.
CREATE TABLE item_talk_answers (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    message INTEGER NOT NULL CHECK (message > 0),
    version INTEGER NOT NULL CHECK (version > 0),
    option INTEGER NOT NULL CHECK (option > 0),
    PRIMARY KEY (work, at),
    UNIQUE (work, message, version)
);

-- The architect took back the question in this message of the work's item's talk before the owner chose, for this
-- reason: it counts for nothing and no option of it can be chosen. Hidden from agents.
CREATE TABLE item_talk_withdrawals (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    message INTEGER NOT NULL CHECK (message > 0),
    reason TEXT NOT NULL,
    PRIMARY KEY (work, at),
    UNIQUE (work, message)
);

-- A message between the overseer and the architect of a project, its nth counting from one within the project, said at
-- `at` by the side `who`: a request of the architect's (`Architect`), kept with the batch of the tool `act` that made
-- it, or the overseer's words to the architect (`Overseer`). `by` is who made it, JSON, as `acted` names a maker: the
-- architect of the project with its work, run and call, or the session that said the overseer's words. `after`, of the
-- overseer's words alone, is the latest message of the project the overseer had read when it said them: the requests
-- numbered `after` or lower are answered by them, and those numbered higher stay unanswered. The overseer is the
-- session outside the engine that does for the projects' architects what they cannot. The rows are only added to.
CREATE TABLE overseer_messages (
    project TEXT NOT NULL,
    n INTEGER NOT NULL,
    at INTEGER NOT NULL,
    who TEXT NOT NULL CHECK (who IN ('Architect', 'Overseer')),
    by TEXT NOT NULL,
    after INTEGER CHECK ((who = 'Overseer') = (after IS NOT NULL)),
    text TEXT NOT NULL,
    PRIMARY KEY (project, n)
);

-- How far the overseer had read each project's messages, the furthest of its words: which requests are unanswered is
-- worked out of it, by this index, without reading the messages, which grow for as long as the projects run.
CREATE INDEX overseer_messages_read ON overseer_messages (project, who, after);

-- A copy of the database was taken, under this name, at `taken`. `seq` is the order the copies were recorded in, which
-- a clock that jumped cannot change: the copies kept are the newest by it. The rows are only added, so the number of a
-- row is one more than the newest's. A copy belongs to no work.
CREATE TABLE backups (
    seq INTEGER PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    taken INTEGER NOT NULL
);

-- The copy of this name was uploaded off the machine, at `at`.
CREATE TABLE backup_uploads (
    name TEXT PRIMARY KEY REFERENCES backups (name),
    at INTEGER NOT NULL
);

-- A step of keeping a copy failed at `at`, for this reason: `step` says which (`snapshot`, `private`, `upload` or
-- `prune`), and `name` the copy it was about. `seq` is the order the failures were recorded in.
CREATE TABLE backup_failures (
    seq INTEGER PRIMARY KEY,
    at INTEGER NOT NULL,
    name TEXT NOT NULL,
    step TEXT NOT NULL,
    why TEXT NOT NULL -- Hidden from agents.
);

-- A step of keeping the copies ended at `at` with nothing failing, and so mended the failures up to the one numbered
-- `mended`, the newest recorded when it ended. A failure is mended by the order they were recorded in, not by the
-- time, which a clock that jumped makes wrong. It is kept only when there was a failure to mend.
CREATE TABLE backup_steps (
    mended INTEGER PRIMARY KEY REFERENCES backup_failures (seq),
    at INTEGER NOT NULL
);

-- What the engine measured of its own load over one stretch of about a minute, that ended at `time` (milliseconds since
-- the start of 1970, by the engine's loop). `span_ms` is how long the stretch was by a clock that does not jump, so
-- that a stretch that covers more than a minute (one whose processor could not be read is covered by the next) is
-- told from the rest; `cpu_ms` is the processor time the engine's own process used in it (the programs it runs are not
-- counted); `loop_busy_ms` is how long the engine's loop took what came to it in the stretch, and `loop_longest_ms` the
-- longest it took one thing. `requests`, `failures`, `aborted` and `total_ms` are the sums over every route of the same
-- columns of the sample's rows in `request_samples`, written with them in one transaction: a day's request figures are
-- read from them, and a read of eight weeks summing the rows of the routes took 191 ms where summing these took 25 ms.
-- A minute the engine did not run has no row: it is not recorded, and is not zero. `launch` is the launch of the engine
-- that measured it. It is the installation's, not a work's.
CREATE TABLE load_samples (
    time INTEGER PRIMARY KEY,
    launch INTEGER NOT NULL REFERENCES launches (n),
    span_ms INTEGER NOT NULL CHECK (span_ms > 0),
    cpu_ms INTEGER NOT NULL,
    loop_busy_ms INTEGER NOT NULL,
    loop_longest_ms INTEGER NOT NULL,
    requests INTEGER NOT NULL,
    failures INTEGER NOT NULL CHECK (failures <= requests),
    aborted INTEGER NOT NULL,
    total_ms INTEGER NOT NULL
);

-- A way into the owner's pages that the engine counts the requests of: the method and the route as its table gives it
-- (`/api/v1/works/{work}`, not the address asked for), once for each pair.
CREATE TABLE request_routes (
    id INTEGER PRIMARY KEY,
    method TEXT NOT NULL,
    route TEXT NOT NULL,
    UNIQUE (method, route)
);

-- What the pages asked of one route in the stretch of the sample at `time`: `requests` is how many were answered,
-- `failures` how many of those were answered with a fault of the engine's (5xx), `total_ms` how long they took in all
-- from the engine taking the request to giving the answer, and `max_ms` the longest of them. `aborted` is how many were
-- given up before an answer was given, as one whose handler failed or whose page closed the connection, and they
-- are in no other count. A route no one asked in the stretch has no row.
CREATE TABLE request_samples (
    time INTEGER NOT NULL REFERENCES load_samples (time),
    route INTEGER NOT NULL REFERENCES request_routes (id),
    requests INTEGER NOT NULL,
    failures INTEGER NOT NULL CHECK (failures <= requests),
    aborted INTEGER NOT NULL,
    total_ms INTEGER NOT NULL,
    max_ms INTEGER NOT NULL,
    PRIMARY KEY (time, route)
);

-- A kind of thing the engine's loop takes, once for each: what happened to a work, by the name of the event, with the
-- tool a result is of (`Done run_tests`) or the kind of run a record of the CI is of (`Timed Fast`); a read of the
-- works, by the name the compiler gave the function that read; and anything else by its own name.
CREATE TABLE loop_kinds (
    id INTEGER PRIMARY KEY,
    kind TEXT NOT NULL UNIQUE
);

-- What the engine's loop spent on one kind of thing in the stretch of the sample at `time`: `things` is how many it
-- took, `total_ms` how long they took in all and `max_ms` the longest of them. The row of a sample with the largest
-- `max_ms` is of the thing that took the loop longest in the stretch (`load_samples.loop_longest_ms`), and `total_ms`
-- over the sample's rows adds to `loop_busy_ms`, short of it by under a millisecond a row, as each is cut to whole
-- milliseconds. Which work a thing was of is found by the sample's time in `moments`. A kind the loop took nothing of
-- has no row. A sample kept before this table has none either: what its time went to is not recorded, and is not zero.
CREATE TABLE loop_samples (
    time INTEGER NOT NULL REFERENCES load_samples (time),
    kind INTEGER NOT NULL REFERENCES loop_kinds (id),
    things INTEGER NOT NULL CHECK (things > 0),
    total_ms INTEGER NOT NULL,
    max_ms INTEGER NOT NULL CHECK (max_ms <= total_ms),
    PRIMARY KEY (time, kind)
);

-- The startup checks that protect machines from measurements dispatched before the engine stopped, and their clearance.
CREATE TABLE measurement_recoveries (
    n INTEGER PRIMARY KEY,
    project TEXT NOT NULL,
    branch TEXT NOT NULL,
    workflow TEXT NOT NULL,
    machine TEXT NOT NULL,
    since INTEGER,
    work INTEGER NOT NULL,
    halt INTEGER NOT NULL,
    cleared INTEGER NOT NULL CHECK (cleared IN (0, 1))
);
CREATE INDEX measurement_recoveries_by_target ON measurement_recoveries (project, branch, workflow, machine, n);

-- A marked question's awaited event and the queueing of its notice, recorded in the architect's work.
-- The item, question version and remark identify the exact mark in the work of that item.
-- Hidden from agents.
CREATE TABLE wait_wakes (
    work INTEGER NOT NULL REFERENCES works (number),
    at INTEGER NOT NULL,
    item INTEGER NOT NULL REFERENCES items (number),
    version INTEGER NOT NULL,
    remark INTEGER NOT NULL,
    change TEXT NOT NULL,
    PRIMARY KEY (work, at)
);

-- The current notice is the latest event of a project. A withdrawal has no text.
-- Hidden from agents: the architect reads its own project through look.
CREATE TABLE project_notices (
    project TEXT NOT NULL,
    revision INTEGER NOT NULL CHECK (revision > 0),
    text TEXT,
    at INTEGER NOT NULL,
    actor TEXT NOT NULL,
    why TEXT NOT NULL,
    PRIMARY KEY (project, revision)
) WITHOUT ROWID;

-- Each machine shares the engine's sample clock. Keep its name once, even on pages before it first reported.
CREATE TABLE build_machines (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL UNIQUE
);

-- CPU and disk wait are hundredths of a percent, load is in hundredths and rates are bytes per second.
CREATE TABLE machine_samples (
    machine INTEGER NOT NULL REFERENCES build_machines (id),
    time INTEGER NOT NULL REFERENCES load_samples (time),
    cpu INTEGER NOT NULL,
    peak_cpu INTEGER NOT NULL CHECK (peak_cpu BETWEEN cpu AND 10000),
    load INTEGER NOT NULL,
    threads INTEGER NOT NULL CHECK (threads > 0),
    used INTEGER NOT NULL,
    total INTEGER NOT NULL CHECK (total > 0),
    stalled INTEGER NOT NULL CHECK (stalled IN (0, 1)),
    wait INTEGER NOT NULL,
    peak_wait INTEGER NOT NULL CHECK (peak_wait BETWEEN wait AND 10000),
    read_rate INTEGER NOT NULL,
    write_rate INTEGER NOT NULL,
    free INTEGER NOT NULL,
    readings INTEGER NOT NULL CHECK (readings > 0),
    PRIMARY KEY (machine, time)
) WITHOUT ROWID;
