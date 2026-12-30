//! The works of a lot, which the driver lists in each of them in order (crate `driver`, module `lot`): their checks make
//! one commit each, each on the one before it, the first on main, and the host judges the last alone, with the commits
//! before it where it fails, and then the whole check on the last commit before the first that fails
//! ([`crate::host::Host::complete`]). The works a passing verdict names, the lot or those before its first failing work,
//! merge together, by one push. Each work's round takes its own step, in the
//! lot's order, and waits for what the lot as a whole comes to: no round asks anything of another. What the rounds of a
//! lot's check share, and apart from it what the rounds of its merge share, is kept in memory, by the list, while any of
//! those rounds is under way ([`Lots`]): a check made again, as after main moved, shares nothing with a merge of the check
//! before it whose round has not ended yet. The driver gives the rounds of a lot's check only together: where one is to
//! run while another work of the lot is past its check, it writes the list anew, which checks every work of the lot
//! again, and a round of a new check of the same list begins only once each round of the check before has ended (crate
//! `driver`, `Driver::keeping_check`). So what a round waits for, another round under way gives, and nothing a round
//! reads of what is shared is of another check. Rounds given again together, as after the engine started again before
//! the lot's verdict, find it all again, as each commit is made of the same and each run of the host is named by the
//! round that asks for it.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use decide::BlockId;
use flow::Compiled;
use store::WorkNumber;
use tokio::sync::Notify;
use work::Work;

use crate::held::Stop;
use crate::host::{Asking, Failed, LotEntry, LotVerdict, Pushed, Ready, Verdict};

/// The list of the lot the work is checked and merged in, as the latest version of the flow's block of the driver's
/// source says it, and that block; none where the flow has no such block, or none was written into the work, and the
/// work is checked and merged alone.
pub(crate) fn list_of(flow: &Compiled, work: &Work) -> Result<Option<(BlockId, Vec<WorkNumber>)>, String> {
    let Some((block, declared)) = driver::lot::block_of(flow) else {
        return Ok(None);
    };
    let Some(latest) = decide::latest_version(&work.records, block, None) else {
        return Ok(None);
    };
    let content = work.content(block, latest)?;
    Ok(content.and_then(|content| Some((block.clone(), driver::lot::read(declared, &content)?))))
}

/// What the rounds of the lots under way share, by the act and the list of each: each is kept while a round of it holds
/// it. Beside them, the merges the host held, which outlast the round that met the hold.
#[derive(Default)]
pub(crate) struct Lots {
    gathers: Mutex<Vec<Shared>>,
    holds: Arc<Mutex<Vec<Hold>>>,
}

/// What the rounds of one act of one lot share, kept while a round of it holds it.
struct Shared {
    act: Act,
    list: Vec<WorkNumber>,
    gather: Weak<Gather>,
}

/// The act whose rounds of a lot share what they come to: the check's and the merge's share nothing, so that what one
/// check of a lot found is never read by the next, made where main moved, while the merge of the first is still under
/// way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Act {
    Check,
    Merge,
}

/// The place of the work in the lot of this list, the first being 0, where the list holds it among others; 0 where there
/// is no list or it holds the work alone: how many commits of the works before it its commit is made on.
pub(crate) fn beneath(list: Option<&[WorkNumber]>, work: WorkNumber) -> usize {
    (list.filter(|list| list.len() > 1))
        .and_then(|list| list.iter().position(|listed| *listed == work))
        // default: a work no list of others holds is checked alone, its commit made on main's head.
        .unwrap_or(0)
}

/// A merge of a work of a lot that the host held as it was made ready: kept until the work's merge is tried again, so
/// that a round of the lot that comes to wait for it after the held round ended ends held too, and waits as long.
#[derive(Clone, Debug)]
struct Hold {
    list: Vec<WorkNumber>,
    at: usize,
    failed: Failed,
}

impl Hold {
    /// The work whose merge is held.
    fn work(&self) -> Option<WorkNumber> {
        self.list.get(self.at).copied()
    }
}

impl Lots {
    /// Where the work stands in the lot of this list as a round of the act takes its step, where the list holds it among
    /// others; none where there is no list, or it holds the work alone, which is checked and merged by itself.
    pub(crate) fn place(&self, act: Act, list: Option<&[WorkNumber]>, work: WorkNumber) -> Option<InLot> {
        let list = list.filter(|list| list.len() > 1)?;
        let at = list.iter().position(|listed| *listed == work)?;
        Some(InLot {
            list: list.to_vec(),
            at,
            gather: self.of(act, list),
            holds: self.holds.clone(),
        })
    }

