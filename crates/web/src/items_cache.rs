//! The items as the pages read them, kept between reads: each item's summary, with its JSON, is worked out again only
//! where what it is made from changed, and a read gives the page only the items that changed since the cursor it was
//! last given.
//!
//! What a summary is made from ([`Inputs`]) is cheap to read and holds none of the records' content: how far the
//! work's records and its item's changes have come, which item's dependency on it is its main one, which a change of
//! another item can move, where each of its round and calls under way stands as a CI run,
//! the room the engine leaves it (a slot, the turn), the items it waits for, its limit's reading of waits in other
//! works, and what holds
//! every work at once. Time changes the bar of a work that has begun and has not ended. A read that names its item
//! works it out again once the bound has passed.
//! [`Item::of`] is what a summary is worked out by, and stays the one reading of it: the cache only decides when to
//! call it again. Of a work that ended it was called as the work's records were let go ([`crate::ended`]), and the cache
//! takes what it gave: no check loads a work.
//!
//! What git says of a work (the lines its work changed) is not worked out in a read. A read gives what the last look
//! gave and, where that is old, starts one look off the loop and does not wait for it ([`ItemsCache::look`]); where it
//! ends, the pages are told with a notice of the items. An item no look has ended for is waited for. What git says is
//! old only where the work has had a record since the look was asked: time alone never makes it old, so the clock
//! starts no git. A look that failed gives no lines, as a look that cannot be made always has, and is made again when
//! the work has a record. The rule for when what git says is old is here and nowhere else.

use std::collections::hash_map::RandomState;
use std::collections::{BTreeMap, BTreeSet};
use std::hash::{BuildHasher, Hasher};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use decide::Room;
use driver::{Along, Driver, Under};
use service::{Handle, Levels, OfWork, Refusal, Seen};
use store::WorkNumber;
use work::Time;

use crate::attention::{Failed, Gathered, Stamp};
use crate::ended::Shown;
use crate::works::{Broken, EveryWork, Item, Items, Now, Others, Outages, Pull, Summary, asked};

/// How long a summary of a work with something under way is kept before it is worked out again, for its time bar: the
/// page reads again at this interval while such a work is on its screen. What git says of the work is not kept by it.
pub const BOUND_MS: u64 = 30_000;

/// What a read of the items could not give: the loop refused it, or the records name what the work does not hold.
pub(crate) enum Failure {
    Refused(Refusal),
    Broken(Broken),
}

/// What a summary is made from, besides the work's records as far as they have come ([`Inputs::moments`]).
#[derive(Clone, Debug, PartialEq)]
struct Inputs {
    /// How many things have happened to the work: every entry of its records belongs to one.
    moments: usize,
    /// How many changes were made to its item.
    item_changes: usize,
    /// The item whose dependency on its item is the main one, as the store keeps them.
    main_dependent: Option<store::ItemNumber>,
    /// Each round or call of the work under way that stands as a CI run, with its link and the runner it waits for
    /// where it waits for one, or waits for its turn on a machine. What the rest of a round under way has come to
    /// changes with every call and is no part of a summary.
    runs: Vec<(Under, Along)>,
    /// What the engine leaves the work room for, which says what holds its next round back.
    room: Room,
    /// The items it waits for, those its pause waits for, whose turn to check and merge it is, and its item's hold,
    /// which a change of another item can bring or take away.
    others: Others,
    /// Limit messages whose exact references and reasons depend on the state of other works.
    wait_limit_messages: Vec<String>,
}

