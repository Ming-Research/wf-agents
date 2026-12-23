//! The accounts the agents' program may run under, as the store keeps them: each a name the owner gives, whose token is
//! kept outside the engine, added, removed and taken by the owner as the one the agents run under. They are the
//! engine's own state, as the switches are: the driver reads them as it opens and changes them as the owner acts, and the
//! page asks the driver.
//!
//! An account belongs to the agents' program the owner added it for. There is one account in use, of whichever program:
//! the latest taken that has not been removed since, and the program of the rounds of work pinned to no account is the
//! program that account was added for ([`Accounts::in_use_program`], decision `the-program-follows-the-account-in-use`).
//! The program runs under no credential but the owner's accounts (decision no-default-credential). With none in use,
//! a round, a ping or a fork that needs it is handed out all the same, and fails as its token cannot be given. A try of
//! a round records the account it ran under by its name, apart from the directory of the program's settings it ran
//! with; a try kept before accounts were, none.

use std::collections::{BTreeMap, BTreeSet};

use store::{AccountAct, AccountKind, AccountRecord, AccountTaker};
use work::Time;

#[cfg(test)]
use crate::outage::Limit;

/// The accounts, as the records the store keeps of them say, and the agents' programs the engine can run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Accounts {
    /// Every record of every program, in the order they were kept.
    all: decide::List<AccountRecord>,
    /// When the account in use changed, pointing into `all`. A backwards clock leaves an unknown interval until
    /// it reaches the latest recorded take again. Then the last take in record order holds.
    taken: BTreeMap<Time, Option<usize>>,
    added: BTreeMap<String, BTreeSet<Time>>,
    current: decide::Map<String, Current>,
    current_takes: BTreeSet<usize>,
    /// The agents' programs the engine can run, by their names: those the settings give a table of that the engine's
    /// binary registers. An account of another program is held, and can be the one in use, but the engine moves to none.
    runnable: BTreeSet<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Current {
    added: Option<usize>,
    held: bool,
    taken: Option<usize>,
}

/// An account handed to a carrier, with the credential kind and program from its addition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Account {
    pub name: String,
    pub kind: AccountKind,
    pub program: String,
    /// Which live addition of this name the call uses, within this engine launch.
    pub addition: Option<usize>,
}

/// Why a command of a session runs under the account in use and not the one the session's last try ran under, whose
/// cache holds the session: that one was removed, by its name; the try ran under none; or that one is at its usage
/// limit, by its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Instead {
    Removed(String),
    NoAccount,
    AtLimit(String),
}

/// The accounts a fork can use, as they stood when requested.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SessionAccounts {
    pub preferred: Option<Account>,
    pub instead: Option<Instead>,
    pub fallback: Option<Account>,
    pub resets: Option<Time>,
}

impl SessionAccounts {
    /// The first account to try, and the reason for using it in place of the session's account.
    pub fn first(&self, now: Time) -> (Option<&Account>, Option<Instead>) {
        if let (Some(preferred), Some(fallback)) = (&self.preferred, &self.fallback)
            && self.resets.is_some_and(|resets| resets > now)
        {
            return (Some(fallback), Some(Instead::AtLimit(preferred.name.clone())));
        }
        (self.preferred.as_ref(), self.instead.clone())
    }
}

/// An account that has been added and not removed since: its name, when it was added, what its credential is, the
/// agents' program the owner added it for, and whether it is open to moves, which is whether the engine may take it at a
/// usage limit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Live {
    pub name: String,
    pub added: Time,
    pub kind: AccountKind,
    pub program: String,
    pub open_to_moves: bool,
}

/// An account whose latest record is a removal: its name, what its credential was and the program it was added for, which
/// is what its credential is let go of by.
pub type Removed = (String, AccountKind, String);

/// A change of the account the agents run under: when an account was taken, which account the agents ran under before,
/// which was taken, who took it, and, of one the engine took at a usage limit, when the usage limit of the account it
/// left resets, where that was said and is still to come.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moved {
    pub at: Time,
    pub from: Option<String>,
    pub to: String,
    pub by: AccountTaker,
    pub left_resets: Option<Time>,
    pub left_ceiling: Option<store::CeilingReason>,
}

