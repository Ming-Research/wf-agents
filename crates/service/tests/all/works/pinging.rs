//! A keep-warm ping runs beside no round of its line and no letting go of what its work holds: these wait for the
//! ping to end (`Pinging`'s own tests in the crate try each, where a work has two lines).

use decide::{Decision, End};
use engine::Event;
use service::{Account, Act};

use crate::works::Trial;

#[tokio::test(start_paused = true)]
async fn a_work_cancelled_while_its_session_is_pinged_lets_go_of_what_it_holds_once_the_ping_has_ended() {
    let mut trial = Trial::warm();
    let (_, work) = trial.add("Greet the user", &[]);
    trial.act(work, Act::Resume { why: None }).unwrap();
    // The plan's run reaches its limit and calls the owner: the line's session waits, and is pinged before the cache
    // lets it go.
    trial.until_the_owners_call(work).await;
    while trial.pinged().is_empty() {
        trial.step().await.expect("the ping is due within the hour");
    }
    assert_eq!(trial.pinged(), [work].into());
    // Cancelled while the ping runs in its worktree, the work withdraws its call and lets go of what it holds only
    // once the ping has ended.
    trial.act(work, Act::Cancel { why: None }).unwrap();
    assert_eq!(trial.decision(work), Decision::Ended(End::Cancelled));
    assert!(trial.step().await.is_none(), "nothing is let go beside the ping");
    trial.ping_ends();
    assert!(
        matches!(trial.step().await, Some(Event::Pinged { failed: None, .. })),
        "the ping's end"
    );
    assert_eq!(
        trial.step().await,
        Some(Event::Released),
        "what the work held is let go"
    );
    assert!(trial.step().await.is_none());
}

// A keep-warm ping is handed out with the account in use, which the session's last call ran under, and its credential
// kind as the store recorded the account: not with none, which would fail the ping as a command that cannot run.
// Milliseconds of the paused clock, nothing run.
#[tokio::test(start_paused = true)]
async fn a_keep_warm_ping_is_handed_out_with_the_account_in_use() {
    let mut trial = Trial::warm();
    let (_, work) = trial.add("Greet the user", &[]);
    trial.act(work, Act::Resume { why: None }).unwrap();
    trial.until_the_owners_call(work).await;
    while trial.pinged().is_empty() {
        trial.step().await.expect("the ping is due within the hour");
    }
    let accounts = trial.ping_accounts();
    assert_eq!(
        accounts,
        [Some(Account {
            name: "work".to_string(),
            kind: store::AccountKind::Token,
        })]
    );
}
