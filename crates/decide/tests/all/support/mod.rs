//! A work in memory, for the tests of the walk. It keeps the records as an engine would, only adding to them, and
//! takes from each decision exactly what the decision gives: why a run starts and what it starts from. The tests of
//! the crate `reading` keep their works with it too.

use std::collections::BTreeMap;

use decide::{
    Abandoned, Abandoning, Answered, BlockId, Cause, Cell, CellId, Decision, Done, Finished, Flow, Gathered, HaltId,
    Halted, Hurried, LetGo, Maker, MergeSent, MergeSettled, OutsideMerge, Outsider, Outsiders, Pause, Pauser, PutIn,
    Questioned, Records, Returned, Round, RunId, Seq, Started, Test, TestKind, TestName, Waited, Who, Write, Written,
    decide,
};

/// The owner's word of this name: a named test of the choice of the same name, which people write, that holds unless
/// the choice is no. A person writing the choice as no or yes makes it fail or hold.
pub fn word(name: &str) -> Test {
    Test {
        kind: TestKind::None,
        reads: vec![name.into()],
        is: Some("no".to_string()),
        answer: None,
    }
}

/// The merge's word, [`GATE`]: a named test of the choice of the same name that holds only once a person wrote it as
/// yes.
pub fn gate_word() -> Test {
    Test {
        kind: TestKind::All,
        reads: vec![GATE.into()],
        is: Some("yes".to_string()),
        answer: None,
    }
}

/// The name of the merge's precondition, and of the choice it reads.
pub const GATE: &str = "the merge may go";

/// The named tests for these cells: those given, and for each other test a cell names, the owner's word of that name
/// ([`word`]).
fn tests_for(cells: &[Cell], given: &BTreeMap<TestName, Test>) -> BTreeMap<TestName, Test> {
    let mut tests = given.clone();
    for c in cells {
        for t in c.tests() {
            tests.entry(t.clone()).or_insert_with(|| word(t.as_str()));
        }
    }
    tests
}

/// The flow of these cells, with these named tests and the owner's word for each other test a cell names, and these
/// writers of blocks besides the cells: people write each other block a named test reads, and the owner's words. Where
/// `ends_at_last` says so, its last cell ends the work, as the merge, the conclusion and the delivery end the works of
/// the engine's flows; else no cell ends it but those the cells say do.
fn flow_of(
    mut cells: Vec<Cell>,
    ends_at_last: bool,
    tests: &BTreeMap<TestName, Test>,
    words: &[BlockId],
    declared: &BTreeMap<BlockId, Outsiders>,
) -> Flow {
    if ends_at_last && let Some(last) = cells.last_mut() {
        last.ends = true;
    }
    let tests = tests_for(&cells, tests);
    let mut outsiders = declared.clone();
    for block in tests.values().flat_map(|t| &t.reads) {
        if !declared.contains_key(block) {
            outsiders.entry(block.clone()).or_default().people = true;
        }
    }
    for block in words {
        let o = outsiders.entry(block.clone()).or_default();
        o.people = true;
        o.words = true;
    }
    Flow::new(cells, tests, outsiders).expect("the cells make a flow")
}

/// What a run writes of a block: a change that matters to the cells that read it, one that does not, a value a
/// condition reads (which matters), or a version that holds nothing (which matters only over a version that holds
/// something, of a block that replaces its versions).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Says {
    Matters,
    DoesNotMatter,
    Value(&'static str),
    Nothing,
}

#[derive(Clone)]
pub struct World {
    pub flow: Flow,
    pub records: Records,
    /// The named tests given beside those of the owner's word, which [`World::install`] keeps.
    tests: BTreeMap<TestName, Test>,
    /// The blocks that are the owner's words, which [`World::install`] keeps.
    words: Vec<BlockId>,
    /// Who besides the cells writes these blocks, which [`World::install`] keeps. Every other block a named test reads
    /// people write, as the owner's word.
    outsiders: BTreeMap<BlockId, Outsiders>,
    /// No cell ends the work ([`World::unending`]), which [`World::install`] keeps; else its last cell ends it.
    unending: bool,
    seq: u64,
    ids: u64,
}