impl Inputs {
    fn of(
        driver: &Driver,
        number: WorkNumber,
        item: store::ItemNumber,
        moments: usize,
        item_changes: usize,
        every: (&driver::AtOnce, &store::standing::Items<'_>),
    ) -> Inputs {
        let (at_once, standings) = every;
        Inputs {
            moments,
            item_changes,
            main_dependent: driver.main_dependent(item),
            runs: (driver.along_of(number).into_iter())
                .filter_map(|(under, along)| match along {
                    Along::Runs { .. } | Along::WaitsForMachine { .. } | Along::WaitingForResume => {
                        Some((under, along.clone()))
                    }
                    Along::Going(_) => None,
                })
                .collect(),
            room: driver.room_at(number, at_once),
            others: Others::of(driver, number, item, at_once, standings),
            wait_limit_messages: driver.wait_limit_messages_at(number, at_once),
        }
    }
}

/// What the last look at a work's repository came to.
#[derive(Clone, Debug)]
enum LastLook {
    /// No look has ended.
    Never,
    /// The last look could not be made, as the work stood after this many things had happened to it.
    Failed { moments: usize, why: String },
    /// The last look ended well: what it saw of the work as it stood after this many things had happened to it.
    Looked { moments: usize, seen: Seen },
}

/// An item as the cache keeps it.
struct Entry {
    /// The work of the item.
    number: WorkNumber,
    key: Inputs,
    built_at: Time,
    /// Of a work whose flow never ends, the next time its spend over the last 24 hours, or the line it is judged by,
    /// may change with nothing recorded ([`driver::history::Lately::until`]): it is worked out again then, and the pages
    /// are told to read it.
    due: Option<Time>,
    /// Whether the work's bar changes with the clock.
    live_bar: bool,
    /// The pull request the work's own records name, which what git says stands in for where they name none.
    pull: Option<Pull>,
    /// The item as the pages are given it, shared with what reads every item: as [`Item::of`] gives it, with the lines
    /// of what git says.
    given: Arc<Item>,
    looked: LastLook,
    /// Whether a look at the work is under way, off the loop.
    looking: bool,
    /// The item as the pages are given it, written out.
    json: String,
    /// The place of the last change of what the pages are given, among the changes of every item.
    rev: u64,
}

/// What a check of the cache against the driver found: the items no look has ended for.
pub(crate) struct Checked {
    never: Vec<u64>,
}

struct Inner {
    /// Told apart from every other process's, so that a cursor of an engine that was stopped gives everything.
    boot: String,
    /// How many changes of an item there have been.
    rev: u64,
    entries: BTreeMap<u64, Entry>,
    /// The items by the place of their last change ([`Entry::rev`]).
    by_rev: BTreeMap<u64, u64>,
    /// Those with a time they are due at ([`Entry::due`]), by it.
    due: BTreeSet<(Time, u64)>,
    /// Those no look has ended for.
    never: BTreeSet<u64>,
    /// The works to look at once more though nothing of them changed: a look ended at what they had moved past.
    again: BTreeSet<WorkNumber>,
    /// The place of the latest change of a work a check looked at ([`Driver::works_to_look_at`]).
    seen: u64,
    /// What holds every work at once as the last check found it, which every summary is made from.
    outages: Option<Outages>,
    /// The switch setting used to name who can end waits in the cached summaries.
    architect_answers: bool,
    /// The time at which the pages are to be told to read the items again, where a wait for it is under way: the
    /// earliest time an item is due ([`Entry::due`]).
    waking: Option<Time>,
    /// The levels the entries were worked out at: every summary is worked out again where they change.
    levels: Option<Arc<Levels>>,
}

/// The items the pages read, worked out again only where they changed.
pub struct ItemsCache {
    handle: Handle,
    /// The levels the summaries are made at, as they stand when the cache is checked.
    levels: Box<dyn Fn() -> Arc<Levels> + Send + Sync>,
    bound: u64,
    inner: Mutex<Inner>,
    /// Told each time a look ends.
    looked: tokio::sync::Notify,
    /// How many summaries have been worked out.
    built: AtomicUsize,
    /// What the things for every planner were last gathered as, with what from.
    gathered: Mutex<Option<(Stamp, Gathered)>>,
    /// How many times they have been gathered.
    gathers: AtomicUsize,
    /// How many works' items a check has looked at, which the test of what a read costs reads.
    items_looked: AtomicUsize,
}

impl ItemsCache {
    /// A cache of the items of this loop's driver, whose rounds run at these levels.
    pub fn new(handle: Handle, levels: Levels) -> ItemsCache {
        ItemsCache::bounded(handle, levels, BOUND_MS)
    }

    /// The same, the levels taken from `levels` each time the cache is checked: those that settings put in force while
    /// the engine runs replace.
    pub fn live(handle: Handle, levels: impl Fn() -> Arc<Levels> + Send + Sync + 'static) -> ItemsCache {
        ItemsCache::with_levels(handle, Box::new(levels), BOUND_MS)
    }

