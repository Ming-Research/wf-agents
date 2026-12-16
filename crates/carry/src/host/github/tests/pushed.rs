//! A push GitHub refuses: what only keeps GitHub from taking it for now (it fails on its own) holds what asked, and
//! every other refusal is said as it was. The words are the ones git gave in the engine's records of 86 refused pushes
//! (`research/transient-github-failures.md`), with the commits and the branches made fit.

use super::*;
use decide::Obstacle;
use decide::run::Failure;

const SHA: &str = "0123456789abcdef0123456789abcdef01234567";

/// What git says of a push the server rejected with this reason, as `git push` prints it.
fn rejected(branch: &str, reason: &str) -> String {
    format!(
        "To https://github.com/o/r.git\n ! [remote rejected]     {SHA} -> {branch} ({reason})\nerror: failed to push \
         some refs to 'https://github.com/o/r.git'."
    )
}

// GitHub says `failed` where it gives no reason, and `Internal Server Error` for a fault of its own, as a push it
// could not take was rejected in the engine's records, 80 times; a line its own server prints (`remote:`) that it
// could not write a file is the same fault. Each is told apart from a refusal for a reason GitHub names, from words
// git itself printed, and from the reasons that were seen once and with no proof that asking again passed.
#[test]
fn a_push_is_a_fault_of_githubs_where_it_says_failed_or_internal_server_error_or_that_its_server_could_not_write() {
    for words in [
        rejected("work-422-26e0fade", "failed"),
        rejected("wf-try/work-32-26e0fade/call/68", "failed"),
        rejected("wf-try/work-32-26e0fade/call/68", "Internal Server Error"),
        "remote: error: unable to write file /data/repositories/4/nw/42/b2/43/1286977593/1434043762.git/objects/ghq_sapK2zQxSZA/pack/pack-ecfdb8643846ff4d07b7116f680e74aac4e7.pack\n".to_string()
            + &rejected("wf-try/work-32-26e0fade/call/96", "unpacker error"),
    ] {
        assert_eq!(push_fault(&words), Some(Obstacle::Fault), "{words}");
    }
    for words in [
        rejected(
            "work-1",
            "refusing to allow an OAuth App to create or update workflow `.github/workflows/fast.yml` without `workflow` scope",
        ),
        rejected("main", "protected branch hook declined"),
        rejected("work-1", "permission denied"),
        rejected("work-1", "pre-receive hook declined"),
        rejected("work-1", "missing necessary objects"),
        rejected("work-1", "fatal error in commit_refs_rules"),
        rejected("work-1", "Failed to update"),
        format!(" ! [rejected]        {SHA} -> work-1 (non-fast-forward)\nerror: failed to push some refs"),
        // Words of the local git, not of GitHub's server.
        "error: unable to write file .git/objects/pack/tmp_pack_x".to_string(),
        "fatal: unable to write file".to_string(),
        "an unfailed ref (failed) is no rejection".to_string(),
        String::new(),
    ] {
        assert_eq!(push_fault(&words), None, "{words}");
    }
}

// The commit a call of `run_tests` pushes to run it, and the commit a check pushes, that GitHub's server fails to take is held:
// the call is not given the failure as a result of the check, and the check's round is waited out and counts toward
// no pause. A push the server rejects with its hook, which says nothing of a fault, is a refusal no wait mends.
#[tokio::test]
async fn a_push_githubs_server_fails_to_take_is_held_and_one_it_rejects_for_a_reason_is_not() {
    let run = super::fast::named(&["tools::tests::a"], &[]);
    for (said, held) in [
        ("error: unable to write file /data/x.git/objects/pack/pack-1.pack", true),
        ("", false),
        ("error: this branch is protected", false),
    ] {
        let hub = Hub::new();
        let head = hub.committed().await;
        hub.github().refuse_pushes(said);
        let failed = hub.named_failed(&run).await.expect_err(said);
        assert_eq!(hub.github().looked().len(), 1, "the lookup ran beside the push");
        assert!(hub.dispatched().is_empty(), "the refused push must stop the dispatch");
        assert!(failed.why.contains("was refused"), "{said}: {failed:?}");
        let expected = held.then_some(Obstacle::Fault);
        assert_eq!(failed.hindrance.map(|h| h.obstacle), expected, "{said}: {failed:?}");
        assert_eq!(failed.kind, held.then_some(Failure::Held), "{said}: {failed:?}");
        let failed = hub.failing(&head).await.expect_err(said);
        assert_eq!(
            failed.hindrance.map(|h| h.obstacle),
            expected,
            "the check: {said}: {failed:?}"
        );
        assert_eq!(
            failed.kind,
            held.then_some(Failure::Held),
            "the check: {said}: {failed:?}"
        );
    }
}