/// The merge a work rests at when nothing else is to be done: it waits for the owner's word, [`gate_word`], which is
/// also what runs it.
pub fn gate() -> Cell {
    let mut merge = Cell::new("merge");
    merge.runs_on = vec![GATE.into()];
    merge.requires = vec![GATE.into()];
    merge
}

/// The owner's word at the merge, as the walk reports waiting for it.
pub fn merge_word() -> Waited {
    Waited::Precondition {
        on: GATE.into(),
        by: vec![Maker::Owner],
    }
}

/// What a work whose last cell is [`gate`] decides when nothing else is to be done: it waits for the owner's word.
pub fn resting() -> Decision {
    Decision::Wait {
        at: "merge".into(),
        on: vec![merge_word()],
    }
}

/// A cell that these blocks run and that may write those.
pub fn cell(id: &str, runs_on: &[&str], outputs: &[&str]) -> Cell {
    let mut c = Cell::new(id);
    c.runs_on = runs_on.iter().map(|b| (*b).into()).collect();
    c.outputs = outputs.iter().map(|b| (*b).into()).collect();
    c
}

impl World {
    /// A work on these cells, each test a cell names being the owner's word of that name ([`word`]), and the merge's
    /// word [`gate_word`].
    pub fn new(cells: Vec<Cell>) -> Self {
        Self::with_tests(cells, BTreeMap::new())
    }

    /// A work on these cells with these named tests, and the owner's word for each other test a cell names.
    pub fn with_tests(cells: Vec<Cell>, tests: BTreeMap<TestName, Test>) -> Self {
        let mut tests = tests;
        tests.entry(GATE.into()).or_insert_with(gate_word);
        let flow = flow_of(cells, true, &tests, &[], &BTreeMap::new());
        Self {
            flow,
            records: Records::default(),
            tests,
            words: Vec::new(),
            outsiders: BTreeMap::new(),
            unending: false,
            seq: 0,
            ids: 0,
        }
    }

    /// A work whose last cell is a merge that waits for the owner: when nothing else is to be done the work rests
    /// there, and the test can go on changing things.
    pub fn with_gate(mut cells: Vec<Cell>) -> Self {
        cells.push(gate());
        Self::new(cells)
    }

    /// A work on these cells none of which ends it, as the work of a project's root, which goes on for good: its last
    /// cell is run again by what is new to it.
    pub fn unending(cells: Vec<Cell>) -> Self {
        let mut w = Self::new(cells.clone());
        w.unending = true;
        w.install(cells);
        w
    }

    /// Installs a changed flow over the same records, with the same named tests, words and writers of blocks, its last
    /// cell ending the work unless the work is one no cell ends.
    pub fn install(&mut self, cells: Vec<Cell>) {
        self.flow = flow_of(cells, !self.unending, &self.tests, &self.words, &self.outsiders);
    }

    /// Makes these blocks the owner's words to the cells that read them, which a paused work still answers.
    pub fn words(&mut self, blocks: &[&str]) {
        self.words = blocks.iter().map(|b| (*b).into()).collect();
        self.install(self.flow.cells().to_vec());
    }

    /// Makes this source outside the work the writer of the block, in place of people: as the items a work depends on
    /// write whether they merged.
    pub fn written_outside(&mut self, block: &str, source: &str) {
        let outsiders = Outsiders {
            outside: Some(source.to_string()),
            ..Outsiders::default()
        };
        self.outsiders.insert(block.into(), outsiders);
        self.install(self.flow.cells().to_vec());
    }

