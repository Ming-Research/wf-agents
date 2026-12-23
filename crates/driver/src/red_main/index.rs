//! What the readings on main of one project say, held so that a question costs what the readings it is about cost, not
//! what every work of the project costs: the history of each test, named check and full workflow that a run on main has
//! found failing or slow, and which works have readings on each commit. A work's part is taken out and put in again as
//! a whole when it has readings or merges it did not have.
//!
//! Only what a run on main has found failing or slow is held: nothing else can be red. The first time a subject fails or
//! is slow, its earlier readings are read, once: those of the runs on main, which are few, as the check before a merge
//! runs there again only what failed, are kept of every work; those a merge gives, which name every test of the
//! project, are read of the works held whole. Those of a work whose records were let go are read only where they
//! matter, which is where the work landed a head main has ([`Index::came`]): before a subject first failed it was not
//! red, so that no span of red is told otherwise without them.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use decide::Seq;
use store::WorkNumber;
use work::{Time, Work};

use super::{
    Came, Failing, Kept, Known, Member, Outcome, OverLimit, Red, RedCheck, RedTest, RedWorkflow, Said, Stand, identity,
    merge_said, runs_on_main,
};

/// Where a reading stands among the readings of its subject: when and where it was kept, and its place among the ones
/// of one run that say the same subject.
type Key = (Time, WorkNumber, Seq, usize);

/// What one reading said of a subject.
struct Entry {
    outcome: Outcome,
    commit: Arc<str>,
    run: Option<u64>,
    /// A pass a merge gives: read only where the subject is red then, or where the merge landed a head main has.
    merge: bool,
    /// Where the subject stands after this reading.
    after: Stand,
}

impl Entry {
    /// Whether the two readings said the same of the subject.
    fn said_alike(&self, other: &Entry) -> bool {
        (self.outcome, &self.commit, self.run, self.merge) == (other.outcome, &other.commit, other.run, other.merge)
    }
}

/// The readings of one subject, and the spans of time it was red in, each from the reading that made it red to the one
/// that ended it, none where it is red still.
#[derive(Default)]
struct History {
    entries: BTreeMap<Key, Entry>,
    spans: Vec<(Key, Option<Key>)>,
    /// The readings a red may be said to have come after: each run's, and each merge's pass where the subject was red
    /// before it.
    told: BTreeSet<Key>,
    /// The earliest reading that was put in or taken out since the history was last read.
    changed: Option<Key>,
}

impl History {
    fn changed(&mut self, at: Key) {
        // default: with no change noted yet, this one is the earliest.
        self.changed = Some(self.changed.map_or(at, |changed| changed.min(at)));
    }

    /// Reads the history again from the earliest reading that changed, as the project's limit for one test has it: what
    /// stands before it stands, so a reading costs no more where more came before it. Gives how many readings it read.
    fn read(&mut self, limit: Option<u64>) -> usize {
        let Some(from) = self.changed.take() else {
            return 0;
        };
        let mut stand = self
            .entries
            .range(..from)
            .next_back()
            // default: before the first reading the subject is not red.
            .map_or(Stand::Not, |(_, entry)| entry.after);
        self.spans
            .truncate(self.spans.partition_point(|(made, _)| *made < from));
        let mut red = match stand.is_red() {
            true => self.spans.pop().map(|(made, _)| made),
            false => None,
        };
        self.told.split_off(&from);
        let mut read = 0;
        for (key, entry) in self.entries.range_mut(from..) {
            read += 1;
            if !entry.merge || stand.is_red() {
                self.told.insert(*key);
            }
            stand = stand.after(entry.outcome, limit);
            entry.after = stand;
            match (stand.is_red(), red) {
                (true, None) => red = Some(*key),
                (false, Some(made)) => {
                    self.spans.push((made, Some(*key)));
                    red = None;
                }
                _ => {}
            }
        }
        self.spans.extend(red.map(|made| (made, None)));
        read
    }

    /// How many spans had begun by the reading at `at`, and the reading that made the subject red in the one that goes
    /// on there, where it is red there.
    fn red_at(&self, at: Key) -> (usize, Option<Key>) {
        let begun = self.spans.partition_point(|(made, _)| *made <= at);
        match self.spans[..begun].last() {
            Some(&(made, to)) if to.is_none_or(|to| to > at) => (begun - 1, Some(made)),
            _ => (begun, None),
        }
    }
}