    /// The same, keeping what is under way for this many milliseconds.
    pub fn bounded(handle: Handle, levels: Levels, bound: u64) -> ItemsCache {
        let levels = Arc::new(levels);
        ItemsCache::with_levels(handle, Box::new(move || levels.clone()), bound)
    }

    fn with_levels(handle: Handle, levels: Box<dyn Fn() -> Arc<Levels> + Send + Sync>, bound: u64) -> ItemsCache {
        ItemsCache {
            handle,
            levels,
            bound,
            inner: Mutex::new(Inner {
                boot: format!("{:x}", RandomState::new().build_hasher().finish()),
                rev: 0,
                entries: BTreeMap::new(),
                by_rev: BTreeMap::new(),
                due: BTreeSet::new(),
                never: BTreeSet::new(),
                again: BTreeSet::new(),
                seen: 0,
                outages: None,
                architect_answers: false,
                waking: None,
                levels: None,
            }),
            looked: tokio::sync::Notify::new(),
            built: AtomicUsize::new(0),
            gathered: Mutex::new(None),
            gathers: AtomicUsize::new(0),
            items_looked: AtomicUsize::new(0),
        }
    }

    /// How many summaries have been worked out since the cache was made.
    pub fn built(&self) -> usize {
        self.built.load(Ordering::Relaxed)
    }

    /// How many works' items the checks have looked at since the cache was made.
    pub fn looked(&self) -> usize {
        self.items_looked.load(Ordering::Relaxed)
    }

    /// How many times the things for every planner have been gathered since the cache was made.
    pub fn gathers(&self) -> usize {
        self.gathers.load(Ordering::Relaxed)
    }

    /// The place of the latest change of an item.
    pub(crate) fn revision_of_items(&self) -> u64 {
        self.lock().rev
    }