    /// Makes this source outside the work the writer of the block, each new version of which stops a round under way of
    /// an act of the engine's at a cell it is new to or after one: as the list of the works checked and merged together.
    pub fn listing(&mut self, block: &str, source: &str) {
        let outsiders = Outsiders {
            outside: Some(source.to_string()),
            stops_acts: true,
            ..Outsiders::default()
        };
        self.outsiders.insert(block.into(), outsiders);
        self.install(self.flow.cells().to_vec());
    }

    /// Makes the block the content of the work's branch: a source outside the work writes it, and a cell's run hands in
    /// what it changed there.
    pub fn branch_content(&mut self, block: &str) {
        let outsiders = Outsiders {
            people: true,
            outside: Some("head".to_string()),
            content: true,
            ..Outsiders::default()
        };
        self.outsiders.insert(block.into(), outsiders);
        self.install(self.flow.cells().to_vec());
    }

    /// Makes this source outside the work the writer of the block, each new version of which stops a lot's check that
    /// has no verdict yet, and no other act: as a message to a line of the work.
    pub fn stopping_lot_checks(&mut self, block: &str, source: &str) {
        let outsiders = Outsiders {
            outside: Some(source.to_string()),
            stops_lot_check: true,
            ..Outsiders::default()
        };
        self.outsiders.insert(block.into(), outsiders);
        self.install(self.flow.cells().to_vec());
    }

    /// Makes this source outside the work the writer of the block, a value of which other than its default holds back
    /// the work's rounds: as the item's standing in the running scope and on hold does.
    pub fn holding_rounds(&mut self, block: &str, source: &str) {
        let outsiders = Outsiders {
            outside: Some(source.to_string()),
            holds_rounds: true,
            ..Outsiders::default()
        };
        self.outsiders.insert(block.into(), outsiders);
        self.install(self.flow.cells().to_vec());
    }

    /// Makes this source outside the work the writer of the block, what it writes changing only as the owner acts, as
    /// the record of the questions changes only as the owner answers them.
    pub fn written_outside_by_owner(&mut self, block: &str, source: &str) {
        let outsiders = Outsiders {
            outside: Some(source.to_string()),
            by_owner: true,
            ..Outsiders::default()
        };
        self.outsiders.insert(block.into(), outsiders);
        self.install(self.flow.cells().to_vec());
    }

    /// Makes the block the owner turning to the cells it runs: written from outside by the source of the owner's
    /// words, each new version tells a round under way of a later cell to hand in what it has.
    pub fn turning(&mut self, block: &str) {
        let outsiders = Outsiders {
            outside: Some("words".to_string()),
            interrupts: true,
            words: true,
            ..Outsiders::default()
        };
        self.outsiders.insert(block.into(), outsiders);
        self.install(self.flow.cells().to_vec());
    }

    /// Makes the block a dialogue the owner and a cell add to: the owner's words to a cell, each version an entry added
    /// beside those before it, which replaces none.
    pub fn dialogue(&mut self, block: &str) {
        let outsiders = Outsiders {
            outside: Some("words".to_string()),
            interrupts: true,
            words: true,
            entries: true,
            ..Outsiders::default()
        };
        self.outsiders.insert(block.into(), outsiders);
        self.install(self.flow.cells().to_vec());
    }

    /// Makes the block the owner's answers to the questions of the cells it runs: written from outside by the source
    /// of the answers, the owner turning to the cells it runs as the owner's words do.
    pub fn answering(&mut self, block: &str) {
        let outsiders = Outsiders {
            outside: Some("answer".to_string()),
            interrupts: true,
            ..Outsiders::default()
        };
        self.outsiders.insert(block.into(), outsiders);
        self.install(self.flow.cells().to_vec());
    }

    /// Makes the cells that have the block among their outputs its only writers: people write it no longer.
    pub fn written_by_cells(&mut self, block: &str) {
        self.outsiders.insert(block.into(), Outsiders::default());
        self.install(self.flow.cells().to_vec());
    }

    pub fn tick(&mut self) -> Seq {
        self.seq += 1;
        Seq(self.seq)
    }

    /// A name for a new run or call, none given before.
    pub fn id(&mut self) -> u64 {
        self.ids += 1;
        self.ids
    }

