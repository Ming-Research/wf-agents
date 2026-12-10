//! The accounts the agents' program may run under, as the store keeps them: each a name the owner gives, whose token is
//! kept outside the engine, added, removed and taken by the owner as the one the agents run under. They are the
//! engine's own state, as the switches are: the driver reads them as it opens and changes them as the owner acts, and the
//! page asks the driver.
//!
//! An account belongs to the agents' program the owner added it for, whichever program the engine runs. The engine uses,
//! for work pinned to no account, only the accounts of the program it runs ([`Accounts::in_use`], moving on, a session
//! of an item not pinned); the accounts of every other program are listed, checked, removed, and used by the items pinned
//! to them, and are kept as they were where the engine runs their program. The account in use is
//! the latest taken that has not been removed since; the program runs under no credential but the owner's accounts
//! (decision no-default-credential). With none in use, a round, a ping or a fork that needs it is handed out all the
//! same, and fails as its token cannot be given. A try of a round records the account it ran under by its name, apart
//! from the directory of the program's settings it ran with; a try kept before accounts were, none.

use std::collections::BTreeMap;

use store::{AccountAct, AccountKind, AccountRecord, AccountTaker};
use work::Time;

use crate::outage::Limit;

/// The accounts, as the records the store keeps of them say, those of the program the engine runs apart from the rest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Accounts {
    /// Every record of every program, in the order they were kept.
    all: Vec<AccountRecord>,
    /// The agents' program the engine runs, by its name.
    program: String,
    /// The records that belong to that program ([`of_program`]), in the order they were kept.
    records: Vec<AccountRecord>,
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

/// An account that has been added and not removed since: its name, when it was added, what its credential is, and the
/// agents' program the owner added it for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Live {
    pub name: String,
    pub added: Time,
    pub kind: AccountKind,
    pub program: String,
}

/// An account whose latest record is a removal: its name, what its credential was and the program it was added for, which
/// is what its credential is let go of by.
pub type Removed = (String, AccountKind, String);

/// A move the engine made at a usage limit: when it took an account, which account it was running the agents under
/// before, which it took, and when the usage limit of the account it left resets, where that was said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moved {
    pub at: Time,
    pub from: Option<String>,
    pub to: String,
    pub left_resets: Option<Time>,
}