    /// What `gather` gives, kept and given again while it is asked of the same stamp and nothing has come to stand by
    /// time alone since.
    pub(crate) fn gathered(
        &self,
        stamp: Stamp,
        now: Time,
        gather: impl FnOnce() -> Result<Gathered, Failed>,
    ) -> Result<Gathered, Failed> {
        // default: what is kept is whole once it is in, so a poisoned lock is taken over.
        let mut kept = self.gathered.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((of, gathered)) = &*kept
            && *of == stamp
            && gathered.next.is_none_or(|next| now < next)
        {
            return Ok(gathered.clone());
        }
        let gathered = gather()?;
        self.gathers.fetch_add(1, Ordering::Relaxed);
        *kept = Some((stamp, gathered.clone()));
        Ok(gathered)
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        // Each entry is whole once it is in.
        // default: each entry is whole once it is in, so a poisoned lock is taken over.
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Checks the items against the driver, as the loop's read does: only those that may say otherwise than at the
    /// last check ([`Driver::works_to_look_at`]), unless what every summary is made from changed. It works out again
    /// each whose inputs changed, and starts the looks at the repositories that are due. It reads nothing but the
    /// driver and the cache, and runs on the loop. A look is marked as under way and started together, here, so that a
    /// read the page gave up after the loop ran this leaves no item marked with no look under way.
    pub(crate) fn check(self: &Arc<Self>, driver: &Driver, now: Time, bar: Option<u64>) -> Result<Checked, Broken> {
        let at_once = driver.at_once();
        let outages = Outages::of(&at_once);
        let mut inner = self.lock();
        let levels = (self.levels)();
        let everything_changed = inner.outages.as_ref() != Some(&outages) || inner.levels.as_deref() != Some(&*levels);
        let architect_answers = driver.architect_answers();
        let wait_makers_changed = inner.architect_answers != architect_answers;
        let mut every: Option<EveryWork> = None;
        // The items as they stand among the others, read once for every item's hold.
        let standings = driver.standings();
        let (mut numbers, seen) = driver.works_to_look_at(inner.seen);
        numbers.extend(inner.again.iter().copied());
        let due = (inner.due.iter()).take_while(|(due, _)| now >= *due);
        let named = bar.into_iter().chain(due.map(|(_, item)| *item).collect::<Vec<_>>());
        numbers.extend(named.filter_map(|item| Some(inner.entries.get(&item)?.number)));
        let every_work = everything_changed || wait_makers_changed;
        let looked_at: Box<dyn Iterator<Item = driver::Listed<'_>>> = match every_work {
            true => Box::new(driver.works()),
            false => Box::new(numbers.iter().filter_map(|number| driver.work_listed(*number))),
        };
        for listed in looked_at {
            let Some(of) = Shown::of(driver, &listed) else {
                continue;
            };
            self.items_looked.fetch_add(1, Ordering::Relaxed);
            let (number, item) = (listed.head.number, listed.item.number.0);
            let moments = match &of {
                Shown::Whole(kept) => kept.work.moments.len(),
                Shown::Ended(_, ended) => ended.moments,
            };
            let key = Inputs::of(
                driver,
                number,
                listed.item.number,
                moments,
                listed.item.changes().len(),
                (&at_once, &standings),
            );
            let stale = match inner.entries.get(&item) {
                None => true,
                Some(entry) => {
                    everything_changed
                        || entry.key != key
                        || (wait_makers_changed && !entry.given.work.waits.is_empty())
                        || (bar == Some(item)
                            && entry.live_bar
                            && (now.0.saturating_sub(entry.built_at.0) >= self.bound
                                || (entry.given.work.bar.is_empty() && now > entry.built_at)))
                        || entry.due.is_some_and(|due| now >= due)
                }
            };
            if stale {
                let every = every.get_or_insert_with(|| EveryWork::with(driver, &at_once));
                let base = Item::of_listed(&of, driver, every, &levels, now);
                // A work whose state or summary cannot be worked out is given as such; saying why here, where the entry
                // is worked out and not where it is read, says it once for each time it is worked out.
                if let Now::Broken { words } = &base.work.now {
                    engine_log::say!("{number} cannot be shown as it is: {words}");
                }
                let live_bar = match &of {
                    Shown::Whole(kept) => {
                        kept.on.installed()
                            && !matches!(
                                base.work.now,
                                Now::Merged { .. }
                                    | Now::Cancelled { .. }
                                    | Now::Completed { .. }
                                    | Now::Fault { .. }
                                    | Now::Broken { .. }
                            )
                            && (!kept.work.records.rounds.is_empty()
                                || driver.tally(number).is_some_and(|tally| tally.first_let_on().is_some())
                                || decide::first_let_go_on(&kept.flow.flow, &kept.work.records).is_some())
                    }
                    Shown::Ended(..) => false,
                };
                self.built.fetch_add(1, Ordering::Relaxed);
                let (looked, looking, rev, old) = match inner.entries.remove(&item) {
                    Some(entry) => {
                        if let Some(due) = entry.due {
                            inner.due.remove(&(due, item));
                        }
                        (entry.looked, entry.looking, entry.rev, Some(entry.json))
                    }
                    None => (LastLook::Never, false, 0, None),
                };
                let mut entry = Entry {
                    number,
                    key,
                    built_at: now,
                    due: (driver.spent_lately(number, now)).and_then(|lately| lately.until),
                    live_bar,
                    pull: base.work.pull.clone(),
                    given: Arc::new(base),
                    looked,
                    looking,
                    json: String::new(),
                    rev,
                };
                let json = write_out(&mut entry)?;
                if old.as_ref() != Some(&json) {
                    inner.rev += 1;
                    inner.by_rev.remove(&entry.rev);
                    entry.rev = inner.rev;
                    inner.by_rev.insert(entry.rev, item);
                }
                entry.json = json;
                if let Some(due) = entry.due {
                    inner.due.insert((due, item));
                }
                if matches!(entry.looked, LastLook::Never) {
                    inner.never.insert(item);
                }
                inner.entries.insert(item, entry);
            }
            let Some(entry) = inner.entries.get_mut(&item) else {
                continue;
            };
            let old = match &entry.looked {
                LastLook::Never => true,
                LastLook::Failed { moments: seen, .. } | LastLook::Looked { moments: seen, .. } => *seen != moments,
            };
            if old
                && !entry.looking
                && let Some(of) = asked(driver, &as_worked_out(entry).work)
            {
                entry.looking = true;
                self.look(item, moments, of);
            }
        }
        inner.seen = seen;
        inner.again.clear();
        let checked = Checked {
            never: inner.never.iter().copied().collect(),
        };
        inner.outages = Some(outages);
        inner.levels = Some(levels);
        inner.architect_answers = architect_answers;
        let due = inner.due.first().map(|(due, _)| *due);
        if let Some(due) = due
            && inner.waking.is_none_or(|waking| due < waking)
        {
            inner.waking = Some(due);
            self.wake(due, due.0.saturating_sub(now.0));
        }
        Ok(checked)
    }