    pub fn decide(&self) -> Decision {
        decide(&self.flow, &self.records)
    }

    /// The owner gives the word of this name ([`word`], [`gate_word`]) as yes or, `false`, as no: a person writes its
    /// choice.
    pub fn says(&mut self, word: &str, yes: bool) -> Seq {
        self.person_sets(word, if yes { "yes" } else { "no" })
    }

    /// Starts the cell, which the walk must have said to run, with exactly what the decision gives, and begins its
    /// first round.
    pub fn start(&mut self, cell: &str) -> RunId {
        let Decision::Run {
            cell: next,
            because,
            basis,
        } = self.decide()
        else {
            panic!("the walk does not run {cell}: {:?}", self.decide())
        };
        assert_eq!(next.as_str(), cell, "the walk runs another cell");
        let run = RunId(self.id());
        let at = self.tick();
        self.records.push_started(Started {
            run,
            cell: next,
            at,
            because,
            basis,
        });
        let at = self.tick();
        self.records.push_rounds(Round { run, at });
        run
    }

    /// The run of the cell that has started and neither finished nor been abandoned.
    pub fn open(&self, cell: &str) -> RunId {
        let id: CellId = cell.into();
        let r = &self.records;
        (r.started.iter().rev())
            .find(|s| {
                s.cell == id
                    && !r.finished.iter().any(|f| f.run == s.run)
                    && !r.abandoned.iter().any(|a| a.run == s.run)
            })
            .expect("the cell has a run that neither finished nor was abandoned")
            .run
    }

    fn under_way(&self, run: RunId) -> bool {
        let began = self.records.rounds.iter().filter(|r| r.run == run).count();
        let ended = self.records.returned.iter().filter(|r| r.run == run).count();
        began > ended
    }

    /// The round of the cell's run that is under way ends, the run neither finishing nor resting at a call: the walk
    /// will say to go on with it.
    pub fn returns(&mut self, cell: &str) {
        let run = self.open(cell);
        assert!(self.under_way(run), "no round of {cell} is under way");
        let at = self.tick();
        self.records.push_returned(Returned {
            run,
            at,
            ended: decide::Ending::CameBack,
            calls_line: None,
            failed: None,
        });
    }

    /// The history gave the line, as the latest round that ended did: the walk reads it of the cell's latest run.
    pub fn gives_line(&mut self, allowed: u32, whole_flow: bool) {
        self.records.change_in_place(|r| {
            let latest = r.returned.last_mut().expect("a round ended");
            latest.calls_line = Some(decide::CallsLine {
                allowed,
                samples: 30,
                whole_flow,
            });
        });
    }

    /// The round under way of the cell's run ends, and its run rests at a call: one the engine makes (`None`), as a
    /// wait before a round that failed in passing is tried again, or one for this person, as the owner's word at a
    /// limit.
    pub fn calls(&mut self, cell: &str, on: Option<Who>) -> HaltId {
        self.returns(cell);
        let run = self.open(cell);
        let call = HaltId(self.id());
        let at = self.tick();
        self.records.push_halted(Halted {
            halt: call,
            run,
            on,
            at,
        });
        call
    }

    /// The call has its result.
    pub fn done(&mut self, call: HaltId) {
        let at = self.tick();
        self.records.push_done(Done { halt: call, at });
    }

    /// Begins the next round of the cell's run, which the walk must have said to go on with.
    pub fn go_on(&mut self, cell: &str) {
        let Decision::GoOn { cell: next, run } = self.decide() else {
            panic!("the walk does not go on with {cell}: {:?}", self.decide())
        };
        assert_eq!(next.as_str(), cell, "the walk goes on with another cell");
        let at = self.tick();
        self.records.push_rounds(Round { run, at });
    }

