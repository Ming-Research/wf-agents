//! The accounts of the agents' program the engine runs, over account records of every program in any order the engine
//! can keep them. The reference is the rule of `db/schema.sql` (table `accounts`, column `program`): a row that adds an
//! account names its program, and a row that takes or removes one belongs to the program of the latest row that added
//! its name before it; only the accounts of the program the engine runs are used, and the credential of an account
//! removed under any program is let go of. The reference below is written from that rule alone, as a plain walk of the
//! records for each program, not by the code under test.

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

/// What the rule says of one program over all the records.
#[derive(Debug, Default, PartialEq, Eq)]
struct Expected {
    live: Vec<(String, u64, AccountKind)>,
    in_use: Option<String>,
    moves: Vec<(u64, Option<String>, String, Option<u64>)>,
    taken_at: Option<u64>,
}

fn expected(records: &[AccountRecord], program: &str) -> Expected {
    let mut belongs: BTreeMap<&str, &str> = BTreeMap::new();
    let mut out = Expected::default();
    let mut takes: Vec<String> = Vec::new();
    for r in records {
        if r.what == AccountAct::Added {
            belongs.insert(&r.name, r.program.as_deref().expect("an added row names its program"));
        }
        if belongs.get(r.name.as_str()) != Some(&program) {
            continue;
        }
        match r.what {
            AccountAct::Added => {
                let kind = r.kind.expect("an added row says its kind");
                out.live.retain(|(n, _, _)| *n != r.name);
                out.live.push((r.name.clone(), r.at.0, kind));
            }
            AccountAct::Removed => {
                out.live.retain(|(n, _, _)| *n != r.name);
                takes.retain(|n| *n != r.name);
            }
            AccountAct::Taken => {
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
        }
    }
    out.moves.reverse();
    out.in_use = takes.last().cloned();
    out
}

/// The kind each name was added with, the latest time it was, for whichever program it was added: an item may be pinned
/// to an account of any program, so its credential is known whichever the engine runs.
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
            AccountAct::Taken => {}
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

/// Records as the engine keeps them as the owner adds, takes and removes accounts while the program it runs changes
/// now and then: a name is added only where no account holds it, and an account is taken or removed only where it is
/// one of the program the engine runs, the one in use not being removed.
fn history(seed: u64, length: usize) -> Vec<AccountRecord> {
    let mut dice = Dice(seed);
    let mut records: Vec<AccountRecord> = Vec::new();
    let mut running = PROGRAMS[dice.below(PROGRAMS.len())];
    for at in 1..=length as u64 {
        if dice.below(4) == 0 {
            running = PROGRAMS[dice.below(PROGRAMS.len())];
        }
        let name = NAMES[dice.below(NAMES.len())];
        let held = held(&records);
        let mine = held.get(name).is_some_and(|p| p == running);
        let in_use = expected(&records, running).in_use;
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
            1 if mine => {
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
            2 if mine && in_use.as_deref() != Some(name) => (AccountAct::Removed, None, AccountTaker::Owner, None),
            _ => continue,
        };
        records.push(AccountRecord {
            name: name.to_string(),
            what,
            kind,
            program: (what == AccountAct::Added).then(|| running.to_string()),
            at: Time(at),
            taker,
            left_resets,
        });
    }
    records
}

// Over many histories in which the program the engine runs changes now and then and names are added again under another
// program after a removal, the accounts used under each program, the one in use, the moves the engine made, the time of
// the last take, the credential's kind, the holder of each name and the credentials to let go of are those the rule
// gives. Fails where a record is given to a program other than the one the rule says, whatever the order of the
// records.
#[test]
fn the_accounts_of_each_program_are_those_the_rule_of_the_records_gives_over_histories_of_any_order() {
    let mut longest_live = 0;
    let mut switched_names = 0;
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
        for program in PROGRAMS {
            let accounts = Accounts::new(records.clone(), program);
            let want = expected(&records, program);
            let context = format!("seed {seed}, program {program}, records {records:#?}");
            let live: Vec<(String, u64, AccountKind)> = (accounts.live_for_program().into_iter())
                .map(|l| (l.name, l.added.0, l.kind))
                .collect();
            longest_live = longest_live.max(live.len());
            assert_eq!(live, want.live, "live: {context}");
            assert_eq!(accounts.in_use().map(str::to_string), want.in_use, "in use: {context}");
            let moves: Vec<_> = (accounts.moves().into_iter())
                .map(|m| (m.at.0, m.from, m.to, m.left_resets.map(|t| t.0)))
                .collect();
            assert_eq!(moves, want.moves, "moves: {context}");
            assert_eq!(accounts.taken_at().map(|t| t.0), want.taken_at, "taken at: {context}");
            for name in NAMES {
                assert_eq!(
                    accounts.is_live_for_program(name),
                    want.live.iter().any(|(n, _, _)| n == name),
                    "is live {name}: {context}"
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
}