    /// Tells the pages to read the items again once this many milliseconds have passed, at the time `due`, when an
    /// item changes with nothing recorded ([`Entry::due`]): the read works it out again. A later wait for an earlier
    /// time stands in for this one, which then tells the pages nothing.
    fn wake(self: &Arc<Self>, due: Time, in_ms: u64) {
        let cache = self.clone();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(in_ms)).await;
            let ours = {
                let mut inner = cache.lock();
                let ours = inner.waking == Some(due);
                if ours {
                    inner.waking = None;
                }
                ours
            };
            if ours {
                cache.handle.items_changed();
            }
        });
    }

    /// Starts a look at this item's work, off the loop, which was asked as the work stood after this many things had
    /// happened to it, and gives what comes of it to the item: the pages are told where it is not what it was.
    fn look(self: &Arc<Self>, item: u64, moments: usize, of: OfWork) {
        let cache = self.clone();
        tokio::spawn(async move {
            let said = (cache.handle.seen(vec![of]).await.pop())
                .unwrap_or_else(|| Err("nothing came of the look".to_string()));
            cache.ended(item, moments, said);
        });
    }

    /// Takes the end of the look at this item's work, which was asked as the work stood after this many things had
    /// happened to it. The pages are told where what they are given changed, and where the work has moved since the
    /// look was asked: the look is then of what the work was, a read starts the look of what it is, and a page that was
    /// told nothing would not read again to have it started.
    fn ended(&self, item: u64, moments: usize, said: Result<Seen, String>) {
        let (changed, moved) = {
            let mut inner = self.lock();
            let mut entry = match inner.entries.remove(&item) {
                Some(entry) => entry,
                None => return,
            };
            entry.looking = false;
            let moved = entry.key.moments != moments;
            entry.looked = match said {
                Ok(seen) => LastLook::Looked { moments, seen },
                Err(why) => LastLook::Failed { moments, why },
            };
            // An item that cannot be written out is not kept: the pages are told it changed, and the read they make
            // works it out again, where a failed write is the read's failure, said to the page (as in `fresh`).
            let changed = match write_out(&mut entry) {
                Ok(json) => {
                    let changed = json != entry.json;
                    if changed {
                        inner.rev += 1;
                        inner.by_rev.remove(&entry.rev);
                        entry.rev = inner.rev;
                        inner.by_rev.insert(entry.rev, item);
                        entry.json = json;
                    }
                    inner.never.remove(&item);
                    if moved {
                        inner.again.insert(entry.number);
                    }
                    inner.entries.insert(item, entry);
                    changed
                }
                // default: an item that cannot be written out is not kept: the pages are told it changed, and the read
                // they make says the failure.
                Err(_) => {
                    inner.by_rev.remove(&entry.rev);
                    inner.never.remove(&item);
                    inner.again.insert(entry.number);
                    true
                }
            };
            (changed, moved)
        };
        self.looked.notify_waiters();
        if changed || moved {
            self.handle.items_changed();
        }
    }

    /// Waits until a look has ended for each of these items.
    pub(crate) async fn waited_for(&self, items: &[u64]) {
        loop {
            let notified = self.looked.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            let waiting = {
                let inner = self.lock();
                items.iter().any(|item| {
                    inner
                        .entries
                        .get(item)
                        .is_some_and(|entry| matches!(entry.looked, LastLook::Never))
                })
            };
            if !waiting {
                return;
            }
            notified.await;
        }
    }

    /// Checks the items against the driver on the loop, which starts the looks that are due, and waits for the first
    /// look at each item that has had none.
    async fn fresh(self: &Arc<Self>, bar: Option<u64>) -> Result<(), Failure> {
        let cache = self.clone();
        let checked = (self
            .handle
            .read_at(move |driver, now| cache.check(driver, now, bar))
            .await)
            .map_err(Failure::Refused)?
            .map_err(Failure::Broken)?;
        self.waited_for(&checked.never).await;
        Ok(())
    }

    /// What the pages are given of the items: all of them, as a page that has read none is given them, or those that
    /// changed since the cursor it was given last, as a body of JSON.
    pub(crate) async fn read(self: &Arc<Self>, since: Option<&str>, bar: Option<u64>) -> Result<String, Failure> {
        self.fresh(bar).await?;
        let inner = self.lock();
        let after = since.and_then(|cursor| {
            let (boot, rev) = cursor.split_once('.')?;
            // default: a cursor that is not this engine's gives everything, and the answer says so with `full`.
            let rev: u64 = rev.parse().ok()?;
            (boot == inner.boot && rev <= inner.rev).then_some(rev)
        });
        let changed: Vec<&str> = match after {
            None => inner.entries.values().map(|entry| entry.json.as_str()).collect(),
            Some(after) => {
                // In the order of the items' numbers, as the whole list is.
                let items: BTreeSet<u64> = (inner.by_rev.range(after + 1..)).map(|(_, item)| *item).collect();
                (items.iter())
                    .filter_map(|item| inner.entries.get(item))
                    .map(|entry| entry.json.as_str())
                    .collect()
            }
        };
        let outage = inner.outages.as_ref().and_then(|outages| outages.agents.as_ref());
        let cursor = format!("{}.{}", inner.boot, inner.rev);
        let again = bar.is_none_or(|item| inner.entries.get(&item).is_some_and(|entry| entry.live_bar));
        Ok(format!(
            "{{\"cursor\":{},\"full\":{},\"items\":[{}],\"outage\":{},\"againAfterMs\":{}}}",
            quoted(&cursor),
            after.is_none(),
            changed.join(","),
            serde_json::to_string(&outage).map_err(|e| Failure::Broken(Broken(e.to_string())))?,
            if again {
                self.bound.to_string()
            } else {
                "null".to_string()
            },
        ))
    }

    /// One item as the pages are given it, as the last check against the driver left it ([`ItemsCache::check`]), with no
    /// wait for a look at a repository.
    pub(crate) fn item(&self, item: u64) -> Option<Arc<Item>> {
        self.lock().entries.get(&item).map(|entry| entry.given.clone())
    }

    /// Every item, as the pages are given them whole.
    pub(crate) async fn all(self: &Arc<Self>) -> Result<Items, Failure> {
        self.fresh(None).await?;
        let inner = self.lock();
        Ok(Items {
            items: inner.entries.values().map(|entry| Item::clone(&entry.given)).collect(),
            outage: inner.outages.as_ref().and_then(|outages| outages.agents.clone()),
        })
    }

    /// The work of this item in brief, as the items give it, after the driver was checked ([`ItemsCache::check`]) and
    /// the first look at the work, if none had ended, did.
    pub(crate) async fn summary(&self, item: u64) -> Option<Summary> {
        self.waited_for(&[item]).await;
        let inner = self.lock();
        inner.entries.get(&item).map(|entry| entry.given.work.clone())
    }

    pub(crate) fn base_summary(&self, item: u64) -> Option<Summary> {
        self.lock().entries.get(&item).map(|entry| as_worked_out(entry).work)
    }
}

/// The item as [`Item::of`] gave it, with no lines of what git says.
fn as_worked_out(entry: &Entry) -> Item {
    let mut item = Item::clone(&entry.given);
    item.work.pull = entry.pull.clone();
    item.work.changed = None;
    item.work.look_failed = None;
    item
}

/// The item as the pages are given it: as it was worked out, with the lines the last look found where it ended well,
/// and why it could not where it failed.
fn shown(entry: &Entry) -> Item {
    let mut item = as_worked_out(entry);
    match &entry.looked {
        LastLook::Looked { seen, .. } => item.work.saw(seen.clone()),
        LastLook::Failed { why, .. } => item.work.look_failed(why.clone()),
        LastLook::Never => {}
    }
    item
}

/// Makes the item as the pages are given it now ([`Entry::given`]), and writes it out.
fn write_out(entry: &mut Entry) -> Result<String, Broken> {
    entry.given = Arc::new(shown(entry));
    serde_json::to_string(&*entry.given).map_err(|e| Broken(e.to_string()))
}

/// A text as a JSON string.
fn quoted(text: &str) -> String {
    // default: a string cannot fail to be written as JSON, so the default text is never taken.
    serde_json::to_string(text).unwrap_or_else(|_| "\"\"".to_string())
}