    /// What ran the round of the cell's open run, which its return may name as dealt with: each block new to the cell
    /// as the run started, then each put in to it since.
    pub fn ran_by(&self, cell: &str) -> Vec<String> {
        let run = self.open(cell);
        let started = (self.records.started.iter())
            .find(|s| s.run == run)
            .expect("the run started");
        let mut ran: Vec<String> = (started.because.iter())
            .filter_map(|c| match c {
                Cause::Changed { block, .. } => Some(block.0.clone()),
                _ => None,
            })
            .collect();
        for p in self.records.put_in.iter().filter(|p| p.run == run) {
            if !ran.contains(&p.block.0) {
                ran.push(p.block.0.clone());
            }
        }
        ran
    }

    /// The cell's run, whose round under way ends here, finishes with these writes, its return having dealt with
    /// everything that ran its round; the place of the entry names the versions it wrote.
    pub fn finish(&mut self, cell: &str, writes: &[(&str, Says)]) -> Seq {
        let ran = self.ran_by(cell);
        let ran: Vec<&str> = ran.iter().map(String::as_str).collect();
        self.finish_dealing(cell, &ran, writes)
    }

    /// The cell's run, whose round under way ends here, finishes with these writes, its return having dealt with
    /// these; the place of the entry names the versions it wrote.
    pub fn finish_dealing(&mut self, cell: &str, dealt_with: &[&str], writes: &[(&str, Says)]) -> Seq {
        let run = self.open(cell);
        if self.under_way(run) {
            let at = self.tick();
            self.records.push_returned(Returned {
                run,
                at,
                ended: decide::Ending::CameBack,
                calls_line: None,
                failed: None,
            });
        }
        let at = self.tick();
        let writes = (writes.iter())
            .map(|(block, says)| Write {
                block: (*block).into(),
                meaning_unchanged: *says == Says::DoesNotMatter,
                empty: *says == Says::Nothing,
                value: match says {
                    Says::Value(v) => Some((*v).to_string()),
                    _ => None,
                },
            })
            .collect();
        self.records.push_finished(Finished {
            run,
            at,
            writes,
            dealt_with: Some(dealt_with.iter().map(|b| (*b).into()).collect()),
            waits_for: None,
            waits_for_questions: None,
        });
        at
    }

    /// The round under way of the cell's run ends with a return that asks for a call, for this person or one the
    /// engine makes (`None`): the call is made as the return is taken, and the run finishes, having dealt with
    /// nothing. The cell is entered again once the call has its result.
    pub fn asks(&mut self, cell: &str, on: Option<Who>) -> HaltId {
        self.asks_dealing(cell, &[], on)
    }

    /// As `asks`, the run having dealt with these blocks of what ran it, with the return that asks for the call.
    pub fn asks_dealing(&mut self, cell: &str, dealt_with: &[&str], on: Option<Who>) -> HaltId {
        let run = self.open(cell);
        self.returns(cell);
        let call = HaltId(self.id());
        let at = self.tick();
        self.records.push_halted(Halted {
            halt: call,
            run,
            on,
            at,
        });
        self.finish_dealing(cell, dealt_with, &[]);
        call
    }

    /// The cell's run asks for a call of the engine's as `asks` does, and the return asked a request new to the cell's
    /// row of calls, as the engine's evidence says ([`decide::records::CallEvidence::NewRequests`]).
    pub fn asks_anew(&mut self, cell: &str) -> HaltId {
        let run = self.open(cell);
        self.returns(cell);
        let call = HaltId(self.id());
        let at = self.tick();
        self.records.push_halted(Halted {
            halt: call,
            run,
            on: None,
            at,
        });
        let at = self.tick();
        self.records.push_call_progress(decide::records::CallProgress {
            at,
            evidence: decide::records::CallEvidence::NewRequests { run, halts: vec![call] },
        });
        self.finish_dealing(cell, &[], &[]);
        call
    }

