//! The accounts the agents' program may run under, as the store keeps them: each a name the owner gives, whose token is
//! kept outside the engine, added, removed and taken by the owner as the one the agents run under. They are the
//! engine's own state, as the switches are: the driver reads them as it opens and changes them as the owner acts, and the
//! page asks the driver.
//!
//! The account in use is the latest taken that has not been removed since; the program runs under no credential but
//! the owner's accounts (decision no-default-credential). With none in use, a round, a ping or a fork that needs it is
//! handed out all the same, and fails as its token cannot be given. A try of a round records the account it ran under
//! by its name, apart from the directory of the program's settings it ran with; a try kept before accounts were, none.

use std::collections::BTreeMap;

use store::{AccountAct, AccountKind, AccountRecord, AccountTaker};
use work::Time;

use crate::outage::Limit;

/// The accounts, as the records the store keeps of them say.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Accounts {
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

/// An account that has been added and not removed since: its name, when it was added, and what its credential is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Live {
    pub name: String,
    pub added: Time,
    pub kind: AccountKind,
}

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

/// What the credential of the account of this name was as the latest of these records added it; none where none did.
fn kind_before(records: &[AccountRecord], name: &str) -> Option<AccountKind> {
    (records.iter().rev())
        .find(|r| r.name == name && r.what == AccountAct::Added)
        // default: the store keeps a kind on every row that adds an account (its CHECK), so a record with none is only
        // one built by hand, whose credential is a token as every earlier one was.
        .map(|r| r.kind.unwrap_or(AccountKind::Token))
}

impl Accounts {
    /// The accounts the records say, in the order they were kept.
    pub fn new(records: Vec<AccountRecord>) -> Accounts {
        Accounts { records }
    }

    /// Every record, in the order they were kept.
    pub fn records(&self) -> &[AccountRecord] {
        &self.records
    }