// What git prints of a push is read as lines, so the line ends git or a proxy gives and the indent of a line change
// nothing; and a refusal that GitHub words in its own lines, with a reason it names, is no fault whatever else the
// output says (the porcelain format of `git push`: `! [remote rejected] <from> -> <to> (<reason>)`).
#[test]
fn a_push_is_read_by_its_lines_and_a_named_reason_is_a_refusal_whatever_else_is_said() {
    let crlf = rejected("work-1", "failed").replace('\n', "\r\n");
    let spaced = format!(
        "  {}  ",
        rejected("work-1", "Internal Server Error").lines().nth(1).unwrap()
    );
    let after_a_hook = format!(
        "remote: Resolving deltas: 100% (3/3), completed with 3 local objects.\n{}",
        rejected("work-1", "failed")
    );
    let indented = format!(
        "   remote: error: unable to write file /data/x.git/objects/pack/pack-1.pack\n{}",
        rejected("work-1", "unpacker error")
    );
    for words in [crlf, spaced, after_a_hook, indented] {
        assert_eq!(push_fault(&words), Some(Obstacle::Fault), "{words:?}");
    }
    for words in [
        // A reason GitHub names, with lines of its own before it.
        format!(
            "remote: error: GH013: Repository rule violations found for refs/heads/work-1.\nremote: - Cannot update this protected ref.\n{}",
            rejected("work-1", "push declined due to repository rule violations")
        ),
        "remote: Permission to o/r.git denied to the-app.\nfatal: unable to access 'https://github.com/o/r.git/': The requested URL returned error: 403".to_string(),
        // `failed` as the end of a line that is no remote rejection.
        format!(" ! [rejected]        {SHA} -> work-1 (failed)"),
        format!("{SHA} -> work-1 (failed)"),
        // A reason that holds the word and says more.
        rejected("work-1", "hook declined (failed)"),
        rejected("work-1", "failed to update ref"),
        rejected("work-1", "internal server error"),
        // The prefix of a line that is not the server's.
        "hint: remote: unable to write file x".to_string(),
    ] {
        assert_eq!(push_fault(&words), None, "{words:?}");
    }
}

#[test]
fn a_trial_ref_read_failure_keeps_the_wait_and_both_reasons() {
    let retry = Some(decide::Retry::In(73));
    let push = Failed::from("the server refused to create the trial branch");
    let read = Failed::held("the App token request received HTTP 429", Obstacle::Limit, retry);
    assert_eq!(
        trial_after_refusal(push, Err(read)),
        Err(Failed::held(
            "the server refused to create the trial branch\nthe App token request received HTTP 429",
            Obstacle::Limit,
            retry,
        ))
    );

    let push = Failed::held("the push was interrupted", Obstacle::Network, None);
    let read = Failed::refused("the trial ref could not be listed");
    assert_eq!(
        trial_after_refusal(push, Err(read)),
        Err(Failed::held(
            "the push was interrupted\nthe trial ref could not be listed",
            Obstacle::Network,
            None
        ))
    );
}

#[test]
fn an_absent_trial_ref_keeps_the_original_push_error() {
    let push = Failed::refused("the update hook declined the push");
    assert_eq!(trial_after_refusal(push.clone(), Ok(None)), Err(push));
}