    /// What tells the rounds of the check of the lot of this list that the work's merge is on main. It takes what they
    /// share only as it is called: a merge's round that held it all along would have a check made again on the same list
    /// read what the check before it came to.
    pub(crate) fn landing_of(&self, list: Option<&[WorkNumber]>, work: WorkNumber) -> impl Fn() + Send + Sync {
        move || {
            if let Some(checking) = self.place(Act::Check, list, work) {
                checking.merged();
            }
        }
    }

    /// What the rounds of the act of the lot of this list share: the one kept where a round of it holds it, else a new
    /// one.
    fn of(&self, act: Act, list: &[WorkNumber]) -> Arc<Gather> {
        let mut gathers = lock(&self.gathers);
        gathers.retain(|shared| shared.gather.strong_count() > 0);
        if let Some(gather) = (gathers.iter())
            .find(|shared| shared.act == act && shared.list == list)
            .and_then(|shared| shared.gather.upgrade())
        {
            return gather;
        }
        let gather = Arc::new(Gather::default());
        gathers.push(Shared {
            act,
            list: list.to_vec(),
            gather: Arc::downgrade(&gather),
        });
        gather
    }
}

/// The flag the whole check of the lot's last commit sets as it fails: the round's stop is given it, to set, and the
/// round reads it. The rounds of one lot's check hold the same one; a work in no lot has one of its own.
pub(crate) fn failed_whole(in_lot: Option<&InLot>, stop: &mut Stop) -> Arc<AtomicBool> {
    // default: a work in no lot shares the failure with no other round.
    let failed = in_lot.map_or_else(Arc::default, |lot| lot.gather.failed_whole.clone());
    stop.tells_failed(failed.clone());
    failed
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    // default: what is kept stays whole whatever panicked while it was held: each change is one assignment.
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What the rounds of one lot share, and what tells them it changed.
#[derive(Default)]
pub(crate) struct Gather {
    state: Mutex<State>,
    changed: Notify,
    pub(crate) prefixes: Arc<crate::host::prefix::Checks>,
    /// Set once the whole check of the lot's last commit failed, before the search for the work that fails it.
    pub(crate) failed_whole: Arc<AtomicBool>,
}

/// What the rounds of a lot have come to, by each work's place in the list, the first being 0.
#[derive(Default)]
pub(crate) struct State {
    /// The head of main the lot is checked against, as the first round to read it read it.
    pub(crate) main: Option<String>,
    /// Each work's entry, made when its check makes its commit on the one before it.
    pub(crate) entries: BTreeMap<usize, LotEntry>,
    pub(super) recovery: super::recovery::Gathered,
    /// What each work's early run is of, where it has one, by the work's place.
    pub(crate) early: BTreeMap<usize, crate::host::Early>,
    /// What the host found of the lot's commits, and the work and asking its search's runs were asked for by.
    pub(crate) judged: Option<LotVerdict>,
    pub(crate) searched: Option<(WorkNumber, Asking)>,
    /// What came of judging the works before the first that fails, once their last work's round has: the whole check's
    /// verdict on its commit, or none where that commit was not judged by it.
    pub(crate) completed: Option<Option<Verdict>>,
    /// The places of the works whose merge the lot's merge rounds know to be on main.
    pub(crate) merged: BTreeSet<usize>,
    /// The landings of the lot's merges tried, the one under way last: a merge's round joins the last, or begins one
    /// where the last has come to its end.
    pub(crate) landings: Vec<Landing>,
    /// Where the host held a work's merge as it was made ready: the work's place, and what held it, which each round
    /// that waits for that merge ends with. Its own round takes it away as it is tried again.
    pub(crate) held: Option<(usize, Failed)>,
}

/// One landing of a lot's merges: each made ready, each request kept, then one push.
#[derive(Default)]
pub(crate) struct Landing {
    /// Each work's merge, ready to land with the others.
    pub(crate) ready: BTreeMap<usize, Ready>,
    /// Whether the engine kept each work's request to merge, which is sent only once every work's is kept.
    pub(crate) kept: BTreeMap<usize, bool>,
    /// Whether the lot's last round holds the repository and makes the push.
    pub(crate) sent: bool,
    /// How the landing ended, once it has.
    pub(crate) ended: Option<Landed>,
}

/// Held by the round that judges the works before the first failing one: where it ends with nothing said, the lot's other
/// rounds are told that commit was not judged, so that none waits for it.
pub(crate) struct Completing<'g>(pub(crate) &'g Gather);

impl Drop for Completing<'_> {
    fn drop(&mut self) {
        self.0.set(|shared| {
            shared.completed.get_or_insert(None);
        });
    }
}