    /// Adds a record after the others.
    pub(crate) fn push(&mut self, record: AccountRecord) {
        self.records.push(record);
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

    /// The accounts added and not removed since, in the order they were added.
    pub fn live(&self) -> Vec<Live> {
        let mut live: Vec<Live> = Vec::new();
        for record in &self.records {
            match record.what {
                AccountAct::Added => {
                    live.retain(|l| l.name != record.name);
                    live.push(Live {
                        name: record.name.clone(),
                        added: record.at,
                        // default: the store keeps a kind on every row that adds an account (its CHECK), so a record
                        // with none is only one built by hand, whose credential is a token as every earlier one was.
                        kind: record.kind.unwrap_or(AccountKind::Token),
                    });
                }
                AccountAct::Removed => live.retain(|l| l.name != record.name),
                AccountAct::Taken => {}
            }
        }
        live
    }

    /// Whether an account of this name is added and not removed since.
    pub fn is_live(&self, name: &str) -> bool {
        self.live().iter().any(|l| l.name == name)
    }

    /// The accounts whose latest record is a removal, each with what its credential was as it was added: the accounts
    /// whose credentials are to be let go of, until they are.
    pub fn removed(&self) -> Vec<(String, AccountKind)> {
        let mut removed: Vec<(String, AccountKind)> = Vec::new();
        for (i, record) in self.records.iter().enumerate() {
            removed.retain(|(name, _)| *name != record.name);
            if record.what == AccountAct::Removed
                && let Some(kind) = kind_before(&self.records[..i], &record.name)
            {
                removed.push((record.name.clone(), kind));
            }
        }
        removed
    }

    /// What the credential of the account of this name is, as it was added, the latest time it was; none where none of
    /// the name was ever added. An account removed is still known by what its credential was, which is what is let go
    /// of.
    pub fn kind_of(&self, name: &str) -> Option<AccountKind> {
        kind_before(&self.records, name)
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
        limits: &BTreeMap<String, Limit>,
        now: Time,
    ) -> (Option<String>, Option<Instead>) {
        let in_use = self.in_use().map(str::to_string);
        let at_limit = |name: &str| {
            (limits.get(name))
                .and_then(|limit| limit.resets)
                .is_some_and(|resets| resets > now)
        };
        match account {
            Some(name) if self.is_live(name) => match &in_use {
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

    fn record(name: &str, what: AccountAct, at: u64) -> AccountRecord {
        AccountRecord {
            name: name.to_string(),
            what,
            kind: (what == AccountAct::Added).then_some(store::AccountKind::Token),
            at: Time(at),
            taker: store::AccountTaker::Owner,
            left_resets: None,
        }
    }

    #[test]
    fn the_account_in_use_is_the_latest_taken_that_was_not_removed_since() {
        let mut accounts = Accounts::default();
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
        let mut accounts = Accounts::default();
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
            [("sign-in".to_string(), store::AccountKind::Login)],
            "a removed login is let go of as a login"
        );
        assert_eq!(accounts.kind_of("sign-in"), Some(store::AccountKind::Login));
        assert_eq!(accounts.kind_of("plan"), Some(store::AccountKind::Token));
        assert_eq!(accounts.kind_of("never"), None);
    }

    #[test]
    fn the_moves_are_the_accounts_the_engine_took_newest_first_each_with_the_account_it_left() {
        let mut accounts = Accounts::default();
        let by_engine = |name: &str, at: u64, left_resets: Option<u64>| AccountRecord {
            name: name.to_string(),
            what: AccountAct::Taken,
            kind: None,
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
        let mut accounts = Accounts::default();
        accounts.push(record("work", AccountAct::Added, 1));
        accounts.push(record("home", AccountAct::Added, 2));
        accounts.push(record("home", AccountAct::Taken, 3));
        accounts.push(record("old", AccountAct::Added, 4));
        accounts.push(record("old", AccountAct::Removed, 5));
        let (none, now) = (BTreeMap::new(), Time(100));
        assert_eq!(
            accounts.of_session(Some("work"), &none, now),
            (Some("work".to_string()), None)
        );
        assert_eq!(
            accounts.of_session(Some("old"), &none, now),
            (Some("home".to_string()), Some(Instead::Removed("old".to_string()))),
            "a removed account's session runs under the one in use, saying which was removed"
        );
        assert_eq!(
            accounts.of_session(None, &none, now),
            (Some("home".to_string()), Some(Instead::NoAccount)),
            "a session last run under no account runs under the one in use, saying so"
        );
        assert_eq!(
            Accounts::default().of_session(None, &none, now),
            (None, Some(Instead::NoAccount)),
            "with none in use, under none: its token cannot be given"
        );
        assert_eq!(accounts.removed(), [("old".to_string(), store::AccountKind::Token)]);
        accounts.push(record("old", AccountAct::Added, 6));
        assert_eq!(
            accounts.removed(),
            Vec::<(String, store::AccountKind)>::new(),
            "added again, its token is the new one"
        );
        accounts.push(record("work", AccountAct::Removed, 7));
        assert_eq!(accounts.removed(), [("work".to_string(), store::AccountKind::Token)]);
    }

    #[test]
    fn a_session_whose_account_is_at_its_limit_runs_under_the_one_in_use_saying_so_until_the_limit_resets() {
        let mut accounts = Accounts::default();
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
            accounts.of_session(Some("work"), &limit(Some(200)), Time(100)),
            (Some("home".to_string()), Some(Instead::AtLimit("work".to_string()))),
            "its limit resets later: the one in use, saying the session's is at its limit"
        );
        assert_eq!(
            accounts.of_session(Some("work"), &limit(Some(200)), Time(200)),
            (Some("work".to_string()), None),
            "its limit has reset: its own, whose cache holds the session"
        );
        assert_eq!(
            accounts.of_session(Some("work"), &limit(None), Time(100)),
            (Some("work".to_string()), None),
            "when its limit resets was not said: its own, not known to be at its limit"
        );
        assert_eq!(
            accounts.of_session(Some("home"), &limit(Some(200)), Time(100)),
            (Some("home".to_string()), None),
            "another account's limit is no reason"
        );
        let home = BTreeMap::from([("home".to_string(), limit(Some(200))["work"])]);
        assert_eq!(
            accounts.of_session(Some("home"), &home, Time(100)),
            (Some("home".to_string()), None),
            "the session's account is the one in use: no other would serve"
        );
        let mut none_in_use = Accounts::default();
        none_in_use.push(record("work", AccountAct::Added, 1));
        assert_eq!(
            none_in_use.of_session(Some("work"), &limit(Some(200)), Time(100)),
            (Some("work".to_string()), None),
            "with none in use, its own: none other would serve"
        );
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