/// What a work has put into the index.
#[derive(Default)]
struct Contributed {
    /// How many readings and merges the work had when it was put in: a work is only added to.
    signature: (usize, usize),
    /// The entries it put in, by the commit of each.
    entries: BTreeMap<Arc<str>, Vec<(usize, Key)>>,
    /// The commits it has a reading on main on, or landed.
    commits: BTreeSet<Arc<str>>,
    /// What its runs on main said.
    runs: Arc<Vec<Said>>,
    /// The commits its merges landed, each with when and where the merge was kept.
    landed: Vec<(Arc<str>, Key)>,
    /// How many subjects were held when what its merges give was last put in: of those held since, its merges' passes
    /// are not in.
    subjects: usize,
}

/// The subjects held, and the readings of each.
#[derive(Default)]
struct Subjects {
    tests: BTreeMap<String, BTreeMap<String, usize>>,
    checks: BTreeMap<String, usize>,
    workflows: BTreeMap<String, usize>,
    histories: Vec<History>,
}

impl Subjects {
    fn test(&self, unit: &str, name: &str) -> Option<usize> {
        self.tests.get(unit).and_then(|names| names.get(name)).copied()
    }

    fn new_history(&mut self) -> usize {
        self.histories.push(History::default());
        self.histories.len() - 1
    }

    /// Holds each subject a run on main found failing or slow that is not held yet.
    fn hold(&mut self, saids: &[Said]) {
        for said in saids {
            for &(unit, name, outcome) in &said.tests {
                if matches!(outcome, Outcome::Failed | Outcome::Marked(_)) && self.test(unit, name).is_none() {
                    let id = self.new_history();
                    (self.tests.entry(unit.to_string()).or_default()).insert(name.to_string(), id);
                }
            }
            for (name, passed) in &said.checks {
                if !passed && !self.checks.contains_key(&**name) {
                    let id = self.new_history();
                    self.checks.insert(name.to_string(), id);
                }
            }
            for (name, passed) in &said.workflows {
                if !passed && !self.workflows.contains_key(&**name) {
                    let id = self.new_history();
                    self.workflows.insert(name.to_string(), id);
                }
            }
        }
    }
}

#[derive(Default)]
pub(crate) struct Index {
    limit: Option<u64>,
    subjects: Subjects,
    works: BTreeMap<WorkNumber, Contributed>,
    /// The works with a reading on main on each commit, or that landed it.
    on: BTreeMap<Arc<str>, BTreeSet<WorkNumber>>,
    /// How many readings of the histories have been read, which the test of what an update costs reads.
    #[cfg(test)]
    pub(crate) read: usize,
}

/// What a work says: its runs on main, and what its merges give the heads they landed.
fn says(work: &Work) -> (Arc<Vec<Said>>, Vec<Said>) {
    (Arc::new(runs_on_main(work)), merges_of(work))
}

/// What the merges of the work give the heads they landed.
fn merges_of(work: &Work) -> Vec<Said> {
    (work.merges.iter())
        .filter_map(|merged| merge_said(work, merged))
        .collect()
}

/// The commits the words of the heads name, among those `known` holds.
fn current<'a, T>(heads: &BTreeSet<Arc<str>>, known: &'a BTreeMap<Arc<str>, T>) -> BTreeSet<&'a str> {
    (heads.iter())
        .flat_map(|head| head.split(|c: char| !c.is_ascii_alphanumeric()))
        .filter(|word| !word.is_empty())
        .filter_map(|word| known.get_key_value(word))
        .map(|(commit, _)| &**commit)
        .collect()
}

impl Index {
    pub(crate) fn new(limit: Option<u64>) -> Index {
        Index {
            limit,
            ..Index::default()
        }
    }

    /// Reads every history again where the project's limit for one test is another.
    pub(crate) fn limit(&mut self, limit: Option<u64>) {
        if self.limit == limit {
            return;
        }
        self.limit = limit;
        for history in &mut self.subjects.histories {
            if let Some(&first) = history.entries.keys().next() {
                history.changed(first);
                history.read(limit);
            }
        }
    }

