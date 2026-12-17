//! The accounts, over account records of every program in any order the engine can keep them. The reference is the rule
//! of `db/schema.sql` (table `accounts`, column `program`) and decision `the-program-follows-the-account-in-use`: a row
//! that adds an account names its program; there is one account in use, the latest taken that was not removed since,
//! whichever program it was added for; the engine moves among, and takes, the accounts of the programs it can run; and
//! the credential of an account removed under any program is let go of. The reference below is written from that rule
//! alone, as a plain walk of the records, not by the code under test.

use std::collections::BTreeMap;

use driver::accounts::Accounts;
use store::{AccountAct, AccountKind, AccountRecord, AccountTaker};
use work::Time;

const PROGRAMS: [&str; 3] = ["claude", "codex", "script"];
const NAMES: [&str; 3] = ["a", "b", "c"];

/// A small deterministic generator: the same sequences on every run and every machine.
struct Dice(u64);

impl Dice {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) as usize) % n
    }
}

/// What the rule says over all the records.
#[derive(Debug, Default, PartialEq, Eq)]
struct Expected {
    live: Vec<(String, u64, AccountKind, String)>,
    in_use: Option<String>,
    moves: Vec<(u64, Option<String>, String, Option<u64>)>,
    /// Every account taken, by the owner or the engine, with the account it left.
    takes: Vec<(u64, Option<String>, String, AccountTaker)>,
    taken_at: Option<u64>,
}

fn expected(records: &[AccountRecord]) -> Expected {
    let mut out = Expected::default();
    let mut takes: Vec<String> = Vec::new();
    for r in records {
        match r.what {
            AccountAct::Added => {
                let kind = r.kind.expect("an added row says its kind");
                let program = r.program.clone().expect("an added row names its program");
                out.live.retain(|(n, _, _, _)| *n != r.name);
                out.live.push((r.name.clone(), r.at.0, kind, program));
            }
            AccountAct::Removed => {
                out.live.retain(|(n, _, _, _)| *n != r.name);
                takes.retain(|n| *n != r.name);
            }
            AccountAct::Taken => {
                out.takes.push((r.at.0, takes.last().cloned(), r.name.clone(), r.taker));
                if r.taker == AccountTaker::Engine {
                    out.moves.push((
                        r.at.0,
                        takes.last().cloned(),
                        r.name.clone(),
                        r.left_resets.map(|t| t.0),
                    ));
                }
                takes.push(r.name.clone());
                out.taken_at = Some(r.at.0);
            }
            AccountAct::OpenedToMoves | AccountAct::ClosedToMoves => {}
        }
    }
    out.moves.reverse();
    out.takes.reverse();
    out.in_use = takes.last().cloned();
    out
}

/// The kind each name was added with, the latest time it was, for whichever program it was added: an item may be pinned
/// to an account of any program, so its credential is known whichever the engine can run.
fn kinds(records: &[AccountRecord]) -> BTreeMap<String, AccountKind> {
    let mut kinds = BTreeMap::new();
    for r in records.iter().filter(|r| r.what == AccountAct::Added) {
        kinds.insert(r.name.clone(), r.kind.expect("an added row says its kind"));
    }
    kinds
}

/// The program of the account of each name that is added and not removed since, of whichever program.
fn held(records: &[AccountRecord]) -> BTreeMap<String, String> {
    let mut held = BTreeMap::new();
    for r in records {
        match r.what {
            AccountAct::Added => {
                held.insert(r.name.clone(), r.program.clone().unwrap());
            }
            AccountAct::Removed => {
                held.remove(&r.name);
            }
            AccountAct::Taken | AccountAct::OpenedToMoves | AccountAct::ClosedToMoves => {}
        }
    }
    held
}

/// The names whose latest record that adds or removes is a removal, each with the kind and the program it was added with.
fn removed(records: &[AccountRecord]) -> Vec<(String, AccountKind, String)> {
    let mut found: Vec<(String, AccountKind, String)> = Vec::new();
    for (i, r) in records.iter().enumerate() {
        found.retain(|(n, _, _)| *n != r.name);
        if r.what == AccountAct::Removed {
            let added = records[..i]
                .iter()
                .rev()
                .find(|a| a.name == r.name && a.what == AccountAct::Added)
                .expect("a removal follows an addition");
            found.push((
                r.name.clone(),
                added.kind.expect("an added row says its kind"),
                added.program.clone().expect("an added row names its program"),
            ));
        }
    }
    found
}