/// How a landing of a lot's merges ended.
#[derive(Clone, Debug)]
pub(crate) enum Landed {
    /// The engine did not keep the request of the work at this place: no push was made.
    Unkept(usize),
    /// Main moved to this head since the lot was checked, as a work's merge found it as it was made ready: no work of the
    /// lot lands on it, and each is checked again.
    Moved(String),
    /// The one push answered so, or did not say, as the failure says.
    Pushed(Result<Pushed, Failed>),
}

impl Gather {
    /// A work's merge found main moved to this head as it was made ready: the landing under way ends so, and each round
    /// that waits in it ends as moved too, which its merge would find as well. A round that makes its merge ready after
    /// this finds main moved by itself.
    pub(crate) fn moved(&self, main: &str) {
        self.set(|shared| {
            if let Some(landing) = shared.landings.last_mut().filter(|landing| landing.ended.is_none()) {
                landing.ended = Some(Landed::Moved(main.to_string()));
            }
        });
    }

    /// Changes what the rounds share, and tells each that waits.
    pub(crate) fn set<T>(&self, change: impl FnOnce(&mut State) -> T) -> T {
        let changed = change(&mut lock(&self.state));
        self.changed.notify_waiters();
        changed
    }

    /// Reads what the rounds share as it stands.
    pub(crate) fn read<T>(&self, read: impl FnOnce(&State) -> T) -> T {
        read(&lock(&self.state))
    }

    /// Waits until what the rounds share gives something, and gives it; none where the round is to stop first.
    pub(crate) async fn when<T>(&self, stop: &Stop, give: impl Fn(&State) -> Option<T>) -> Option<T> {
        tokio::select! {
            given = self.until(give) => Some(given),
            () = stop.told() => None,
        }
    }

    /// Waits until what the rounds share gives something, whatever stops the round, and gives it.
    pub(crate) async fn until<T>(&self, give: impl Fn(&State) -> Option<T>) -> T {
        loop {
            let changed = self.changed.notified();
            tokio::pin!(changed);
            // Told of a change from here on, before what is shared is read, so that no change between is missed.
            changed.as_mut().enable();
            if let Some(given) = give(&lock(&self.state)) {
                return given;
            }
            changed.await;
        }
    }
}

/// A round's place in a landing of its lot's merges, which it joined with its merge ready. A round that leaves the
/// landing before it says that its request was kept (stopped, failed, or dropped at its limit) ends the landing
/// unkept, so that no push is made without its request and no other round waits for it; one that leaves it while it
/// pushes ends it with a failure that says nothing of whether the push landed, which the next rounds read on main.
pub(crate) struct Joined<'g> {
    gather: &'g Gather,
    at: usize,
    /// The landing's place among the lot's landings.
    pub(crate) landing: usize,
    step: Step,
}

/// How far a round has come in its landing.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Ready,
    Kept,
    Pushing,
    Done,
}

impl<'g> Joined<'g> {
    /// Joins the landing under way with the work's merge ready, or begins one where the last has ended.
    pub(crate) fn of(gather: &'g Gather, at: usize, ready: Ready) -> Joined<'g> {
        let landing = gather.set(|shared| {
            if shared.landings.last().is_none_or(|landing| landing.ended.is_some()) {
                shared.landings.push(Landing::default());
            }
            let landing = shared.landings.len() - 1;
            shared.landings[landing].ready.insert(at, ready);
            landing
        });
        Joined {
            gather,
            at,
            landing,
            step: Step::Ready,
        }
    }

    /// The engine kept the work's request.
    pub(crate) fn kept(&mut self) {
        let (at, landing) = (self.at, self.landing);
        self.gather.set(|shared| shared.landings[landing].kept.insert(at, true));
        self.step = Step::Kept;
    }

    /// The round makes the lot's push.
    pub(crate) fn pushing(&mut self) {
        self.step = Step::Pushing;
    }

    /// The round holds the repository and sends the push now.
    pub(crate) fn sending(&self) {
        let landing = self.landing;
        self.gather.set(|shared| shared.landings[landing].sent = true);
    }

    /// The push answered so, which ends the landing for every round of it.
    pub(crate) fn pushed(&mut self, pushed: Result<Pushed, Failed>) -> Landed {
        let (landing, ended) = (self.landing, Landed::Pushed(pushed));
        self.gather
            .set(|shared| shared.landings[landing].ended = Some(ended.clone()));
        self.step = Step::Done;
        ended
    }
}

impl Drop for Joined<'_> {
    fn drop(&mut self) {
        let (at, landing) = (self.at, self.landing);
        let ended = match self.step {
            Step::Ready => Landed::Unkept(at),
            Step::Pushing => Landed::Pushed(Err(Failed::passing(
                "the round that pushed the lot ended before the push answered, which says nothing of whether it landed",
            ))),
            Step::Kept | Step::Done => return,
        };
        self.gather.set(|shared| {
            let landing = &mut shared.landings[landing];
            if self.step == Step::Ready {
                landing.kept.entry(at).or_insert(false);
            }
            landing.ended.get_or_insert(ended);
        });
    }
}