    /// Takes a work's part out, into `taken`: what is put back as it was changes nothing.
    fn take(&mut self, number: WorkNumber, taken: &mut BTreeMap<(usize, Key), Entry>) {
        let Some(part) = self.works.remove(&number) else {
            return;
        };
        for (id, key) in part.entries.values().flatten() {
            if let Some(entry) = self.subjects.histories[*id].entries.remove(key) {
                taken.insert((*id, *key), entry);
            }
        }
        for commit in part.commits {
            if let Some(works) = self.on.get_mut(&commit) {
                works.remove(&number);
                if works.is_empty() {
                    self.on.remove(&commit);
                }
            }
        }
    }

    /// Puts in the entries of a work for the subjects from the one numbered `from` on.
    fn put(
        &mut self,
        number: WorkNumber,
        runs: &[Said],
        merges: Option<&[Said]>,
        from: usize,
        taken: &mut BTreeMap<(usize, Key), Entry>,
        touched: &mut BTreeSet<usize>,
    ) {
        let Index {
            subjects, works, on, ..
        } = self;
        let part = works.entry(number).or_default();
        if merges.is_some() {
            part.subjects = subjects.histories.len();
        }
        let merges = merges.into_iter().flatten();
        for (said, merge) in (runs.iter().map(|s| (s, false))).chain(merges.map(|s| (s, true))) {
            let commit: Arc<str> = match on.get_key_value(&said.commit) {
                Some((commit, _)) => commit.clone(),
                None => said.commit.clone(),
            };
            on.entry(commit.clone()).or_default().insert(number);
            part.commits.insert(commit.clone());
            let mut add = |id: Option<usize>, outcome: Outcome| {
                let Some(id) = id.filter(|id| *id >= from) else {
                    return;
                };
                let history = &mut subjects.histories[id];
                let entries = &history.entries;
                let mut key = (said.time, number, said.place, 0);
                while entries.contains_key(&key) {
                    key.3 += 1;
                }
                let mut entry = Entry {
                    outcome,
                    commit: commit.clone(),
                    run: said.run,
                    merge,
                    after: Stand::Not,
                };
                match taken.remove(&(id, key)) {
                    Some(was) if was.said_alike(&entry) => entry.after = was.after,
                    _ => {
                        history.changed(key);
                        touched.insert(id);
                    }
                }
                history.entries.insert(key, entry);
                part.entries.entry(commit.clone()).or_default().push((id, key));
            };
            for &(unit, name, outcome) in &said.tests {
                let id = subjects.tests.get(unit).and_then(|names| names.get(name)).copied();
                add(id, outcome);
            }
            for (name, passed) in &said.checks {
                add(subjects.checks.get(&**name).copied(), Outcome::of_check(*passed));
            }
            for (name, passed) in &said.workflows {
                add(subjects.workflows.get(&**name).copied(), Outcome::of_check(*passed));
            }
        }
    }

    /// Takes in the works that changed, each whole in place of what it had put in; `gone` are the works that are no
    /// longer the project's. `member` gives any other work of the project that is held whole, which is read only where a
    /// subject is found failing or slow for the first time.
    pub(crate) fn update<'a>(
        &mut self,
        changed: &[Member<'a>],
        gone: &[WorkNumber],
        member: &dyn Fn(WorkNumber) -> Option<&'a Work>,
    ) {
        let mut taken = BTreeMap::new();
        let mut touched = BTreeSet::new();
        for number in gone {
            self.take(*number, &mut taken);
        }
        let mut parts = Vec::new();
        for m in changed {
            let signature = (m.work.timed.len(), m.work.merges.len());
            // default: a work not put in before had put in nothing, which a work with no reading and no merge also has.
            if self.works.get(&m.number).map(|part| part.signature).unwrap_or_default() == signature {
                continue;
            }
            self.take(m.number, &mut taken);
            parts.push((m.number, signature, says(m.work)));
        }
        let held = self.subjects.histories.len();
        for (_, _, (runs, _)) in &parts {
            self.subjects.hold(runs);
        }
        if held < self.subjects.histories.len() {
            let others: Vec<WorkNumber> = self.works.keys().copied().collect();
            for number in others {
                let runs = self.works[&number].runs.clone();
                let merges = member(number).map(merges_of);
                self.put(number, &runs, merges.as_deref(), held, &mut taken, &mut touched);
            }
        }
        for (number, signature, (runs, merges)) in &parts {
            self.put(*number, runs, Some(merges), 0, &mut taken, &mut touched);
            if let Some(part) = self.works.get_mut(number) {
                part.signature = *signature;
                part.runs = runs.clone();
                part.landed = (merges.iter())
                    .map(|said| (said.commit.clone(), (said.time, *number, said.place, 0)))
                    .collect();
            }
        }
        // What was taken out and not put back changed its history as well.
        for (id, key) in taken.into_keys() {
            self.subjects.histories[id].changed(key);
            touched.insert(id);
        }
        for id in touched {
            let _read = self.subjects.histories[id].read(self.limit);
            #[cfg(test)]
            {
                self.read += _read;
            }
        }
    }