    /// Starts and finishes the cell, what it wrote waiting for a new version of this block, which a source outside the
    /// work writes, as the engine's own check says where what fails also fails on main.
    pub fn run_waiting_for(&mut self, cell: &str, writes: &[(&str, Says)], block: &str) -> Seq {
        let at = self.run(cell, writes);
        self.records.change_in_place(|r| {
            let finished = (r.finished.iter_mut()).find(|f| f.at == at);
            finished.expect("the run finished").waits_for = Some(block.into());
        });
        at
    }

    /// Starts and finishes the cell; the place of its finish names the versions it wrote.
    pub fn run(&mut self, cell: &str, writes: &[(&str, Says)]) -> Seq {
        self.start(cell);
        self.finish(cell, writes)
    }

    /// Abandons the run the walk says to abandon, and says why; any other decision is a fault of the test.
    pub fn abandon(&mut self) -> Abandoning {
        let Decision::Abandon { run, because, .. } = self.decide() else {
            panic!("nothing to abandon: {:?}", self.decide())
        };
        let at = self.tick();
        self.records.push_abandoned(Abandoned {
            run,
            at,
            guarded: false,
            why: None,
        });
        because
    }

    /// Takes the hurry the walk decides on, as the engine does: records that the round under way is told to hand in
    /// what it has, and says the cell the owner turned to; any other decision is a fault of the test.
    pub fn hurry(&mut self) -> CellId {
        let Decision::Hurry {
            run,
            turned_to,
            block,
            version,
            ..
        } = self.decide()
        else {
            panic!("nothing to hurry: {:?}", self.decide())
        };
        let at = self.tick();
        self.records.push_hurried(Hurried {
            run,
            block,
            version,
            at,
        });
        turned_to
    }

    /// The round under way of the cell's run was given the telling to hand in what it has, which was for this version
    /// of this block: it is put in to the round.
    pub fn given_the_hurry(&mut self, cell: &str, block: &str, version: Seq) {
        self.put_in(cell, block, version);
    }

    /// A version of the block, written after the cell's run started, is put in to the round under way of the run, as
    /// the engine does for a version that comes in while a round is under way.
    pub fn put_in(&mut self, cell: &str, block: &str, version: Seq) {
        let run = self.open(cell);
        let at = self.tick();
        self.records.push_put_in(PutIn {
            adopted_main: false,
            run,
            block: block.into(),
            version,
            at,
        });
    }

    /// The round of the run, abandoned with its round under way, ends as it was stopped: nothing it returned is taken.
    pub fn stopped(&mut self, run: RunId) {
        let at = self.tick();
        self.records.push_returned(Returned {
            run,
            at,
            ended: decide::Ending::CameBack,
            calls_line: None,
            failed: None,
        });
    }

    /// A person writes the block; the place of the entry names the version.
    pub fn person_writes(&mut self, block: &str) -> Seq {
        self.outsider_writes(block, Outsider::Person, None)
    }

    /// A person sets the block to a value a condition reads.
    pub fn person_sets(&mut self, block: &str, value: &str) -> Seq {
        self.outsider_writes(block, Outsider::Person, Some(value.to_string()))
    }

    /// Something outside the work sets the block to a value a condition reads.
    pub fn outside_sets(&mut self, block: &str, value: &str) -> Seq {
        self.outsider_writes(block, Outsider::Outside, Some(value.to_string()))
    }

    /// Something outside the work writes the block.
    pub fn outside_writes(&mut self, block: &str) -> Seq {
        self.outsider_writes(block, Outsider::Outside, None)
    }

    /// Makes the cell take the block as a queue of which a run is told at most so many entries.
    pub fn told_at_most(&mut self, cell: &str, block: &str, most: u32) {
        let mut cells = self.flow.cells().to_vec();
        let taking = (cells.iter_mut())
            .find(|c| c.id.as_str() == cell)
            .expect("a cell of the flow");
        let most = std::num::NonZeroU32::new(most).expect("at least one");
        taking.told_at_most.insert(block.into(), most);
        let line_inputs = [BlockId::from(block)];
        self.install(cells);
        self.flow = self.flow.clone().with_line_inputs(line_inputs);
    }

