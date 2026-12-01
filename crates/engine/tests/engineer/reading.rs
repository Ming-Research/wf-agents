//! The histories' own reading of a work's records as they were at a place, written from the design tree and not from
//! the walk: the versions of each block with their meaning, the current value of each, whether a cell's condition
//! holds, each cell's record, and what is new to it. The properties are judged by this reading, never by what the
//! deciding code works out, so that a fault of the walk's reading is not repeated in the judging.

use std::collections::BTreeMap;

use decide::{
    BlockId, CellId, Condition, Finished, Flow, Outsider, PutIn, Records, RunId, Seq, Started, TestKind, TestName,
};

/// Who wrote a version of a block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Writer {
    Person,
    Outside,
    /// A run, as it finished.
    Run(RunId),
}

/// A version of a block: one write of it.
#[derive(Clone, Debug)]
pub struct Version {
    /// The place of the entry that wrote it, which names it.
    pub at: Seq,
    pub by: Writer,
    /// The version at which what the block says last changed: this one, or an earlier one; none where the block has
    /// said nothing yet, as of a first version handed in as changing nothing.
    pub meaning: Option<Seq>,
    pub value: Option<String>,
    /// Whether it holds nothing.
    pub empty: bool,
}

impl Version {
    /// Whether this write changed what the block says.
    pub fn changed_meaning(&self) -> bool {
        self.meaning == Some(self.at)
    }
}

pub struct Reading<'a> {
    flow: &'a Flow,
    /// Every version of every block written before the place, in the order they were written.
    versions: BTreeMap<BlockId, Vec<Version>>,
    started: BTreeMap<RunId, &'a Started>,
    /// The runs that finished before the place, in the order they finished.
    finished: Vec<&'a Finished>,
    /// The versions put in to rounds before the place.
    put_in: Vec<&'a PutIn>,
}