/// The account the agents run under as of these records: the latest taken that has not been removed since.
fn in_use_of(records: &[AccountRecord]) -> Option<&str> {
    let removed_after =
        |name: &str, i: usize| (records[i + 1..].iter()).any(|r| r.name == name && r.what == AccountAct::Removed);
    (records.iter().enumerate().rev())
        .find(|(i, r)| r.what == AccountAct::Taken && !removed_after(&r.name, *i))
        .map(|(_, r)| r.name.as_str())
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

/// The records that belong to the program: a record that adds an account belongs to the program it names, and a record
/// that takes or removes an account belongs to the program of the latest record before it that added its name, so that
/// a name removed under one program and added again under another leaves its earlier records with the first.
fn of_program(records: &[AccountRecord], program: &str) -> Vec<AccountRecord> {
    let mut added_for: BTreeMap<&str, Option<&str>> = BTreeMap::new();
    let mut ours = Vec::new();
    for record in records {
        if record.what == AccountAct::Added {
            added_for.insert(&record.name, record.program.as_deref());
        }
        if added_for.get(record.name.as_str()).copied().flatten() == Some(program) {
            ours.push(record.clone());
        }
    }
    ours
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
    /// The accounts the records say, in the order they were kept, of which those added for this program are the ones
    /// used.
    pub fn new(records: Vec<AccountRecord>, program: &str) -> Accounts {
        Accounts {
            records: of_program(&records, program),
            all: records,
            program: program.to_string(),
        }
    }

    /// The agents' program the accounts used are those of.
    pub fn program(&self) -> &str {
        &self.program
    }

    /// Every record of every program, in the order they were kept.
    pub fn every_record(&self) -> &[AccountRecord] {
        &self.all
    }

    /// Adds a record after the others.
    pub(crate) fn push(&mut self, record: AccountRecord) {
        self.all.push(record);
        self.records = of_program(&self.all, &self.program);
    }

    /// The program of the account of this name that is added and not removed, of whichever program: a name is one
    /// account's, since its credential is kept under the name alone. None where no account of the name is live.
    pub fn holder(&self, name: &str) -> Option<&str> {
        let latest = (self.all.iter().rev()).find(|r| r.name == name && r.what != AccountAct::Taken)?;
        match latest.what {
            AccountAct::Added => latest.program.as_deref(),
            _ => None,
        }
    }

    /// The account the agents run under: the latest taken that has not been removed since; none where none is, and no
    /// agent's call can be made.
    pub fn in_use(&self) -> Option<&str> {
        in_use_of(&self.records)
    }

    /// The accounts the engine took, newest first, each with the account that was in use before it was taken.
    pub fn moves(&self) -> Vec<Moved> {
        (self.records.iter().enumerate().rev())
            .filter(|(_, r)| r.what == AccountAct::Taken && r.taker == AccountTaker::Engine)
            .map(|(i, r)| Moved {
                at: r.at,
                from: in_use_of(&self.records[..i]).map(str::to_string),
                to: r.name.clone(),
                left_resets: r.left_resets,
            })
            .collect()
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
                    });
                }
                AccountAct::Removed => live.retain(|l| l.name != record.name),
                AccountAct::Taken => {}
            }
        }
        live
    }

    /// The accounts added and not removed since for the program the engine runs, in the order they were added: the ones
    /// the engine takes as the account in use and moves among, for work pinned to no account.
    pub fn live_for_program(&self) -> Vec<Live> {
        (self.live().into_iter())
            .filter(|live| live.program == self.program)
            .collect()
    }

    /// Whether an account of this name is added and not removed since, for whichever program.
    pub fn is_held(&self, name: &str) -> bool {
        self.holder(name).is_some()
    }

    /// Whether an account of this name is added and not removed since for the program the engine runs.
    pub fn is_live_for_program(&self, name: &str) -> bool {
        self.holder(name) == Some(self.program.as_str())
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
        added_before(&self.all, name).map(|(kind, _)| kind)
    }

    /// The program the account of this name was added for, the latest time it was; none where none of the name was ever
    /// added. An account removed is still known by it, since its credential is let go of with its program's.
    pub fn program_of(&self, name: &str) -> Option<String> {
        added_before(&self.all, name).map(|(_, program)| program)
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

    /// The account a command of a session runs under at `now`, the session's last try having run under this one: that
    /// account where it is still added and not at its usage limit; else the account in use, none where none is, with
    /// why it runs under that one instead: the session's account was removed, the try ran under none, or the session's
    /// account is at its limit. An account is at its limit where its limit stands, as `limits` says, and resets after
    /// `now`; one whose reset was not said is not known to be, and the command meets the limit if it still stands. The
    /// session's account stays where it is the one in use, or none is: no other account would serve.
    pub fn of_session(
        &self,
        account: Option<&str>,
        pin: Option<&str>,
        limits: &BTreeMap<String, Limit>,
        now: Time,
    ) -> (Option<String>, Option<Instead>) {
        // An item pinned to an account runs under that account alone, at its usage limit too: no other would serve.
        if pin.is_some() {
            let instead = match account {
                None => Some(Instead::NoAccount),
                Some(name) if Some(name) != pin && self.holder(name).is_none() => {
                    Some(Instead::Removed(name.to_string()))
                }
                Some(_) => None,
            };
            return (self.of_item(pin).map(str::to_string), instead);
        }
        let in_use = self.in_use().map(str::to_string);
        let at_limit = |name: &str| {
            (limits.get(name))
                .and_then(|limit| limit.resets)
                .is_some_and(|resets| resets > now)
        };
        match account {
            Some(name) if self.is_live_for_program(name) => match &in_use {
                Some(other) if other != name && at_limit(name) => (in_use, Some(Instead::AtLimit(name.to_string()))),
                _ => (Some(name.to_string()), None),
            },
            Some(name) => (in_use, Some(Instead::Removed(name.to_string()))),
            None => (in_use, Some(Instead::NoAccount)),
        }
    }

    /// When the owner last took an account as the one the agents run under; none where none was ever taken.
    pub fn taken_at(&self) -> Option<Time> {
        (self.records.iter().rev())
            .find(|r| r.what == AccountAct::Taken)
            .map(|r| r.at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty() -> Accounts {
        Accounts::new(Vec::new(), "claude")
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
        }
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
    fn the_moves_are_the_accounts_the_engine_took_newest_first_each_with_the_account_it_left() {
        let mut accounts = empty();
        let by_engine = |name: &str, at: u64, left_resets: Option<u64>| AccountRecord {
            name: name.to_string(),
            what: AccountAct::Taken,
            kind: None,
            program: None,
            at: Time(at),
            taker: AccountTaker::Engine,
            left_resets: left_resets.map(Time),
        };
        accounts.push(record("work", AccountAct::Added, 1));
        accounts.push(record("home", AccountAct::Added, 2));
        accounts.push(record("work", AccountAct::Taken, 3));
        assert_eq!(accounts.moves(), vec![], "the owner's takes are no moves");
        accounts.push(by_engine("home", 4, Some(40)));
        accounts.push(record("work", AccountAct::Taken, 5));
        accounts.push(by_engine("home", 6, None));
        assert_eq!(
            accounts.moves(),
            vec![
                Moved {
                    at: Time(6),
                    from: Some("work".to_string()),
                    to: "home".to_string(),
                    left_resets: None,
                },
                Moved {
                    at: Time(4),
                    from: Some("work".to_string()),
                    to: "home".to_string(),
                    left_resets: Some(Time(40)),
                },
            ]
        );
        // An account left that was removed since is still the one the move left.
        accounts.push(record("work", AccountAct::Removed, 7));
        assert_eq!(accounts.moves()[0].from.as_deref(), Some("work"));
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

    // A session of an item that is not pinned, whose last try ran under an account of another program (the item was pinned
    // to it and the pin was taken off), goes on under the account in use, which is of the program the engine runs: the
    // engine uses the accounts of another program for pinned items alone. Fails where an account of another program, held
    // for its own program, is taken as the session's own.
    #[test]
    fn an_unpinned_session_whose_last_account_is_of_another_program_runs_under_the_account_in_use() {
        let mut accounts = empty();
        accounts.push(made_for("home", AccountAct::Added, "claude", 1));
        accounts.push(record("home", AccountAct::Taken, 2));
        accounts.push(made_for("gpt", AccountAct::Added, "codex", 3));
        let (none, now) = (BTreeMap::new(), Time(100));
        assert_eq!(
            accounts.of_session(Some("gpt"), None, &none, now),
            (Some("home".to_string()), Some(Instead::Removed("gpt".to_string())))
        );
        assert_eq!(
            accounts.of_session(Some("gpt"), Some("gpt"), &none, now),
            (Some("gpt".to_string()), None)
        );
        assert!(accounts.is_held("gpt") && !accounts.is_live_for_program("gpt"));
    }

    /// A record of an account of the given program: one that adds it names the program.
    fn made_for(name: &str, what: AccountAct, program: &str, at: u64) -> AccountRecord {
        AccountRecord {
            program: (what == AccountAct::Added).then(|| program.to_string()),
            ..record(name, what, at)
        }
    }

    fn live_names(accounts: &Accounts) -> Vec<String> {
        (accounts.live_for_program().into_iter()).map(|l| l.name).collect()
    }

    // Only the accounts added for the program the engine runs are live, in use and moved from; the rest are kept, say
    // whose they are and are known by what their credential is, an item being pinned to one of them. Fails where an
    // account of another program is used, or is lost from the records as the program changes.
    #[test]
    fn only_the_accounts_of_the_program_in_use_are_used_and_the_rest_are_kept_for_where_their_program_runs() {
        let engine = |name: &str, program: &str, at: u64| AccountRecord {
            taker: AccountTaker::Engine,
            ..made_for(name, AccountAct::Taken, program, at)
        };
        let records = vec![
            made_for("key", AccountAct::Added, "claude", 1),
            made_for("key", AccountAct::Taken, "claude", 2),
            made_for("plan", AccountAct::Added, "codex", 3),
            made_for("api", AccountAct::Added, "codex", 4),
            made_for("plan", AccountAct::Taken, "codex", 5),
            engine("api", "codex", 6),
        ];
        let claude = Accounts::new(records.clone(), "claude");
        assert_eq!(live_names(&claude), ["key"]);
        assert_eq!((claude.in_use(), claude.moves()), (Some("key"), vec![]));
        assert_eq!(
            claude.kind_of("plan"),
            Some(AccountKind::Token),
            "an account of another program is known by its credential, for an item pinned to it"
        );
        let codex = Accounts::new(records.clone(), "codex");
        assert_eq!(live_names(&codex), ["plan", "api"]);
        assert_eq!(codex.in_use(), Some("api"), "the engine's take is the latest");
        assert_eq!(codex.moves().len(), 1);
        assert_eq!(codex.kind_of("key"), Some(AccountKind::Token));
        assert_eq!(codex.kind_of("nobody"), None);
        let other = Accounts::new(records, "other");
        assert_eq!(
            (other.live_for_program(), other.in_use(), other.moves()),
            (vec![], None, vec![])
        );
        assert_eq!(
            (other.live().into_iter())
                .map(|l| (l.name, l.program))
                .collect::<Vec<_>>(),
            [
                ("key".to_string(), "claude".to_string()),
                ("plan".to_string(), "codex".to_string()),
                ("api".to_string(), "codex".to_string())
            ],
            "every program's accounts are live, each with its program"
        );
        assert_eq!(
            [other.holder("key"), other.holder("plan"), other.holder("nobody")],
            [Some("claude"), Some("codex"), None],
            "the holder of a name is its account's program, whichever the engine runs"
        );
        assert_eq!(other.every_record().len(), 6, "every record is kept");
    }

    // The records of a name before it was removed stay with the program it was added for, and the account added again
    // under it for another program starts from none. Fails where the latest addition of a name takes the records before
    // it, so that a move or a take made under one program is shown under the other.
    #[test]
    fn a_name_removed_under_one_program_and_added_under_another_leaves_its_earlier_records_with_the_first() {
        let records = vec![
            made_for("a", AccountAct::Added, "claude", 1),
            made_for("a", AccountAct::Taken, "claude", 2),
            made_for("a", AccountAct::Removed, "claude", 3),
            made_for("a", AccountAct::Added, "codex", 4),
        ];
        let claude = Accounts::new(records.clone(), "claude");
        assert_eq!(
            (live_names(&claude), claude.in_use(), claude.taken_at()),
            (vec![], None, Some(Time(2)))
        );
        let codex = Accounts::new(records.clone(), "codex");
        assert_eq!(live_names(&codex), ["a"]);
        assert_eq!(
            (codex.in_use(), codex.taken_at()),
            (None, None),
            "the take under claude is not a take under codex"
        );
        assert_eq!(codex.holder("a"), Some("codex"));
        assert_eq!(
            codex.removed(),
            Vec::<Removed>::new(),
            "added again, the credential kept under the name is the new one's and is not let go of"
        );
        let mut removed = Accounts::new(records[..3].to_vec(), "codex");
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