/// Records as the engine keeps them as the owner adds, takes and removes accounts: a name is added only where no account
/// holds it, an account is taken only where it is added, and the one in use is not removed.
fn history(seed: u64, length: usize) -> Vec<AccountRecord> {
    let mut dice = Dice(seed);
    let mut records: Vec<AccountRecord> = Vec::new();
    for at in 1..=length as u64 {
        let name = NAMES[dice.below(NAMES.len())];
        let held = held(&records);
        let in_use = expected(&records).in_use;
        let (what, kind, taker, left_resets) = match dice.below(3) {
            0 if !held.contains_key(name) => (
                AccountAct::Added,
                Some(if dice.below(2) == 0 {
                    AccountKind::Token
                } else {
                    AccountKind::Login
                }),
                AccountTaker::Owner,
                None,
            ),
            1 if held.contains_key(name) => {
                let engine = dice.below(2) == 0;
                (
                    AccountAct::Taken,
                    None,
                    if engine {
                        AccountTaker::Engine
                    } else {
                        AccountTaker::Owner
                    },
                    (engine && dice.below(2) == 0).then_some(Time(at * 10)),
                )
            }
            2 if held.contains_key(name) && in_use.as_deref() != Some(name) => {
                (AccountAct::Removed, None, AccountTaker::Owner, None)
            }
            _ => continue,
        };
        records.push(AccountRecord {
            name: name.to_string(),
            what,
            kind,
            program: (what == AccountAct::Added).then(|| PROGRAMS[dice.below(PROGRAMS.len())].to_string()),
            at: Time(at),
            taker,
            left_resets,
            left_ceiling: None,
        });
    }
    records
}

// Over many histories in which names are added again under another program after a removal, the accounts live, the one in
// use and its program, the moves the engine made, the time of the last take, the credential's kind, the holder of each
// name, the accounts the engine moves among and can take, and the credentials to let go of are those the rule gives, for
// every set of programs the engine can run. Fails where the account in use is the latest of one program alone, or where
// a record is given to a program other than the one the rule says, whatever the order of the records.
#[test]
fn the_accounts_are_those_the_rule_of_the_records_gives_over_histories_of_any_order() {
    let mut longest_live = 0;
    let mut switched_names = 0;
    let mut in_use_programs = std::collections::BTreeSet::new();
    for seed in 0..400 {
        let records = history(seed, 40);
        if records.iter().any(|r| r.what == AccountAct::Added) {
            let held_by = |name: &str| {
                records
                    .iter()
                    .filter(|r| r.name == name && r.what == AccountAct::Added)
                    .map(|r| r.program.clone().unwrap())
                    .collect::<std::collections::BTreeSet<_>>()
                    .len()
            };
            switched_names += NAMES.iter().filter(|n| held_by(n) > 1).count();
        }
        let want = expected(&records);
        for runnable in [&PROGRAMS[..], &PROGRAMS[..1], &PROGRAMS[1..], &[]] {
            let accounts = Accounts::new(records.clone(), runnable);
            let context = format!("seed {seed}, runnable {runnable:?}, records {records:#?}");
            let live: Vec<(String, u64, AccountKind, String)> = (accounts.live().into_iter())
                .map(|l| (l.name, l.added.0, l.kind, l.program))
                .collect();
            longest_live = longest_live.max(live.len());
            assert_eq!(live, want.live, "live: {context}");
            let movable: Vec<String> = (accounts.live_runnable().into_iter()).map(|l| l.name).collect();
            let should: Vec<String> = (want.live.iter())
                .filter(|(_, _, _, program)| runnable.contains(&program.as_str()))
                .map(|(name, ..)| name.clone())
                .collect();
            assert_eq!(movable, should, "moved among: {context}");
            assert_eq!(accounts.in_use().map(str::to_string), want.in_use, "in use: {context}");
            let program = want.in_use.as_ref().and_then(|name| held(&records).get(name).cloned());
            in_use_programs.extend(program.clone());
            assert_eq!(
                accounts.in_use_program().map(str::to_string),
                program,
                "program in use: {context}"
            );
            let moves: Vec<_> = (accounts.moves_since(Time(0)))
                .filter(|m| m.by == AccountTaker::Engine)
                .map(|m| (m.at.0, m.from, m.to, m.left_resets.map(|t| t.0)))
                .collect();
            assert_eq!(moves, want.moves, "moves: {context}");
            let takes: Vec<_> = (accounts.moves_since(Time(0)))
                .map(|m| (m.at.0, m.from, m.to, m.by))
                .collect();
            assert_eq!(takes, want.takes, "every take: {context}");
            assert_eq!(accounts.taken_at().map(|t| t.0), want.taken_at, "taken at: {context}");
            for name in NAMES {
                assert_eq!(
                    accounts.is_runnable(name),
                    held(&records)
                        .get(name)
                        .is_some_and(|program| runnable.contains(&program.as_str())),
                    "is runnable {name}: {context}"
                );
                assert_eq!(
                    accounts.kind_of(name),
                    kinds(&records).get(name).copied(),
                    "kind of {name}: {context}"
                );
                assert_eq!(
                    accounts.holder(name).map(str::to_string),
                    held(&records).get(name).cloned(),
                    "holder of {name}: {context}"
                );
            }
            assert_eq!(accounts.removed(), removed(&records), "removed: {context}");
            assert_eq!(accounts.every_record(), records.as_slice(), "every record: {context}");
        }
    }
    assert!(
        longest_live >= 2,
        "the histories hold more than one account live at once"
    );
    assert!(
        switched_names > 20,
        "the histories add a name again under another program"
    );
    assert_eq!(
        in_use_programs.len(),
        PROGRAMS.len(),
        "the account in use is of each program in some history"
    );
}