    /// The architect sends the line a message: written from outside into the line's queue, with both roles of the
    /// exchange, as every message of another agent is.
    pub fn architect_says(&mut self, block: &str) -> Seq {
        self.agent_says(block, "architect")
    }

    /// The same from this sender.
    pub fn agent_says(&mut self, block: &str, sender: &str) -> Seq {
        let at = self.tick();
        self.records.push_written(Written {
            block: block.into(),
            by: Outsider::Outside,
            matters: true,
            value: None,
            said_to: None,
            exchange: Some(decide::Exchange {
                sender: sender.into(),
                recipient: "main".into(),
            }),
            empty: false,
            at,
        });
        at
    }

    /// A person writes prose into the block, and the entry says the change does not matter.
    pub fn person_writes_not_mattering(&mut self, block: &str) -> Seq {
        let at = self.tick();
        self.records.push_written(Written {
            block: block.into(),
            by: Outsider::Person,
            matters: false,
            value: None,
            said_to: None,
            exchange: None,
            empty: false,
            at,
        });
        at
    }

    /// Something outside the work writes the block, and the owner says the change does not matter to the works under
    /// way: a changed specification of a cell, for one.
    pub fn outside_writes_not_mattering(&mut self, block: &str) -> Seq {
        let at = self.tick();
        self.records.push_written(Written {
            block: block.into(),
            by: Outsider::Outside,
            matters: false,
            value: None,
            said_to: None,
            exchange: None,
            empty: false,
            at,
        });
        at
    }

    fn outsider_writes(&mut self, block: &str, by: Outsider, value: Option<String>) -> Seq {
        let at = self.tick();
        self.records.push_written(Written {
            block: block.into(),
            by,
            matters: true,
            value,
            said_to: None,
            exchange: None,
            empty: false,
            at,
        });
        at
    }

    /// A person writes the block and leaves its value as it was: a confirmation of what was recommended, for one.
    pub fn person_confirms(&mut self, block: &str, value: &str) -> Seq {
        let at = self.tick();
        self.records.push_written(Written {
            block: block.into(),
            by: Outsider::Person,
            matters: false,
            value: Some(value.to_string()),
            said_to: None,
            exchange: None,
            empty: false,
            at,
        });
        at
    }

    /// The owner lets the cell go on after it reached its limit.
    pub fn let_go(&mut self, cell: &str) {
        let at = self.tick();
        self.records.push_let_go(LetGo { cell: cell.into(), at });
    }

    /// The engine finds the cell's gathering long enough.
    pub fn gathered(&mut self, cell: &str) -> Seq {
        let at = self.tick();
        self.records.push_gathered(Gathered { cell: cell.into(), at });
        at
    }

    /// The engine pauses the work, giving no reason: the work's own pause, the one pause that holds a work since the
    /// running scope and the holds took the place of a person's.
    pub fn pause(&mut self) {
        let at = self.tick();
        self.records.push_pauses(Pause {
            paused: true,
            at,
            by: Pauser::Engine,
            why: None,
            waits_for: Vec::new(),
            batch: None,
            waits_on_owner: false,
        });
    }

    /// The owner paused the work with every work going on, as one press of Pause all did in this batch before the running
    /// scope took its place: what happened, which holds nothing.
    pub fn pause_in_batch(&mut self, batch: u64) {
        let at = self.tick();
        self.records.push_pauses(Pause {
            paused: true,
            at,
            by: Pauser::Person,
            why: None,
            waits_for: Vec::new(),
            batch: Some(batch),
            waits_on_owner: false,
        });
    }

    /// The engine pauses the work with every work going on as it starts, in this batch.
    pub fn engine_pauses_in_batch(&mut self, why: &str, batch: u64) {
        let at = self.tick();
        self.records.push_pauses(Pause {
            paused: true,
            at,
            by: Pauser::Engine,
            why: Some(why.to_string()),
            waits_for: Vec::new(),
            batch: Some(batch),
            waits_on_owner: false,
        });
    }