impl<'a> Reading<'a> {
    /// The reading of the entries placed before `before`, or of all of them. The meaning of each version follows
    /// decision meaning-told-by-the-writer: a version that has a value, or follows one that has, is a choice: it
    /// changes the meaning when its value differs from the one before, and only then, the first version of a choice
    /// having its own. A person's prose always changes the meaning; what the outside writes does when it matters; a
    /// run's write does when the run says so, and when it says not, it is taken at its word only if the version it
    /// was last told of, the one it started from or one put in to its round, has the meaning of the version it writes
    /// over. A first version the outside or a run hands in as
    /// changing nothing says nothing, and is new to no cell (design document `data-and-context`, 9).
    pub fn new(flow: &'a Flow, records: &'a Records, before: Option<Seq>) -> Self {
        let counts = |at: Seq| before.is_none_or(|b| at < b);
        let started: BTreeMap<RunId, &Started> = (records.started.iter())
            .filter(|s| counts(s.at))
            .map(|s| (s.run, s))
            .collect();
        let mut finished: Vec<&Finished> = records.finished.iter().filter(|f| counts(f.at)).collect();
        finished.sort_by_key(|f| f.at);
        struct Entry<'b> {
            at: Seq,
            block: &'b BlockId,
            by: Writer,
            matters: bool,
            value: Option<String>,
            empty: bool,
        }
        let mut entries: Vec<Entry> = Vec::new();
        for w in records.written.iter().filter(|w| counts(w.at)) {
            entries.push(Entry {
                at: w.at,
                block: &w.block,
                by: match w.by {
                    Outsider::Person => Writer::Person,
                    Outsider::Outside => Writer::Outside,
                },
                matters: w.matters,
                value: w.value.clone(),
                empty: w.empty,
            });
        }
        for f in &finished {
            for w in &f.writes {
                entries.push(Entry {
                    at: f.at,
                    block: &w.block,
                    by: Writer::Run(f.run),
                    matters: !w.meaning_unchanged,
                    value: w.value.clone(),
                    empty: w.empty,
                });
            }
        }
        entries.sort_by_key(|e| e.at);
        let mut versions: BTreeMap<BlockId, Vec<Version>> = BTreeMap::new();
        for e in entries {
            let of_block = versions.entry(e.block.clone()).or_default();
            let own = Some(e.at);
            // A write that holds nothing says nothing where no version is before it, where the one before holds nothing
            // too, and where the block adds entries, which replace none (design document `data-and-context`, 9).
            let nothing = e.empty && (flow.adds_entries(e.block) || of_block.last().is_none_or(|over| over.empty));
            let meaning = match of_block.last() {
                _ if nothing => of_block.last().and_then(|over| over.meaning),
                None if e.value.is_none() && e.by != Writer::Person && !e.matters => None,
                None => own,
                Some(over) if e.value.is_some() || over.value.is_some() => {
                    if e.value == over.value {
                        over.meaning
                    } else {
                        own
                    }
                }
                Some(over) => match &e.by {
                    Writer::Person => own,
                    _ if e.matters => own,
                    Writer::Outside => over.meaning,
                    Writer::Run(run) => {
                        // The latest version the run was told of before it wrote: the one it started from, or one
                        // put in to its round.
                        let began = started[run].basis.get(e.block).copied().flatten();
                        let put_in = (records.put_in.iter())
                            .filter(|p| p.run == *run && &p.block == e.block && p.at < e.at)
                            .map(|p| p.version);
                        let from = began.into_iter().chain(put_in).max();
                        let seen = (from.and_then(|v| of_block.iter().find(|x| x.at == v))).map(|x| x.meaning);
                        if seen == Some(over.meaning) { over.meaning } else { own }
                    }
                },
            };
            of_block.push(Version {
                at: e.at,
                by: e.by,
                meaning,
                value: e.value,
                empty: e.empty,
            });
        }
        Self {
            flow,
            versions,
            started,
            finished,
            put_in: records.put_in.iter().filter(|p| counts(p.at)).collect(),
        }
    }

    /// The versions of the block, in the order they were written.
    pub fn of(&self, block: &BlockId) -> &[Version] {
        self.versions.get(block).map_or(&[], Vec::as_slice)
    }

    /// The current version of the block: the latest written.
    pub fn current(&self, block: &BlockId) -> Option<&Version> {
        self.of(block).last()
    }

    /// The block's value now, where it has one.
    pub fn value(&self, block: &BlockId) -> Option<&str> {
        self.current(block).and_then(|v| v.value.as_deref())
    }

    /// The block's value now: its current version's, or, where it was never written, its default.
    pub fn value_now(&self, block: &BlockId) -> Option<&str> {
        match self.current(block) {
            Some(v) => v.value.as_deref(),
            None => self.flow.default_of(block),
        }
    }

    /// The run's start.
    pub fn started(&self, run: RunId) -> &Started {
        self.started[&run]
    }

    /// The cell whose run wrote the version, where a run did.
    pub fn cell_of(&self, v: &Version) -> Option<&CellId> {
        match v.by {
            Writer::Run(run) => Some(&self.started[&run].cell),
            _ => None,
        }
    }

    /// The cell's record: its latest finished run.
    pub fn record(&self, cell: &CellId) -> Option<&Finished> {
        (self.finished.iter().rev())
            .find(|f| &self.started[&f.run].cell == cell)
            .copied()
    }

    /// The versions of the block new to the cell (design document `data-and-context`, 6, 9, 10): after the latest
    /// version a run of the cell was told of and dealt with, changing what the block says, not written by the cell
    /// itself, and no judge's point the owner ruled on (39).
    pub fn new_to(&self, cell: &CellId, block: &BlockId) -> Vec<&Version> {
        let consumed = self.dealt_with(cell, block).into_iter().max();
        (self.of(block).iter())
            .filter(|v| Some(v.at) > consumed && v.changed_meaning() && self.cell_of(v) != Some(cell))
            .filter(|v| !self.ruled(block, v))
            .collect()
    }

    /// Whether this version of the block is a judge's point in its dialogue that the owner ruled on: a person wrote the
    /// judge's verdict after it, as the flow pairs the verdict with the dialogue (design document `data-and-context`,
    /// 39).
    fn ruled(&self, block: &BlockId, v: &Version) -> bool {
        (self.flow.cells().iter()).any(|judge| {
            (judge.verdicts.iter()).any(|(verdict, of)| {
                &of.dialogue == block
                    && self.cell_of(v) == Some(&judge.id)
                    && (self.of(verdict).iter()).any(|w| w.by == Writer::Person && w.at > v.at)
            })
        })
    }

    /// Of each run of the cell that finished dealing with the block, the latest version of it the run was told of: the
    /// one it began from, or one put in to it since.
    pub fn dealt_with(&self, cell: &CellId, block: &BlockId) -> Vec<Seq> {
        (self.finished.iter())
            .filter(|f| &self.started[&f.run].cell == cell)
            .filter(|f| match &f.dealt_with {
                Some(named) => named.contains(block),
                None => self.started[&f.run].basis.contains_key(block),
            })
            .filter_map(|f| {
                let began = self.started[&f.run].basis.get(block).copied().flatten();
                let put_in = (self.put_in.iter())
                    .filter(|p| p.run == f.run && &p.block == block)
                    .map(|p| p.version);
                began.into_iter().chain(put_in).max()
            })
            .collect()
    }

    /// The runs that finished, in the order they finished.
    pub fn finished(&self) -> &[&'a Finished] {
        &self.finished
    }

    /// Whether the condition of the cell at this place holds now: every key of it; with none it always does.
    pub fn applies(&self, i: usize) -> bool {
        self.flow.cells()[i].applies.iter().all(|key| self.key_holds(key))
    }

    /// Whether one key of a condition or of preconditions holds now: its named test, or the block's value now.
    pub fn key_holds(&self, key: &Condition) -> bool {
        match key {
            Condition::Is { block, value } => self.value_now(block) == Some(value.as_str()),
            Condition::Test(name) => self.holds(name),
        }
    }

    /// Whether the named test holds now, by the values of the blocks it reads, or, of a test of content, by whether
    /// one holds anything.
    pub fn holds(&self, name: &TestName) -> bool {
        let test = &self.flow.tests()[name];
        let Some(is) = test.is.as_deref() else {
            // A block never written holds nothing.
            let has = |block: &BlockId| self.current(block).is_some_and(|v| !v.empty);
            return match test.kind {
                TestKind::AllContent => test.reads.iter().all(has),
                _ => test.reads.iter().any(has),
            };
        };
        // A block never written has its default, which no cell wrote and so stands.
        let mut has = (test.reads.iter()).map(|block| match self.current(block) {
            Some(v) => v.value.as_deref() == Some(is) && (test.kind != TestKind::NoneStanding || self.stands(v)),
            None => self.flow.default_of(block) == Some(is),
        });
        match test.kind {
            TestKind::All | TestKind::AllContent => has.all(|h| h),
            TestKind::Any | TestKind::AnyContent => has.any(|h| h),
            TestKind::None | TestKind::NoneStanding => !has.any(|h| h),
        }
    }

    /// Whether the version stands: unless a run of a cell that is skipped now wrote it. What a person or the outside
    /// wrote always stands, and so does what a cell no longer in the flow wrote.
    pub fn stands(&self, v: &Version) -> bool {
        match self.cell_of(v).and_then(|c| self.flow.place(c)) {
            Some(j) => self.applies(j),
            None => true,
        }
    }
}