#[cfg(test)]
thread_local! {
    /// How many account records the reads of the moves looked at on this thread: what a test of what a read costs reads.
    static VISITED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Counts one account record looked at, for the tests that say what a read costs.
fn visited() {
    #[cfg(test)]
    VISITED.with(|visited| visited.set(visited.get() + 1));
}

/// The account the agents run under as of these records: the latest taken that has not been removed since. It is found
/// by one pass back from the end, which stops at that take.
fn in_use_of(records: &[AccountRecord]) -> Option<&str> {
    let mut removed: BTreeSet<&str> = BTreeSet::new();
    for record in records.iter().rev() {
        visited();
        match record.what {
            AccountAct::Removed => {
                removed.insert(&record.name);
            }
            AccountAct::Taken if !removed.contains(record.name.as_str()) => return Some(&record.name),
            AccountAct::Taken | AccountAct::Added | AccountAct::OpenedToMoves | AccountAct::ClosedToMoves => {}
        }
    }
    None
}

/// Whether this act is one that marks an account open or closed to moves, or adds it, which is open.
fn marks(what: AccountAct) -> bool {
    matches!(
        what,
        AccountAct::Added | AccountAct::OpenedToMoves | AccountAct::ClosedToMoves
    )
}

/// Why a name is no account's name, in words; none where it is one: small letters, digits and dashes, beginning with a
/// letter or a digit, so that it is safe in the line that keeps its token.
pub fn name_fault(name: &str) -> Option<String> {
    let first = name.chars().next();
    let shaped = first.is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && (name.chars()).all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    (!shaped).then(|| {
        format!(
            "{name:?} is no account's name: a name is small letters, digits and dashes, beginning with a letter or a \
             digit"
        )
    })
}

/// Why a text pasted as a token is none, in words that hold nothing of it; none where it may be one: some text, with no
/// space and no control character, as every token the agents' program makes is.
pub fn token_fault(token: &str) -> Option<String> {
    let shaped = !token.is_empty() && (token.chars()).all(|c| !c.is_whitespace() && !c.is_control());
    (!shaped).then(|| "the token is empty, or holds a space or a control character: copy it again whole".to_string())
}

/// What the credential of an account was, and the program it was added for, as this record that added it says.
fn added_as(record: &AccountRecord) -> (AccountKind, String) {
    // default: the store keeps a kind on every row that adds an account (its CHECK), so a record with none is only one
    // built by hand, whose credential is a token as every earlier one was.
    let kind = record.kind.unwrap_or(AccountKind::Token);
    // default: the store keeps a program on every row that adds an account (its CHECK), so a record with none is only one
    // built by hand, which was added for no program.
    let program = record.program.clone().unwrap_or_default();
    (kind, program)
}

/// What the credential of the account of this name was, and the program it was added for, as the latest of these records
/// added it; none where none did.
fn added_before(records: &[AccountRecord], name: &str) -> Option<(AccountKind, String)> {
    (records.iter().rev())
        .find(|r| r.name == name && r.what == AccountAct::Added)
        .map(added_as)
}

impl Accounts {
    /// The accounts the records say, in the order they were kept, and the agents' programs the engine can run.
    pub fn new<S: AsRef<str>>(records: Vec<AccountRecord>, runnable: &[S]) -> Accounts {
        let mut accounts = Accounts {
            all: decide::List::new(),
            taken: BTreeMap::new(),
            added: BTreeMap::new(),
            current: decide::Map::new(),
            current_takes: BTreeSet::new(),
            runnable: runnable.iter().map(|program| program.as_ref().to_string()).collect(),
        };
        for record in records {
            accounts.push(record);
        }
        accounts
    }

    /// Whether the engine can run this agents' program: the settings give a table of it, and the engine's binary
    /// registers it.
    pub fn runs(&self, program: &str) -> bool {
        self.runnable.contains(program)
    }

    /// Every record of every program, in the order they were kept.
    pub fn every_record(&self) -> &[AccountRecord] {
        &self.all
    }

    /// Returns to the committed records after a failed ceiling edit.
    pub(crate) fn rewind(&mut self, len: usize) {
        if self.all.len() > len {
            let mut records = std::mem::take(&mut self.all);
            records.truncate(len);
            let runnable: Vec<_> = self.runnable.iter().map(String::as_str).collect();
            *self = Self::new(records.into_vec(), &runnable);
        }
    }

    /// Adds a record after the others.
    pub(crate) fn push(&mut self, record: AccountRecord) {
        let position = self.all.len();
        let current = self.current.entry(record.name.clone()).or_default();
        match record.what {
            AccountAct::Taken => {
                if let Some(previous) = current.taken.replace(position) {
                    self.current_takes.remove(&previous);
                }
                self.current_takes.insert(position);
                let at = record.at;
                // default: with no take before it, this take is the latest and the clock did not go back.
                let latest = self.taken.last_key_value().map_or(at, |(&time, _)| time.max(at));
                if at < latest {
                    drop(self.taken.split_off(&at));
                    if self
                        .taken
                        .last_key_value()
                        .is_some_and(|(_, account)| account.is_some())
                    {
                        self.taken.insert(at, None);
                    }
                }
                self.taken.insert(latest, Some(self.all.len()));
            }
            AccountAct::Added => {
                self.added.entry(record.name.clone()).or_default().insert(record.at);
                current.added = Some(position);
                current.held = true;
            }
            AccountAct::Removed => {
                current.held = false;
                if let Some(previous) = current.taken.take() {
                    self.current_takes.remove(&previous);
                }
            }
            _ => {}
        }
        self.all.push(record);
    }

    /// When the owner last took the account of this name, where that take is the latest of it: none where the engine
    /// took it last, or it was never taken since it was added.
    pub(crate) fn owner_took_at(&self, name: &str) -> Option<Time> {
        let record = &self.all[self.current.get(name)?.taken?];
        (record.taker == AccountTaker::Owner).then_some(record.at)
    }

    /// The program of the account of this name that is added and not removed, of whichever program: a name is one
    /// account's, since its credential is kept under the name alone. None where no account of the name is live.
    pub fn holder(&self, name: &str) -> Option<&str> {
        crate::fork_reads::record(|reads| reads.searches += 1);
        let current = self.current.get(name)?;
        let added = current.added.filter(|_| current.held)?;
        crate::fork_reads::record(|reads| reads.accounts += 1);
        self.all[added].program.as_deref()
    }

    /// Identifies this addition of an account for replies made within the launch.
    pub fn addition(&self, name: &str) -> Option<usize> {
        let current = self.current.get(name)?;
        current.added.filter(|_| current.held)
    }

    /// The account the agents run under: the latest taken that has not been removed since, of whichever program; none
    /// where none is, and no agent's call can be made.
    pub fn in_use(&self) -> Option<&str> {
        crate::fork_reads::record(|reads| reads.searches += 1);
        let &position = self.current_takes.last()?;
        crate::fork_reads::record(|reads| reads.accounts += 1);
        Some(self.all[position].name.as_str())
    }

    /// The account selected by then, where the kept takes can place it. The engine refuses to remove the account in use.
    pub(crate) fn in_use_at(&self, at: Time) -> Option<&str> {
        self.taken
            .range(..=at)
            .next_back()
            .and_then(|(_, &i)| i.map(|i| self.all[i].name.as_str()))
    }

    /// Times the selected account changes or becomes unknown.
    pub(crate) fn takes_in(&self, from: Time, until: Time) -> impl Iterator<Item = Time> + '_ {
        self.taken.range(from..=until).map(|(&time, _)| time)
    }

    pub(crate) fn additions_in(&self, name: &str, from: Time, until: Time) -> impl Iterator<Item = Time> + '_ {
        self.added
            .get(name)
            .into_iter()
            .flat_map(move |times| times.range(from..=until).copied())
    }

    pub(crate) fn replaced_since(&self, name: &str, failed: Time, at: Time) -> bool {
        self.added
            .get(name)
            .and_then(|times| times.range(..=at).next_back())
            .is_some_and(|&added| added > failed)
    }

    /// The agents' program of the account in use, which the rounds of work pinned to no account run with; none where no
    /// account is in use.
    pub fn in_use_program(&self) -> Option<&str> {
        self.in_use().and_then(|name| self.holder(name))
    }

    /// The accounts taken at this time or after, newest first, each with the account that was in use before it was
    /// taken and who took it. The records are read back from the end and left at the first made before the time, so
    /// what is read grows with the moves from that time on, not with the records before it; the account in use before
    /// the oldest move read is found by one pass further back, to where it was taken.
    pub fn moves_since(&self, from: Time) -> impl Iterator<Item = Moved> + '_ {
        (self.all.iter().enumerate().rev())
            .inspect(|_| visited())
            .take_while(move |(_, r)| r.at >= from)
            .filter(|(_, r)| r.what == AccountAct::Taken)
            .map(|(i, r)| Moved {
                at: r.at,
                from: in_use_of(&self.all[..i]).map(str::to_string),
                to: r.name.clone(),
                by: r.taker,
                left_resets: r.left_resets,
                left_ceiling: r.left_ceiling.clone(),
            })
    }

    /// The accounts added and not removed since, of every program, in the order they were added.
    pub fn live(&self) -> Vec<Live> {
        let mut live: Vec<Live> = Vec::new();
        for record in &self.all {
            match record.what {
                AccountAct::Added => {
                    let (kind, program) = added_as(record);
                    live.retain(|l| l.name != record.name);
                    live.push(Live {
                        name: record.name.clone(),
                        added: record.at,
                        kind,
                        program,
                        open_to_moves: true,
                    });
                }
                AccountAct::Removed => live.retain(|l| l.name != record.name),
                AccountAct::OpenedToMoves | AccountAct::ClosedToMoves => {
                    if let Some(held) = live.iter_mut().find(|l| l.name == record.name) {
                        held.open_to_moves = record.what == AccountAct::OpenedToMoves;
                    }
                }
                AccountAct::Taken => {}
            }
        }
        live
    }

    /// The accounts added and not removed since for a program the engine can run, in the order they were added, whichever
    /// program each is of, with whether each is open to moves: the engine moves among the ones that are, at a usage
    /// limit.
    pub fn live_runnable(&self) -> Vec<Live> {
        (self.live().into_iter())
            .filter(|live| self.runs(&live.program))
            .collect()
    }

    /// Whether the engine may take the account of this name at a usage limit: the latest of the records that add it and
    /// mark it open or closed to moves says, an account added being open. None where no account of the name is added
    /// and not removed since.
    pub fn open_to_moves(&self, name: &str) -> Option<bool> {
        self.holder(name)?;
        (self.all.iter().rev())
            .find(|r| r.name == name && marks(r.what))
            .map(|r| r.what != AccountAct::ClosedToMoves)
    }

    /// Whether an account of this name is added and not removed since, for whichever program.
    pub fn is_held(&self, name: &str) -> bool {
        self.holder(name).is_some()
    }

    /// Whether an account of this name is added and not removed since for a program the engine can run.
    pub fn is_runnable(&self, name: &str) -> bool {
        self.holder(name).is_some_and(|program| self.runs(program))
    }

    /// The accounts whose latest record is a removal, each with what its credential was and the program it was added for
    /// as it was added: the accounts whose credentials are to be let go of, until they are, whichever program they were
    /// added for.
    pub fn removed(&self) -> Vec<Removed> {
        let mut removed: Vec<Removed> = Vec::new();
        for (i, record) in self.all.iter().enumerate() {
            removed.retain(|(name, _, _)| *name != record.name);
            if record.what == AccountAct::Removed
                && let Some((kind, program)) = added_before(&self.all[..i], &record.name)
            {
                removed.push((record.name.clone(), kind, program));
            }
        }
        removed
    }

    /// What the credential of the account of this name is, as it was added, the latest time it was, for whichever
    /// program it was added; none where none of the name was ever added. An account removed is still known by what its
    /// credential was, which is what is let go of.
    pub fn kind_of(&self, name: &str) -> Option<AccountKind> {
        let added = self.current.get(name)?.added?;
        Some(added_as(&self.all[added]).0)
    }

    /// The program the account of this name was added for, the latest time it was; none where none of the name was ever
    /// added. An account removed is still known by it, since its credential is let go of with its program's.
    pub fn program_of(&self, name: &str) -> Option<String> {
        let added = self.current.get(name)?.added?;
        Some(added_as(&self.all[added]).1)
    }

    /// The credential metadata from the latest addition, and whether it is still held.
    fn recorded(&self, name: &str) -> Option<(Account, bool)> {
        crate::fork_reads::record(|reads| reads.searches += 1);
        let current = self.current.get(name)?;
        let added = current.added?;
        let record = &self.all[added];
        crate::fork_reads::record(|reads| reads.accounts += 1);
        let (kind, program) = added_as(record);
        let account = Account {
            name: name.to_string(),
            kind,
            program,
            addition: current.held.then_some(added),
        };
        Some((account, current.held && record.program.is_some()))
    }

    /// The credential metadata from the latest addition, including for a removed account.
    pub fn credential_record(&self, name: &str) -> Option<Account> {
        self.recorded(name).map(|(account, _)| account)
    }

    /// The account an item's work runs under: the one it is pinned to, of whichever program, where that is added and
    /// not removed; none where it is pinned to an account that is not, whose rounds then have no credential to run
    /// under. An item pinned to none runs under the account in use ([`Accounts::in_use`]).
    pub fn of_item<'a>(&'a self, pin: Option<&'a str>) -> Option<&'a str> {
        match pin {
            Some(pin) => self.holder(pin).map(|_| pin),
            None => self.in_use(),
        }
    }

    /// Prepares the session's account choices. Only a live original with a compatible fallback needs a reset reading.
    pub fn for_session(
        &self,
        program: &str,
        original: Option<&str>,
        pin: Option<&str>,
        reset_of: impl FnOnce(&str) -> Option<Time>,
    ) -> SessionAccounts {
        if let Some(pin) = pin {
            let instead = match original {
                None => Some(Instead::NoAccount),
                Some(name) if name != pin && self.holder(name).is_none() => Some(Instead::Removed(name.to_string())),
                Some(_) => None,
            };
            let preferred = self.recorded(pin).filter(|(_, held)| *held).map(|(account, _)| account);
            return SessionAccounts {
                preferred,
                instead,
                ..SessionAccounts::default()
            };
        }
        let in_use = self.in_use();
        let original_account = original.and_then(|name| self.recorded(name)).filter(|(_, held)| *held);
        if let Some((preferred, _)) = original_account {
            let fallback = in_use
                .filter(|&name| name != preferred.name && preferred.program == program)
                .and_then(|name| self.recorded(name))
                .filter(|(account, held)| *held && account.program == program)
                .map(|(account, _)| account);
            let resets = fallback.as_ref().and_then(|_| reset_of(&preferred.name));
            return SessionAccounts {
                preferred: Some(preferred),
                fallback,
                resets,
                instead: None,
            };
        }
        let instead = match original {
            Some(name) => Instead::Removed(name.to_string()),
            None => Instead::NoAccount,
        };
        SessionAccounts {
            preferred: in_use.and_then(|name| self.credential_record(name)),
            instead: Some(instead),
            ..SessionAccounts::default()
        }
    }

    #[cfg(test)]
    pub fn of_session(
        &self,
        account: Option<&str>,
        pin: Option<&str>,
        limits: &BTreeMap<String, Limit>,
        now: Time,
    ) -> (Option<String>, Option<Instead>) {
        let program = account.and_then(|name| self.holder(name)).unwrap_or("");
        let choices = self.for_session(program, account, pin, |name| {
            limits.get(name).and_then(|limit| limit.resets)
        });
        let (first, instead) = choices.first(now);
        (first.map(|account| account.name.clone()), instead)
    }

    /// When the owner last took an account as the one the agents run under; none where none was ever taken.
    pub fn taken_at(&self) -> Option<Time> {
        (self.all.iter().rev())
            .find(|r| r.what == AccountAct::Taken)
            .map(|r| r.at)
    }

    /// When the account of this name was last taken as the one the agents run under, by the owner or by the engine;
    /// none where it never was since it was added: a take before the name was removed is no take of the account added
    /// again.
    pub fn taken_at_of(&self, name: &str) -> Option<Time> {
        (self.all.iter().rev())
            .filter(|r| r.name == name)
            .find(|r| !marks(r.what))
            .filter(|r| r.what == AccountAct::Taken)
            .map(|r| r.at)
    }
}