    /// The engine pauses the work, for this reason: as when a round failed, or the work spent more than it may.
    pub fn engine_pauses(&mut self, why: &str) {
        let at = self.tick();
        self.records.push_pauses(Pause {
            paused: true,
            at,
            by: Pauser::Engine,
            why: Some(why.to_string()),
            waits_for: Vec::new(),
            batch: None,
            waits_on_owner: false,
        });
    }

    /// The round under way of the cell's run fails: it ends with nothing come back, and the engine pauses the work
    /// with the reason in the same step, as the engine's loop does. To the walk the run is then at rest.
    pub fn fails(&mut self, cell: &str, why: &str) {
        self.returns(cell);
        self.engine_pauses(why);
    }

    /// The owner lets the work on again.
    pub fn resume(&mut self) {
        let at = self.tick();
        self.records.push_pauses(Pause {
            paused: false,
            at,
            by: Pauser::Person,
            why: None,
            waits_for: Vec::new(),
            batch: None,
            waits_on_owner: false,
        });
    }

    pub fn cancel(&mut self) {
        let at = self.tick();
        self.records.push_cancels(at);
    }

    /// The engine sends a request to merge the work's pull request, keeping it first: the place names the request.
    pub fn merge_is_sent(&mut self, pull: u64) -> Seq {
        let at = self.tick();
        self.records.push_merge_sent(MergeSent {
            at,
            pull,
            checked: "c0ffee".to_string(),
        });
        at
    }

    /// The engine learns for certain whether the request kept at `sent` landed.
    pub fn merge_is_settled(&mut self, sent: Seq, landed: bool) -> Seq {
        let at = self.tick();
        self.records.push_merge_settled(MergeSettled { at, sent, landed });
        at
    }

    /// A person ends the work's item as merged by this pull request, which was merged outside the engine.
    pub fn merge_outside(&mut self, pull: u64) {
        let at = self.tick();
        self.records.push_outside_merges(OutsideMerge { at, pull, why: None });
    }

    /// The cell's latest run asks the owner the question of this name, which its cell waits for or not: a version of
    /// it, named by the place given.
    pub fn questions(&mut self, cell: &str, name: &str, waits: bool) -> Seq {
        self.question(cell, name, waits, false)
    }

    /// The cell's latest run withdraws the question of this name: a version of it, named by the place given.
    pub fn withdraws(&mut self, cell: &str, name: &str) -> Seq {
        self.question(cell, name, false, true)
    }

    /// The engine asks the owner the question of this name with the latest round of the run of `round_of`, as a question
    /// of `cell`, which it waits for or not: a version of it, named by the place given.
    pub fn engine_asks(&mut self, round_of: &str, cell: &str, name: &str, waits: bool) -> Seq {
        self.question_of(round_of, cell, name, waits, false, true)
    }

    fn question(&mut self, cell: &str, name: &str, waits: bool, withdrawn: bool) -> Seq {
        self.question_of(cell, cell, name, waits, withdrawn, false)
    }

    fn question_of(
        &mut self,
        round_of: &str,
        cell: &str,
        name: &str,
        waits: bool,
        withdrawn: bool,
        engine: bool,
    ) -> Seq {
        let own: CellId = round_of.into();
        let run = (self.records.started.iter().rev())
            .find(|s| s.cell == own)
            .expect("the cell has run")
            .run;
        let at = self.tick();
        self.records.push_questions(Questioned {
            name: name.to_string(),
            cell: cell.into(),
            run,
            engine,
            waits,
            withdrawn,
            at,
        });
        at
    }

    /// The owner answers this version of the question, taking this option.
    pub fn answers(&mut self, name: &str, version: Seq, option: u64) -> Seq {
        let at = self.tick();
        self.records.push_answers(Answered {
            question: name.to_string(),
            version,
            option,
            why: None,
            at,
        });
        at
    }
}