    /// For each subject with a reading on a head main has, the latest of them, which decides whether it is red.
    fn latest(&self, current: &BTreeSet<&str>) -> BTreeMap<usize, Key> {
        let mut latest: BTreeMap<usize, Key> = BTreeMap::new();
        for commit in current {
            for number in self.on.get(*commit).into_iter().flatten() {
                let entries = self.works.get(number).and_then(|part| part.entries.get(*commit));
                for &(id, key) in entries.into_iter().flatten() {
                    let at = latest.entry(id).or_insert(key);
                    *at = (*at).max(key);
                }
            }
        }
        latest
    }

    /// When the red that goes on now began: the start of the run of spans, of all the subjects, that overlap or touch
    /// and that the open ones end. `open` is when the earliest open span began, and `before` each history with how many
    /// of its spans had ended, which are read from the last back, as far as they reach into the run. So a test that
    /// recovers while another goes on failing leaves the start where it was, and main having been green between two
    /// spans makes the later one a start of its own.
    fn since(&self, open: Time, mut before: Vec<(usize, usize)>) -> Time {
        let mut since = open;
        let mut reached = true;
        while reached {
            reached = false;
            for (id, left) in &mut before {
                let spans = &self.subjects.histories[*id].spans;
                while let Some(&(made, Some(to))) = spans[..*left].last()
                    && to.0 >= since
                {
                    since = since.min(made.0);
                    *left -= 1;
                    reached = true;
                }
            }
        }
        since
    }

    /// What the reading at `at` judged it took where the subject is red there only for its time, and GitHub's number of
    /// the run of the latest reading up to there that found it failing or slow.
    fn found(&self, id: usize, at: Key) -> (Option<u64>, Option<u64>) {
        let entries = &self.subjects.histories[id].entries;
        let over = entries.get(&at).and_then(|entry| match entry.after {
            Stand::Time(millis) => Some(millis),
            Stand::Failed | Stand::Not => None,
        });
        let run = (entries.range(..=at).rev())
            .find(|(_, entry)| matches!(entry.outcome, Outcome::Failed | Outcome::Marked(_)))
            .and_then(|(_, entry)| entry.run);
        (over, run)
    }

