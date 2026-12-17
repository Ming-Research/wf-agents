//! The accounts the agents run under, as the loop opens on them: it starts whatever keeps the tokens says, and lets go
//! of the tokens of the accounts removed, until they are.

use std::sync::Arc;

use service::{Carriers, Fault, KeptTokens, Scripted, Service, Token, Tokens, TokioClock};
use store::{AccountAct, AccountRecord, Storage, Store};
use work::Time;

use crate::works::{START, trial_flow};

/// A store in a directory of its own, holding these records of accounts, a millisecond apart, each account added for
/// `claude`, the program the engine runs.
fn holding(records: &[(&str, AccountAct)]) -> (tempfile::TempDir, Store) {
    let records: Vec<(&str, AccountAct, &str)> = records.iter().map(|(name, what)| (*name, *what, "claude")).collect();
    holding_for(&records)
}

/// A store as [`holding`] makes one, each account added for the program its record names.
fn holding_for(records: &[(&str, AccountAct, &str)]) -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().expect("a directory for the store");
    let mut store = Store::open(dir.path().join("store.sqlite")).expect("the store opens");
    for (n, (name, what, program)) in (0..).zip(records) {
        let record = AccountRecord {
            name: name.to_string(),
            what: *what,
            kind: (*what == AccountAct::Added).then_some(store::AccountKind::Token),
            program: (*what == AccountAct::Added).then(|| program.to_string()),
            at: Time(START.0 + n),
            taker: store::AccountTaker::Owner,
            left_resets: None,
            left_ceiling: None,
        };
        store.keep_account(&record).expect("the record is kept");
    }
    (dir, store)
}

/// The scripted carriers, the tokens kept by these.
fn keeping(tokens: &Arc<KeptTokens>) -> Carriers {
    let mut carriers = Scripted::new(Default::default()).carriers(&crate::works::projects());
    let kept: Arc<dyn Tokens> = tokens.clone();
    carriers.tokens = kept;
    carriers
}

/// The loop opened on the store with the trial flow and these carriers, or what kept it from opening.
fn opened(store: Store, carriers: Carriers) -> Result<(), Fault> {
    let clock = Arc::new(TokioClock::new(START));
    Service::open(
        Box::new(store),
        vec![trial_flow(), repo_flows::home(), repo_flows::deliver()],
        carriers,
        clock,
        driver::Launch::new("test", &["claude"]),
    )
    .map(drop)
}

// What keeps the tokens being missing stops no start: an account in use whose token cannot be given fails each round
// as a command line that cannot run, which the wait every work shares holds, and the owner is shown why.
#[tokio::test(start_paused = true)]
async fn the_engine_starts_under_an_account_whose_tokens_cannot_be_given() {
    let tokens = Arc::new(KeptTokens::refusing("/usr/bin/security is not there"));
    let (_dir, store) = holding(&[("work", AccountAct::Added), ("work", AccountAct::Taken)]);
    assert_eq!(opened(store, keeping(&tokens)), Ok(()));
}

// As the engine opens, the token of every account whose latest record is its removal is let go of: one removed before
// a stop, or whose token could not be let go of then. An account removed and added again keeps its token.
#[tokio::test(start_paused = true)]
async fn the_tokens_of_the_accounts_removed_are_let_go_of_as_the_engine_opens() {
    let tokens = Arc::new(KeptTokens::new());
    for name in ["work", "old", "again"] {
        let token = Token::new(format!("sk-ant-oat01-{name}"));
        tokens.keep(name, &token).expect("kept");
    }
    let (_dir, store) = holding(&[
        ("work", AccountAct::Added),
        ("old", AccountAct::Added),
        ("again", AccountAct::Added),
        ("work", AccountAct::Taken),
        ("old", AccountAct::Removed),
        ("again", AccountAct::Removed),
        ("again", AccountAct::Added),
    ]);
    assert_eq!(opened(store, keeping(&tokens)), Ok(()));
    assert_eq!(tokens.names(), ["again", "work"]);
}

// The token of an account removed is let go of whichever program it was added for: the engine runs another program than
// the account's, and the credential kept under its name is still the account's. Fails where only the accounts of the
// program the engine runs are let go of, which leaves a removed account's token in the keychain for good.
#[tokio::test(start_paused = true)]
async fn the_token_of_an_account_removed_for_another_program_is_let_go_of_as_the_engine_opens() {
    let tokens = Arc::new(KeptTokens::new());
    for name in ["theirs", "ours"] {
        let token = Token::new(format!("sk-ant-oat01-{name}"));
        tokens.keep(name, &token).expect("kept");
    }
    let (_dir, store) = holding_for(&[
        ("theirs", AccountAct::Added, "codex"),
        ("ours", AccountAct::Added, "claude"),
        ("theirs", AccountAct::Removed, "codex"),
    ]);
    assert_eq!(opened(store, keeping(&tokens)), Ok(()));
    assert_eq!(tokens.names(), ["ours"]);
}