/// A store with an account added for this program and taken, as the owner does: the tests of this crate that open the
/// driver where the rounds are to run with a program open it on this, the account in use being the one source of the
/// program of a round.
#[cfg(test)]
pub(crate) fn with_account_in_use(mut store: store::Store, program: &str) -> store::Store {
    let record = |what, kind, program: Option<&str>| AccountRecord {
        name: "in-use".to_string(),
        what,
        kind,
        program: program.map(str::to_string),
        at: Time(0),
        taker: AccountTaker::Owner,
        left_resets: None,
        left_ceiling: None,
    };
    for kept in [
        record(AccountAct::Added, Some(AccountKind::Token), Some(program)),
        record(AccountAct::Taken, None, None),
    ] {
        store::Storage::keep_account(&mut store, &kept).expect("the account is kept");
    }
    store
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty() -> Accounts {
        Accounts::new(Vec::new(), &["claude"])
    }

    fn record(name: &str, what: AccountAct, at: u64) -> AccountRecord {
        AccountRecord {
            name: name.to_string(),
            what,
            kind: (what == AccountAct::Added).then_some(store::AccountKind::Token),
            program: (what == AccountAct::Added).then(|| "claude".to_string()),
            at: Time(at),
            taker: store::AccountTaker::Owner,
            left_resets: None,
            left_ceiling: None,
        }
    }

    #[test]
    fn historical_account_takes_respect_record_order_when_the_clock_went_back() {
        let records = vec![
            record("first", AccountAct::Taken, 2_000),
            record("second", AccountAct::Taken, 4_000),
            record("third", AccountAct::Taken, 3_000),
            record("fourth", AccountAct::Taken, 3_500),
        ];
        let accounts = Accounts::new(records, &["claude"]);
        assert_eq!(accounts.in_use(), Some("fourth"));
        assert_eq!(accounts.in_use_at(Time(4_100)), Some("fourth"));
        assert_eq!(accounts.in_use_at(Time(2_999)), Some("first"));
        assert_eq!(accounts.in_use_at(Time(3_000)), None);
        assert_eq!(accounts.in_use_at(Time(3_999)), None);
        assert_eq!(accounts.in_use_at(Time(4_000)), Some("fourth"));
        assert_eq!(
            accounts.takes_in(Time(2_500), Time(4_100)).collect::<Vec<_>>(),
            [Time(3_000), Time(4_000)]
        );
    }

    #[test]
    fn the_account_in_use_is_the_latest_taken_that_was_not_removed_since() {
        let mut accounts = empty();
        assert_eq!(accounts.in_use(), None, "none before any is taken");
        accounts.push(record("work", AccountAct::Added, 1));
        assert_eq!(accounts.in_use(), None, "an account added is not taken");
        accounts.push(record("home", AccountAct::Added, 2));
        accounts.push(record("work", AccountAct::Taken, 3));
        assert_eq!(accounts.in_use(), Some("work"));
        accounts.push(record("home", AccountAct::Taken, 4));
        assert_eq!(accounts.in_use(), Some("home"));
        accounts.push(record("work", AccountAct::Removed, 5));
        assert_eq!(accounts.in_use(), Some("home"));
        // A take of a name before it was removed and added again is no take of the account added again.
        accounts.push(record("home", AccountAct::Removed, 6));
        accounts.push(record("home", AccountAct::Added, 7));
        assert_eq!(accounts.in_use(), None);
        let names: Vec<(String, Time)> = (accounts.live().into_iter()).map(|l| (l.name, l.added)).collect();
        assert_eq!(names, [("home".to_string(), Time(7))]);
        assert_eq!(accounts.taken_at(), Some(Time(4)));
    }

    // The accounts live say what each one's credential is as it was added, and an account added again under a name that
    // was removed is the credential it was added with then. Fails where every account is a token, or the credential of
    // an account removed is kept for the one that takes its name.
    #[test]
    fn each_account_live_says_what_its_credential_is_as_it_was_added() {
        let mut accounts = empty();
        let added = |name: &str, kind: store::AccountKind, at: u64| AccountRecord {
            kind: Some(kind),
            ..record(name, AccountAct::Added, at)
        };
        accounts.push(added("key", store::AccountKind::Token, 1));
        accounts.push(added("plan", store::AccountKind::Login, 2));
        let kinds = |accounts: &Accounts| -> Vec<(String, store::AccountKind)> {
            (accounts.live().into_iter()).map(|l| (l.name, l.kind)).collect()
        };
        assert_eq!(
            kinds(&accounts),
            [
                ("key".to_string(), store::AccountKind::Token),
                ("plan".to_string(), store::AccountKind::Login)
            ]
        );
        accounts.push(record("plan", AccountAct::Removed, 3));
        accounts.push(added("plan", store::AccountKind::Token, 4));
        assert_eq!(
            kinds(&accounts),
            [
                ("key".to_string(), store::AccountKind::Token),
                ("plan".to_string(), store::AccountKind::Token)
            ]
        );
        // An account removed is known by what its credential was, which is what is let go of; one never added is not
        // known.
        accounts.push(added("sign-in", store::AccountKind::Login, 5));
        accounts.push(record("sign-in", AccountAct::Removed, 6));
        assert_eq!(
            accounts.removed(),
            [("sign-in".to_string(), store::AccountKind::Login, "claude".to_string())],
            "a removed login is let go of as a login, with its program"
        );
        assert_eq!(accounts.kind_of("sign-in"), Some(store::AccountKind::Login));
        assert_eq!(accounts.kind_of("plan"), Some(store::AccountKind::Token));
        assert_eq!(accounts.kind_of("never"), None);
    }

    #[test]
    fn every_account_taken_is_a_move_newest_first_with_the_account_it_left_and_who_took_it() {
        let mut accounts = empty();
        let engine_take = |name: &str, at: u64, left_resets: Option<u64>| AccountRecord {
            name: name.to_string(),
            what: AccountAct::Taken,
            kind: None,
            program: None,
            at: Time(at),
            taker: AccountTaker::Engine,
            left_resets: left_resets.map(Time),
            left_ceiling: None,
        };
        accounts.push(record("work", AccountAct::Added, 1));
        accounts.push(record("home", AccountAct::Added, 2));
        accounts.push(record("work", AccountAct::Taken, 3));
        accounts.push(engine_take("home", 4, Some(40)));
        accounts.push(record("work", AccountAct::Taken, 5));
        accounts.push(engine_take("home", 6, None));
        let moved = |at: u64, from: Option<&str>, to: &str, by: AccountTaker, left_resets: Option<u64>| Moved {
            at: Time(at),
            from: from.map(str::to_string),
            to: to.to_string(),
            by,
            left_resets: left_resets.map(Time),
            left_ceiling: None,
        };
        let all = vec![
            moved(6, Some("work"), "home", AccountTaker::Engine, None),
            moved(5, Some("home"), "work", AccountTaker::Owner, None),
            moved(4, Some("work"), "home", AccountTaker::Engine, Some(40)),
            moved(3, None, "work", AccountTaker::Owner, None),
        ];
        assert_eq!(
            moves(&accounts),
            all,
            "the owner's takes are moves too, and each says who took it"
        );
        // An account left that was removed since is still the one the move left.
        accounts.push(record("work", AccountAct::Removed, 7));
        assert_eq!(moves(&accounts)[0].from.as_deref(), Some("work"));
    }

    // What the moves made from a time on are, as a forward reading of the records says them: the oracle of the tests of
    // the moves. Each take keeps the names taken so far, a removal drops the name's takes, and a take's account left is
    // the latest name kept.
    fn forward_moves(records: &[AccountRecord]) -> Vec<Moved> {
        let mut taken: Vec<&str> = Vec::new();
        let mut moves = Vec::new();
        for r in records {
            match r.what {
                AccountAct::Added => {}
                AccountAct::Removed => taken.retain(|name| *name != r.name),
                AccountAct::Taken => {
                    moves.push(Moved {
                        at: r.at,
                        from: taken.last().map(|name| name.to_string()),
                        to: r.name.clone(),
                        by: r.taker,
                        left_resets: r.left_resets,
                        left_ceiling: r.left_ceiling.clone(),
                    });
                    taken.push(&r.name);
                }
                AccountAct::OpenedToMoves | AccountAct::ClosedToMoves => {}
            }
        }
        moves.reverse();
        moves
    }

    fn moves(accounts: &Accounts) -> Vec<Moved> {
        accounts.moves_since(Time(0)).collect()
    }

    fn by_engine(name: &str, at: u64) -> AccountRecord {
        AccountRecord {
            taker: AccountTaker::Engine,
            left_resets: Some(Time(at + 1)),
            left_ceiling: None,
            ..record(name, AccountAct::Taken, at)
        }
    }

    // A long mix of what the owner and the engine did, as a fixed pseudo-random walk over a few names, in time order.
    fn mixed(count: usize) -> Vec<AccountRecord> {
        let names = ["a", "b", "c", "d"];
        let mut state = 12_345_u64;
        let mut next = move |below: u64| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 33) % below
        };
        let mut records = Vec::new();
        for at in 1..=count as u64 {
            let name = names[next(4) as usize];
            records.push(match next(5) {
                0 => record(name, AccountAct::Added, at),
                1 => record(name, AccountAct::Removed, at),
                2 => record(name, AccountAct::Taken, at),
                _ => by_engine(name, at),
            });
        }
        records
    }

    // The records of the moves as a forward reading says them, on a long mix that holds removals, names added again
    // and takes of names removed since. Fails where a move's account left is read wrong.
    #[test]
    fn the_moves_equal_a_forward_reading_of_the_records() {
        let records = mixed(400);
        let accounts = Accounts::new(records.clone(), &["claude"]);
        let expected = forward_moves(&records);
        assert!(expected.len() > 100, "the mix holds many moves: {}", expected.len());
        assert!(
            expected.iter().any(|moved| moved.from.is_none()) && expected.iter().any(|moved| moved.from.is_some()),
            "the mix holds moves from no account and from one"
        );
        assert_eq!(moves(&accounts), expected);
        for from in [1, 2, 57, 200, 399, 400, 401] {
            let later: Vec<Moved> = (expected.iter())
                .filter(|moved| moved.at >= Time(from))
                .cloned()
                .collect();
            assert_eq!(
                accounts.moves_since(Time(from)).collect::<Vec<_>>(),
                later,
                "from {from}"
            );
        }
    }

    // What the records are before a time, however many, does not change how many records a read of the moves made from
    // that time on looks at: the time is the bound. The records before it are the owner's and the engine's, the owner's
    // takes, additions and removals, or the owner's takes only, ending with an account taken whose take the oldest move
    // read reaches. Fails where the read goes through the records before the time.
    #[test]
    fn a_read_of_the_moves_from_a_time_on_looks_at_no_more_records_as_the_records_before_it_grow() {
        const FROM: u64 = 1_000_000;
        let older = |kind: u8, count: usize| -> Vec<AccountRecord> {
            let mut records = Vec::new();
            for i in 0..count {
                let (name, at) = (format!("x{i}"), i as u64 + 1);
                records.push(record(&name, AccountAct::Added, at));
                match kind {
                    0 => records.push(by_engine(&name, at)),
                    1 => {
                        records.push(record(&name, AccountAct::Taken, at));
                        records.push(record(&name, AccountAct::Removed, at));
                    }
                    _ => records.push(record(&name, AccountAct::Taken, at)),
                }
            }
            // The account the oldest move read leaves, taken three records before it.
            records.push(record("keep", AccountAct::Added, 500_000));
            records.push(record("keep", AccountAct::Taken, 500_001));
            records.push(record("spare", AccountAct::Added, 500_002));
            records.push(record("spare", AccountAct::Added, 500_003));
            records
        };
        let from_a_time_on = |records: Vec<AccountRecord>| -> (usize, Vec<Moved>) {
            let mut records = records;
            records.push(by_engine("spare", FROM));
            records.push(record("keep", AccountAct::Taken, FROM + 1));
            records.push(by_engine("spare", FROM + 2));
            records.push(by_engine("keep", FROM + 3));
            let accounts = Accounts::new(records.clone(), &["claude"]);
            VISITED.with(|visited| visited.set(0));
            let moves: Vec<Moved> = accounts.moves_since(Time(FROM)).collect();
            let looked_at = VISITED.with(|visited| visited.get());
            let expected: Vec<Moved> = (forward_moves(&records).into_iter())
                .filter(|moved| moved.at >= Time(FROM))
                .collect();
            assert_eq!(moves, expected);
            assert_eq!(moves.len(), 4);
            (looked_at, moves)
        };
        for kind in 0..3 {
            let (few, _) = from_a_time_on(older(kind, 10));
            let (many, _) = from_a_time_on(older(kind, 1_000));
            assert_eq!(few, many, "records before the time of kind {kind}: 10 against 1,000");
        }
    }

    #[test]
    fn a_session_runs_under_its_account_else_the_one_in_use_saying_why_and_a_removed_token_is_let_go_of() {
        let mut accounts = empty();
        accounts.push(record("work", AccountAct::Added, 1));
        accounts.push(record("home", AccountAct::Added, 2));
        accounts.push(record("home", AccountAct::Taken, 3));
        accounts.push(record("old", AccountAct::Added, 4));
        accounts.push(record("old", AccountAct::Removed, 5));
        let (none, now) = (BTreeMap::new(), Time(100));
        assert_eq!(
            accounts.of_session(Some("work"), None, &none, now),
            (Some("work".to_string()), None)
        );
        assert_eq!(
            accounts.of_session(Some("old"), None, &none, now),
            (Some("home".to_string()), Some(Instead::Removed("old".to_string()))),
            "a removed account's session runs under the one in use, saying which was removed"
        );
        assert_eq!(
            accounts.of_session(None, None, &none, now),
            (Some("home".to_string()), Some(Instead::NoAccount)),
            "a session last run under no account runs under the one in use, saying so"
        );
        assert_eq!(
            empty().of_session(None, None, &none, now),
            (None, Some(Instead::NoAccount)),
            "with none in use, under none: its token cannot be given"
        );
        assert_eq!(
            accounts.removed(),
            [("old".to_string(), store::AccountKind::Token, "claude".to_string())]
        );
        accounts.push(record("old", AccountAct::Added, 6));
        assert_eq!(
            accounts.removed(),
            Vec::<Removed>::new(),
            "added again, its token is the new one"
        );
        accounts.push(record("work", AccountAct::Removed, 7));
        assert_eq!(
            accounts.removed(),
            [("work".to_string(), store::AccountKind::Token, "claude".to_string())]
        );
    }

    #[test]
    fn a_session_whose_account_is_at_its_limit_runs_under_the_one_in_use_saying_so_until_the_limit_resets() {
        let mut accounts = empty();
        accounts.push(record("work", AccountAct::Added, 1));
        accounts.push(record("home", AccountAct::Added, 2));
        accounts.push(record("home", AccountAct::Taken, 3));
        let limit = |resets: Option<u64>| {
            let limit = Limit {
                since: Time(50),
                met: Time(50),
                resets: resets.map(Time),
            };
            BTreeMap::from([("work".to_string(), limit)])
        };
        assert_eq!(
            accounts.of_session(Some("work"), None, &limit(Some(200)), Time(100)),
            (Some("home".to_string()), Some(Instead::AtLimit("work".to_string()))),
            "its limit resets later: the one in use, saying the session's is at its limit"
        );
        assert_eq!(
            accounts.of_session(Some("work"), None, &limit(Some(200)), Time(200)),
            (Some("work".to_string()), None),
            "its limit has reset: its own, whose cache holds the session"
        );
        assert_eq!(
            accounts.of_session(Some("work"), None, &limit(None), Time(100)),
            (Some("work".to_string()), None),
            "when its limit resets was not said: its own, not known to be at its limit"
        );
        assert_eq!(
            accounts.of_session(Some("home"), None, &limit(Some(200)), Time(100)),
            (Some("home".to_string()), None),
            "another account's limit is no reason"
        );
        let home = BTreeMap::from([("home".to_string(), limit(Some(200))["work"])]);
        assert_eq!(
            accounts.of_session(Some("home"), None, &home, Time(100)),
            (Some("home".to_string()), None),
            "the session's account is the one in use: no other would serve"
        );
        let mut none_in_use = empty();
        none_in_use.push(record("work", AccountAct::Added, 1));
        assert_eq!(
            none_in_use.of_session(Some("work"), None, &limit(Some(200)), Time(100)),
            (Some("work".to_string()), None),
            "with none in use, its own: none other would serve"
        );
    }

    // An item pinned to an account runs under it, whichever program it was added for, and a session of such an item stays
    // under it at its usage limit, where an unpinned session moves to the account in use; an account that is not added
    // serves none. Fails where a pin to an account of another program is not honoured, or where a pinned session moves.
    #[test]
    fn an_item_pinned_to_an_account_runs_under_it_of_whichever_program_and_its_session_never_moves() {
        let mut accounts = empty();
        accounts.push(made_for("home", AccountAct::Added, "claude", 1));
        accounts.push(record("home", AccountAct::Taken, 2));
        accounts.push(made_for("gpt", AccountAct::Added, "codex", 3));
        assert_eq!(accounts.of_item(None), Some("home"), "unpinned: the account in use");
        assert_eq!(
            accounts.of_item(Some("gpt")),
            Some("gpt"),
            "pinned to an account of another program"
        );
        assert_eq!(
            accounts.of_item(Some("nobody")),
            None,
            "pinned to what is not added: no account serves"
        );
        let at_limit = BTreeMap::from([(
            "gpt".to_string(),
            Limit {
                since: Time(50),
                met: Time(50),
                resets: Some(Time(200)),
            },
        )]);
        let now = Time(100);
        assert_eq!(
            accounts.of_session(Some("gpt"), Some("gpt"), &at_limit, now),
            (Some("gpt".to_string()), None),
            "a pinned session stays at its account's limit"
        );
        assert_eq!(
            accounts.of_session(None, Some("gpt"), &at_limit, now),
            (Some("gpt".to_string()), Some(Instead::NoAccount)),
            "a pinned session that ran under none goes on under the pinned account, saying so"
        );
        assert_eq!(
            accounts.of_session(Some("home"), Some("gpt"), &at_limit, now),
            (Some("gpt".to_string()), None),
            "a session of the item that ran under the account in use before the pin goes on under the pin"
        );
    }

    // A session of an item that is not pinned, whose last try ran under an account of another program than the one in use,
    // goes on under its own account: a session is the program's that made it, and the account in use would not serve it.
    // Fails where it is moved to the account in use of another program, or told removed while it is held.
    #[test]
    fn an_unpinned_session_whose_last_account_is_of_another_program_than_the_one_in_use_stays_under_it() {
        let mut accounts = Accounts::new(Vec::new(), &["claude", "codex"]);
        accounts.push(made_for("home", AccountAct::Added, "claude", 1));
        accounts.push(record("home", AccountAct::Taken, 2));
        accounts.push(made_for("gpt", AccountAct::Added, "codex", 3));
        let (none, now) = (BTreeMap::new(), Time(100));
        assert_eq!(
            accounts.of_session(Some("gpt"), None, &none, now),
            (Some("gpt".to_string()), None)
        );
        let at_limit = BTreeMap::from([(
            "gpt".to_string(),
            Limit {
                since: Time(50),
                met: Time(50),
                resets: Some(Time(200)),
            },
        )]);
        assert_eq!(
            accounts.of_session(Some("gpt"), None, &at_limit, now),
            (Some("gpt".to_string()), None),
            "at its limit too: the account in use is of another program and would not serve its session"
        );
        assert!(accounts.is_held("gpt") && accounts.is_runnable("gpt"));
        assert!(!Accounts::new(accounts.every_record().to_vec(), &["claude"]).is_runnable("gpt"));
    }

    /// A record of an account of the given program: one that adds it names the program.
    fn made_for(name: &str, what: AccountAct, program: &str, at: u64) -> AccountRecord {
        AccountRecord {
            program: (what == AccountAct::Added).then(|| program.to_string()),
            ..record(name, what, at)
        }
    }

    fn live_names(accounts: &Accounts) -> Vec<String> {
        (accounts.live_runnable().into_iter()).map(|l| l.name).collect()
    }

    // There is one account in use, whichever program it was added for: the latest taken and not removed since, and its
    // program is the program of the rounds of work pinned to none. Fails where each program keeps an account in use of its
    // own, or where the program of the account in use is not the one it was added for.
    #[test]
    fn there_is_one_account_in_use_whichever_program_it_is_of_and_its_program_is_the_one_rounds_run_with() {
        let engine = |name: &str, program: &str, at: u64| AccountRecord {
            taker: AccountTaker::Engine,
            ..made_for(name, AccountAct::Taken, program, at)
        };
        let records = vec![
            made_for("key", AccountAct::Added, "claude", 1),
            made_for("key", AccountAct::Taken, "claude", 2),
            made_for("plan", AccountAct::Added, "codex", 3),
            made_for("api", AccountAct::Added, "codex", 4),
        ];
        let mut accounts = Accounts::new(records, &["claude", "codex"]);
        assert_eq!(
            (accounts.in_use(), accounts.in_use_program()),
            (Some("key"), Some("claude"))
        );
        accounts.push(made_for("plan", AccountAct::Taken, "codex", 5));
        assert_eq!(
            (accounts.in_use(), accounts.in_use_program()),
            (Some("plan"), Some("codex")),
            "taking an account of another program makes its program the one rounds run with"
        );
        accounts.push(engine("api", "codex", 6));
        assert_eq!(accounts.in_use(), Some("api"), "the engine's take is the latest");
        assert_eq!(
            moves(&accounts).len(),
            3,
            "the takes of the owner and of the engine are moves"
        );
        accounts.push(made_for("api", AccountAct::Removed, "codex", 7));
        assert_eq!(
            (accounts.in_use(), accounts.in_use_program()),
            (Some("plan"), Some("codex")),
            "the account in use removed, the one taken before it is again"
        );
        accounts.push(made_for("plan", AccountAct::Removed, "codex", 8));
        assert_eq!(
            (accounts.in_use(), accounts.in_use_program()),
            (Some("key"), Some("claude"))
        );
        assert_eq!(
            accounts.kind_of("plan"),
            Some(AccountKind::Token),
            "an account removed is known by its credential"
        );
        assert_eq!(accounts.kind_of("nobody"), None);
        assert_eq!(
            [
                accounts.holder("key"),
                accounts.holder("plan"),
                accounts.holder("nobody")
            ],
            [Some("claude"), None, None],
            "the holder of a name is its account's program while it is added"
        );
        assert_eq!(accounts.every_record().len(), 8, "every record is kept");
    }

    // The accounts the engine moves among, and the accounts that can be taken, are those of the programs it can run.
    // Fails where an account of a program the settings give no table is a candidate or can be taken.
    #[test]
    fn only_the_accounts_of_a_program_the_engine_can_run_are_moved_among() {
        let records = vec![
            made_for("key", AccountAct::Added, "claude", 1),
            made_for("plan", AccountAct::Added, "codex", 2),
        ];
        let both = Accounts::new(records.clone(), &["claude", "codex"]);
        assert_eq!(
            live_names(&both),
            ["key", "plan"],
            "every program's accounts, each with its program"
        );
        assert!(both.is_runnable("key") && both.is_runnable("plan"));
        let one = Accounts::new(records, &["claude"]);
        assert_eq!(live_names(&one), ["key"]);
        assert!(one.is_runnable("key") && !one.is_runnable("plan"));
        assert_eq!(
            (one.live().into_iter())
                .map(|l| (l.name, l.program))
                .collect::<Vec<_>>(),
            [
                ("key".to_string(), "claude".to_string()),
                ("plan".to_string(), "codex".to_string())
            ],
            "every account is live, each with its program"
        );
    }

    // When an account was last taken is read of its own name alone, and not past a removal of it: a take of another
    // account, or of the name before it was removed, says nothing of the account. Fails where either gives a time.
    #[test]
    fn when_an_account_was_last_taken_is_of_its_own_name_since_it_was_added() {
        let mut accounts = empty();
        accounts.push(record("work", AccountAct::Added, 1));
        accounts.push(record("home", AccountAct::Added, 2));
        assert_eq!(accounts.taken_at_of("work"), None, "added is not taken");
        accounts.push(record("work", AccountAct::Taken, 3));
        accounts.push(record("home", AccountAct::Taken, 4));
        assert_eq!(accounts.taken_at_of("work"), Some(Time(3)));
        assert_eq!(accounts.taken_at_of("home"), Some(Time(4)));
        accounts.push(record("work", AccountAct::Removed, 5));
        accounts.push(record("work", AccountAct::Added, 6));
        assert_eq!(
            accounts.taken_at_of("work"),
            None,
            "the take was of the account removed"
        );
        assert_eq!(accounts.taken_at_of("gone"), None);
    }

    // An account is open to moves as the latest record that adds it or marks it says, one added being open, and none is
    // said of a name not held. A mark is no addition, take or removal: it changes neither the account in use, nor when an
    // account was taken, nor the moves, nor the accounts whose credentials are let go of, nor which program holds the
    // name. Fails where a mark leaves an account's openness as it was, where one added again is closed, or where a mark
    // is read as another act.
    #[test]
    fn an_account_is_open_to_moves_as_its_latest_mark_says_and_a_mark_is_no_other_act() {
        let mut accounts = empty();
        assert_eq!(accounts.open_to_moves("work"), None, "no account of the name");
        accounts.push(record("work", AccountAct::Added, 1));
        accounts.push(record("home", AccountAct::Added, 2));
        accounts.push(record("work", AccountAct::Taken, 3));
        assert_eq!(
            (accounts.open_to_moves("work"), accounts.open_to_moves("home")),
            (Some(true), Some(true)),
            "an account added is open"
        );
        accounts.push(record("work", AccountAct::ClosedToMoves, 4));
        accounts.push(record("home", AccountAct::ClosedToMoves, 5));
        assert_eq!(
            (accounts.open_to_moves("work"), accounts.open_to_moves("home")),
            (Some(false), Some(false))
        );
        accounts.push(record("home", AccountAct::OpenedToMoves, 6));
        let open: Vec<(String, bool)> = (accounts.live().into_iter())
            .map(|l| (l.name, l.open_to_moves))
            .collect();
        assert_eq!(open, [("work".to_string(), false), ("home".to_string(), true)]);
        assert_eq!(accounts.in_use(), Some("work"), "a mark is no take");
        assert_eq!(
            accounts.holder("work"),
            Some("claude"),
            "a mark is no removal, and says the program"
        );
        assert_eq!(accounts.taken_at_of("work"), Some(Time(3)));
        assert_eq!(accounts.taken_at(), Some(Time(3)));
        assert_eq!(accounts.moves_since(Time(0)).count(), 1);
        assert_eq!(accounts.removed(), Vec::<Removed>::new());
        accounts.push(record("work", AccountAct::Removed, 7));
        assert_eq!(accounts.open_to_moves("work"), None, "removed");
        accounts.push(record("work", AccountAct::Added, 8));
        assert_eq!(
            accounts.open_to_moves("work"),
            Some(true),
            "added again, it starts open"
        );
    }

    // A name removed under one program and added under another is the account added last: a take made before it was
    // removed is no take of the account added again. Fails where the earlier take stays the account in use.
    #[test]
    fn a_name_removed_under_one_program_and_added_under_another_is_taken_by_no_earlier_take() {
        let records = vec![
            made_for("a", AccountAct::Added, "claude", 1),
            made_for("a", AccountAct::Taken, "claude", 2),
            made_for("a", AccountAct::Removed, "claude", 3),
            made_for("a", AccountAct::Added, "codex", 4),
        ];
        let accounts = Accounts::new(records.clone(), &["claude", "codex"]);
        assert_eq!(
            (live_names(&accounts), accounts.in_use(), accounts.in_use_program()),
            (vec!["a".to_string()], None, None)
        );
        assert_eq!(accounts.taken_at(), Some(Time(2)));
        assert_eq!(accounts.holder("a"), Some("codex"));
        assert_eq!(
            accounts.removed(),
            Vec::<Removed>::new(),
            "added again, the credential kept under the name is the new one's and is not let go of"
        );
        let mut removed = Accounts::new(records[..3].to_vec(), &["codex"]);
        assert_eq!(
            removed.removed(),
            [("a".to_string(), store::AccountKind::Token, "claude".to_string())],
            "a removal under any program is let go of, with the program it was added for"
        );
        assert_eq!(removed.holder("a"), None);
        removed.push(made_for("a", AccountAct::Added, "codex", 4));
        assert_eq!(removed.holder("a"), Some("codex"));
    }

    #[test]
    fn a_token_is_some_text_with_no_space_and_no_control_character_and_its_fault_says_nothing_of_it() {
        assert_eq!(token_fault("sk-ant-oat01-a_b-1"), None);
        for token in ["", "sk-ant oat01", "sk-ant\n", "sk\tant", " sk-ant"] {
            let fault = token_fault(token).expect("no token");
            assert!(!fault.contains("sk"), "{fault}");
        }
    }

    #[test]
    fn a_name_is_small_letters_digits_and_dashes_beginning_with_a_letter_or_a_digit() {
        for name in ["work", "a", "2nd", "max-1"] {
            assert_eq!(name_fault(name), None, "{name}");
        }
        for name in ["", "-a", "Work", "a b", "a/b", "a\"b", "é"] {
            assert!(name_fault(name).is_some(), "{name:?}");
        }
    }
}