/// Where a work stands in its lot, as its round of the check takes its step: the lot's list, the work's place in it, and
/// what the lot's rounds share.
pub(crate) struct InLot {
    pub(crate) list: Vec<WorkNumber>,
    pub(crate) at: usize,
    pub(crate) gather: Arc<Gather>,
    holds: Arc<Mutex<Vec<Hold>>>,
}

impl InLot {
    /// The work's merge is tried again: what held it before, in this lot or another, holds the lot no more.
    pub(crate) fn unhold(&self) {
        let work = self.list.get(self.at).copied();
        lock(&self.holds).retain(|hold| hold.work() != work);
        let at = self.at;
        self.gather.set(|shared| {
            if shared.held.as_ref().is_some_and(|(by, _)| *by == at) {
                shared.held = None;
            }
        });
    }

    /// The host held the work's merge, for this: each round of the lot that waits for it ends held as well, those that
    /// wait now and those that come to wait before the work's merge is tried again.
    pub(crate) fn hold(&self, failed: &Failed) {
        let work = self.list.get(self.at).copied();
        let mut holds = lock(&self.holds);
        holds.retain(|hold| hold.work() != work);
        holds.push(Hold {
            list: self.list.clone(),
            at: self.at,
            failed: failed.clone(),
        });
        drop(holds);
        let held = (self.at, failed.clone());
        self.gather.set(|shared| shared.held = Some(held));
    }

    /// Takes into what the lot's rounds share a hold of another work's merge of this lot that a round which has ended
    /// met, so that the round about to wait ends held at once.
    pub(crate) fn take_holds(&self) {
        let at = self.at;
        let found = (lock(&self.holds).iter())
            .find(|hold| hold.list == self.list && hold.at != at)
            .map(|hold| (hold.at, hold.failed.clone()));
        if let Some(found) = found {
            self.gather.set(|shared| {
                shared.held.get_or_insert(found);
            });
        }
    }

    /// The work's merge is on main, which the rounds of the lot's check are told.
    pub(crate) fn merged(&self) {
        let at = self.at;
        self.gather.set(|shared| {
            shared.merged.insert(at);
        });
    }

    /// Whether the work is the lot's last, whose round asks for the lot's verdict and makes its push.
    pub(crate) fn last(&self) -> bool {
        self.at + 1 == self.list.len()
    }

    /// The lot's works, as the engine writes their numbers, in order, joined by `between`.
    pub(crate) fn works(&self, between: &str) -> String {
        self.first_works(self.list.len(), between)
    }

    /// [`InLot::works`], the first `count` of them.
    pub(crate) fn first_works(&self, count: usize, between: &str) -> String {
        let works: Vec<String> = self.list.iter().take(count).map(WorkNumber::to_string).collect();
        works.join(between)
    }
}

/// What the lot's verdict says of the work at this place: it passed with the lot, it is held with it, it is the first
/// that failed (with the verdict on its commit), or it waits, as another failed first and the list is to change.
pub(crate) enum Share {
    Passed(Verdict),
    Held(Verdict),
    Failed(Verdict),
    Waits,
}

impl LotVerdict {
    /// How the lot of these works, in order, came out by the verdict, as the work's records keep it.
    pub(crate) fn outcome(&self, works: &[u64]) -> work::LotOutcome {
        match &self.red {
            Some((red, _)) => work::LotOutcome::Failed {
                // default: the place of the first commit that fails is a place of the lot, which made it.
                red: works.get(*red).copied().unwrap_or_default(),
            },
            None if self.last.failed.is_none() && self.last.held.is_some() => work::LotOutcome::Held,
            None => work::LotOutcome::Passed,
        }
    }

    /// What the lot's verdict says of the work at this place in it.
    pub(crate) fn share(&self, at: usize) -> Share {
        match &self.red {
            Some((red, verdict)) if *red == at => Share::Failed(verdict.clone()),
            Some(_) => Share::Waits,
            None if self.last.failed.is_none() && self.last.held.is_some() => Share::Held(self.last.clone()),
            None => Share::Passed(self.last.clone()),
        }
    }
}