    /// Each subject in the order of the tests' units and names, then the checks' names and the workflows'.
    fn each(&self) -> impl Iterator<Item = (usize, Failing)> + '_ {
        let tests = (self.subjects.tests.iter()).flat_map(|(unit, names)| {
            names.iter().map(move |(name, id)| {
                let failing = Failing::Test {
                    unit: unit.clone(),
                    name: name.clone(),
                };
                (*id, failing)
            })
        });
        let checks = (self.subjects.checks.iter()).map(|(name, id)| (*id, Failing::Check { name: name.clone() }));
        let workflows =
            (self.subjects.workflows.iter()).map(|(name, id)| (*id, Failing::Workflow { name: name.clone() }));
        tests.chain(checks).chain(workflows)
    }

    /// Where main is red, if it is: `heads` are the words of the blocks of main of the works not ended, `waiting` the
    /// works of those that wait for main, and the nightly workflows are not read.
    pub(crate) fn red(&self, project: &str, heads: &BTreeSet<Arc<str>>, waiting: Vec<WorkNumber>) -> Option<Red> {
        let latest = self.latest(&current(heads, &self.on));
        let mut tests = Vec::new();
        let mut checks = Vec::new();
        let mut workflows = Vec::new();
        let mut before = Vec::new();
        let mut open: Option<Time> = None;
        let mut occurrences = BTreeMap::new();
        let mut runs = BTreeMap::new();
        for (id, subject) in self.each() {
            let Some(&at) = latest.get(&id) else { continue };
            let (ended, first) = self.subjects.histories[id].red_at(at);
            before.push((id, ended));
            let Some(first) = first else { continue };
            // default: the first open span found is the earliest so far.
            open = Some(open.map_or(first.0, |open| open.min(first.0)));
            let (over, run) = self.found(id, at);
            let head = self.subjects.histories[id].entries[&at].commit.to_string();
            occurrences.insert(
                subject.clone(),
                identity(project, &subject, (first.0, first.1, first.2)),
            );
            runs.extend(run.map(|run| (subject.clone(), run)));
            match subject {
                Failing::Test { unit, name } => tests.push(RedTest {
                    unit,
                    name,
                    head,
                    // The limit is the declaration's, which these readings do not hold: the driver gives it.
                    over_limit: over.map(|millis| OverLimit { millis, limit: None }),
                }),
                Failing::Check { name } => checks.push(RedCheck { name, head }),
                Failing::Workflow { name } => workflows.push(RedWorkflow { name, head }),
            }
        }
        let since = self.since(open?, before);
        Some(Red {
            project: project.to_string(),
            since,
            tests,
            checks,
            workflows,
            occurrences,
            runs,
            waiting,
            nightly: Vec::new(),
        })
    }

    /// Where each subject that is red came to fail: the head of the latest reading that left it not red before the run
    /// of readings that makes it red, none where none did, and the head of the first of those. `member` gives a work of
    /// the project, asked only of one that landed a head main has before the subject first failed.
    pub(crate) fn came<'a>(
        &self,
        heads: &BTreeSet<Arc<str>>,
        member: &dyn Fn(WorkNumber) -> Option<&'a Work>,
    ) -> Vec<Came> {
        let current = current(heads, &self.on);
        let latest = self.latest(&current);
        // Every reading on a head main has, of each subject: a merge's pass there is told as well.
        let mut on_heads: BTreeMap<usize, Vec<Key>> = BTreeMap::new();
        for commit in &current {
            for number in self.on.get(*commit).into_iter().flatten() {
                let entries = self.works.get(number).and_then(|part| part.entries.get(*commit));
                for &(id, key) in entries.into_iter().flatten() {
                    on_heads.entry(id).or_default().push(key);
                }
            }
        }
        // What the merges that landed a head main has gave it, of the works whose merges' passes are not all in.
        let mut landed: BTreeMap<WorkNumber, Vec<Said>> = BTreeMap::new();
        let mut came = Vec::new();
        for (id, failing) in self.each() {
            let Some(&at) = latest.get(&id) else { continue };
            let history = &self.subjects.histories[id];
            let Some(first) = history.red_at(at).1 else { continue };
            let on_head = (on_heads.get(&id).into_iter().flatten()).filter(|key| **key < first);
            let mut passed = (history.told.range(..first).next_back().into_iter().chain(on_head))
                .max()
                .map(|key| (*key, history.entries[key].commit.clone()));
            for commit in &current {
                for number in self.on.get(*commit).into_iter().flatten() {
                    let part = &self.works[number];
                    let before = (part.landed.iter())
                        .filter(|(landed, key)| &**landed == *commit && *key < first && id >= part.subjects)
                        .filter(|(_, key)| passed.as_ref().is_none_or(|(at, _)| at < key));
                    for (_, key) in before.collect::<Vec<_>>() {
                        let said = landed.entry(*number).or_insert_with(|| {
                            // default: a work whose records cannot be read gives no pass; the driver says that it
                            // could not be read.
                            member(*number).map(merges_of).unwrap_or_default()
                        });
                        if (said.iter()).any(|said| said.place == key.2 && says_passed(said, &failing)) {
                            passed = Some((*key, Arc::from(*commit)));
                        }
                    }
                }
            }
            let passed = passed.map(|(_, commit)| commit.to_string());
            came.push(Came {
                failing,
                passed,
                failed: history.entries[&first].commit.to_string(),
            });
        }
        came
    }

    /// What the readings on each head main has say of each test, named check and full workflow. `member` gives a work of
    /// the project.
    pub(crate) fn known<'a>(
        &self,
        heads: &BTreeSet<Arc<str>>,
        member: &dyn Fn(WorkNumber) -> Option<&'a Work>,
    ) -> Vec<Known> {
        let current = current(heads, &self.on);
        let works: BTreeSet<WorkNumber> = (current.iter())
            .flat_map(|commit| self.on.get(*commit).into_iter().flatten().copied())
            .collect();
        // Each test's latest reading on a head: whether it passed and was not judged over the limit.
        let mut tests: BTreeMap<(&str, &str, &str), (Kept, bool)> = BTreeMap::new();
        let mut checks: BTreeMap<(&str, &str), (Kept, bool)> = BTreeMap::new();
        let mut workflows: BTreeMap<(&str, &str), (Kept, bool)> = BTreeMap::new();
        let mut saids = Vec::new();
        for number in works {
            let part = &self.works[&number];
            let ran = part.runs.iter().filter(|said| current.contains(&*said.commit));
            saids.extend(ran.map(|said| (number, said.clone())));
            if (part.landed.iter()).any(|(commit, _)| current.contains(&**commit)) {
                let gave = member(number).map(merges_of).into_iter().flatten();
                saids.extend(
                    gave.filter(|said| current.contains(&*said.commit))
                        .map(|said| (number, said)),
                );
            }
        }
        for (number, said) in &saids {
            let commit: &str = &said.commit;
            let key = (said.time, *number, said.place);
            for (unit, name, outcome) in &said.tests {
                let read = (key, matches!(outcome, Outcome::Passed(_)));
                let entry = tests.entry((commit, *unit, *name)).or_insert(read);
                if key >= entry.0 {
                    *entry = read;
                }
            }
            for (name, passed) in &said.checks {
                let entry = checks.entry((commit, &**name)).or_insert((key, *passed));
                if key >= entry.0 {
                    *entry = (key, *passed);
                }
            }
            for (name, passed) in &said.workflows {
                let entry = workflows.entry((commit, &**name)).or_insert((key, *passed));
                if key >= entry.0 {
                    *entry = (key, *passed);
                }
            }
        }
        let mut known: BTreeMap<String, Known> = BTreeMap::new();
        for ((commit, _, name), (_, passed)) in tests {
            let at = known_at(&mut known, commit);
            let all = at.tests.entry(name.to_string()).or_insert(true);
            *all = *all && passed;
        }
        for ((commit, name), (_, passed)) in checks {
            known_at(&mut known, commit).checks.insert(name.to_string(), passed);
        }
        for ((commit, name), (_, passed)) in workflows {
            known_at(&mut known, commit).workflows.insert(name.to_string(), passed);
        }
        // A test red for its time at the latest reading of it on a head: where the readings before it, of any head,
        // left it.
        for commit in &current {
            let latest = self.latest(&BTreeSet::from([*commit]));
            for (unit, names) in &self.subjects.tests {
                for (name, id) in names {
                    let entry = latest
                        .get(id)
                        .and_then(|at| self.subjects.histories[*id].entries.get(at));
                    if entry.is_some_and(|entry| matches!(entry.after, Stand::Time(_))) {
                        known_at(&mut known, commit)
                            .over_limit
                            .insert((unit.clone(), name.clone()));
                    }
                }
            }
        }
        known.into_values().collect()
    }
}

/// Whether what a merge gave the head it landed says that the subject passed there.
fn says_passed(said: &Said, subject: &Failing) -> bool {
    match subject {
        Failing::Test { unit, name } => said.tests.iter().any(|(of, test, _)| of == unit && test == name),
        Failing::Check { name } => said.checks.iter().any(|(check, _)| **check == **name),
        Failing::Workflow { name } => said.workflows.iter().any(|(workflow, _)| **workflow == **name),
    }
}

/// What is known on the commit, begun where nothing is.
fn known_at<'k>(known: &'k mut BTreeMap<String, Known>, commit: &str) -> &'k mut Known {
    known.entry(commit.to_string()).or_insert_with(|| Known {
        head: commit.to_string(),
        ..Known::default()
    })
}
