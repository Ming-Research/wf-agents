//! A round runs under the account it was handed out with: the stand-in for the program is given that account's token
//! and the engine's directory, and the credentials scrubbed from what it runs, while each try records the account by
//! its name and the directory; the token is in no argument, no message, no file the engine keeps and no record of the
//! store, and what the service says of the account's usage is kept under it. With accounts added and none in use, a
//! round runs nothing and fails as a command line that cannot run, the wait every work shares holding every work until
//! the owner takes one. A token what keeps the tokens cannot give fails the round so too, in its words, and the program
//! is not run.

use std::path::{Path, PathBuf};

use decide::run::Failure;
use service::{AccountChange, Message, Token, Tokens};
use store::AccountAct;
use tokio::sync::oneshot;
use work::Back;

use crate::real::{ACCOUNT, Fake, On, Real, TOKEN, USED, ended};

/// The token the tests keep for the account `work`.
const SECRET: &str = "sk-ant-oat01-a-token-of-the-tests";

/// What the words beside the flows say where no account is in use.
const NO_ACCOUNT: &str = "No account is in use: choose one on the Settings view.";

/// The owner adds the account of this name and takes it, which the loop takes.
fn added_and_taken(real: &mut Real, name: &str) {
    for what in [AccountAct::Added, AccountAct::Taken] {
        done(real, name, what);
    }
}

/// The owner does this to the account of this name, which the loop takes.
fn done(real: &mut Real, name: &str, what: AccountAct) {
    let (reply, mut answer) = oneshot::channel();
    let change = match what {
        AccountAct::Added => AccountChange::Add {
            kind: store::AccountKind::Token,
            program: real.program.clone(),
            heard: None,
        },
        AccountAct::Removed => AccountChange::Remove,
        AccountAct::Taken => AccountChange::Take,
        AccountAct::OpenedToMoves => AccountChange::OpenToMoves { open: true },
        AccountAct::ClosedToMoves => AccountChange::OpenToMoves { open: false },
    };
    let account = Message::Account {
        name: name.to_string(),
        change,
        reply,
    };
    real.service.take(account).expect("the loop takes it");
    answer.try_recv().expect("answered").expect("the account is changed");
}

/// Why the work's first round that failed failed, and of what kind; none where none has.
fn failed(real: &Real, work: store::WorkNumber) -> Option<(String, Failure)> {
    (real.work(work).back.values()).find_map(|back| match &**back {
        Back::Failed { why, failure, .. } => Some((why.clone(), *failure)),
        _ => None,
    })
}

/// What the stand-in kept of the call of this number: what it was given in this variable, by the file's extension.
fn given(real: &Real, n: usize, what: &str) -> String {
    let path = real.calls_dir().join(format!("{n}.{what}"));
    std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("{}: {err}", path.display()))
}

/// Every file under the directory whose bytes hold the text. A directory or file that cannot be read is a failure that
/// names its path.
fn holding(dir: &Path, text: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let entries = std::fs::read_dir(dir).unwrap_or_else(|err| panic!("{}: {err}", dir.display()));
    for entry in entries {
        let entry = entry.expect("an entry of the directory");
        let path = entry.path();
        let kind = entry
            .file_type()
            .unwrap_or_else(|err| panic!("{}: {err}", path.display()));
        if kind.is_dir() {
            found.extend(holding(&path, text));
        } else if kind.is_file() {
            let bytes = std::fs::read(&path).unwrap_or_else(|err| panic!("{}: {err}", path.display()));
            if bytes.windows(text.len()).any(|w| w == text.as_bytes()) {
                found.push(path);
            }
        }
    }
    found
}

/// A directory that is not there is a failure that names it, not a directory that holds nothing.
#[test]
#[should_panic(expected = "no-such-directory-of-the-holding-test")]
fn holding_panics_on_a_directory_that_is_not_there() {
    holding(Path::new("no-such-directory-of-the-holding-test"), SECRET);
}

/// A file that cannot be read is a failure that names its path, not a file that holds nothing. Its mode refuses the
/// owner, which needs a user the mode binds: under root the premise fails first, and says so.
#[test]
#[should_panic(expected = "unreadable.txt")]
fn holding_panics_on_a_file_that_cannot_be_read() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().expect("a directory");
    let path = dir.path().join("unreadable.txt");
    std::fs::write(&path, SECRET).expect("the file is written");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).expect("the file is made unreadable");
    assert!(
        std::fs::read(&path).is_err(),
        "the file is still readable: this test needs a user the mode refuses, not root"
    );
    holding(dir.path(), SECRET);
}

// Three rounds of the stand-in, with git: about a second.
#[tokio::test]
async fn a_round_runs_under_the_account_in_use_given_its_token_and_recording_its_name_and_the_token_is_kept_nowhere() {
    let mut real = Real::trial(Fake {
        says_usage: true,
        ..Fake::default()
    });
    real.tokens.keep("work", &Token::new(SECRET.to_string())).unwrap();
    added_and_taken(&mut real, "work");
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| ended(&real.decision(work))).await;
    let calls = real.calls();
    assert_eq!(calls.len(), 3);
    let profile = real.data.join("profile").display().to_string();
    let home = real.data.join("home").display().to_string();
    for call in &calls {
        let n = call.n;
        assert_eq!(
            given(&real, n, "token"),
            SECRET,
            "call {n} runs under the account's token"
        );
        assert_eq!(
            given(&real, n, "profile"),
            profile,
            "call {n} runs in the engine's directory"
        );
        assert_eq!(
            given(&real, n, "home"),
            home,
            "call {n} runs in the engine's own home, not the owner's"
        );
        assert_eq!(
            given(&real, n, "scrub"),
            "1",
            "call {n} has its commands' credentials scrubbed"
        );
        assert!(!call.args.iter().any(|a| a.contains(SECRET)), "{:?}", call.args);
        assert!(!call.stdin.contains(SECRET));
    }
    let kept = real.work(work);
    assert!(!kept.ran.is_empty());
    for ran in &kept.ran {
        assert_eq!(
            (ran.on.account.as_deref(), ran.on.directory.as_deref()),
            (Some("work"), Some(profile.as_str())),
            "the try records the account by its name, and the directory"
        );
    }
    assert!(real.data.join("profile").is_dir(), "the engine made its directory");
    assert!(real.data.join("home").is_dir(), "the engine made the home it gives");
    // What the service said of the account's week, under the account the rounds were handed out with.
    let usage = real
        .service
        .driver()
        .usage()
        .of("work")
        .cloned()
        .expect("the account's usage");
    let Some((_, driver::Said::Windows(windows))) = usage.seen else {
        panic!("no windows were said");
    };
    assert_eq!(windows.len(), 1);
    assert_eq!(
        (windows[0].name.as_str(), windows[0].utilization),
        ("seven_day", Some(USED))
    );
    assert_eq!(
        real.service.driver().usage().of("tests").and_then(|u| u.seen.clone()),
        None
    );
    assert_eq!(
        holding(&real.data, SECRET),
        Vec::<PathBuf>::new(),
        "kept in a file of the engine's"
    );
}

/// The token the tests keep for the account `second`, which the owner takes while a work waits.
const OTHER: &str = "sk-ant-oat01-the-second-account";

// The account is taken while the work waits for the owner's answer: the build entered again for the answer goes on in
// the session its first run began, with the stand-in given the second account's token and not the first's, and each try
// records the account it ran under. Fails where a line begins a new session for another account, or its round is given
// the token of the account in use when the line began. The plan's, the build's and the build's second run: about 120 ms
// in the CI's own times.
#[tokio::test]
async fn a_line_goes_on_in_its_session_under_the_account_taken_while_the_work_waited() {
    let fake = Fake {
        question_first: true,
        ..Fake::default()
    };
    let mut real = Real::trial(fake);
    real.tokens.keep("second", &Token::new(OTHER.to_string())).unwrap();
    done(&mut real, "second", AccountAct::Added);
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| real.waited_question(work).is_some()).await;
    assert_eq!(real.service.driver().accounts().in_use(), Some(ACCOUNT));
    done(&mut real, "second", AccountAct::Taken);
    real.answer(work);
    // Until the run for the answer has begun and its try is recorded: what follows of the work shows nothing more.
    real.until(|real| {
        let builds = (real.calls().iter()).filter(|call| call.of("Build")).count();
        builds >= 2 && real.work(work).ran.len() >= 3
    })
    .await;
    let calls = real.calls();
    let builds: Vec<(usize, &crate::real::Call)> = (calls.iter())
        .filter(|call| call.of("Build"))
        .map(|call| (call.n, call))
        .collect();
    let &[(first, before), (second, after)] = &builds[..2] else {
        panic!("the build ran twice: {} calls", calls.len());
    };
    assert_eq!(
        after.session(),
        before.session(),
        "the line goes on in its session, whichever account"
    );
    assert_eq!(
        given(&real, first, "token"),
        TOKEN,
        "the first run is under the account in use"
    );
    assert_eq!(
        given(&real, second, "token"),
        OTHER,
        "the run for the answer is under the one taken"
    );
    let kept = real.work(work);
    let accounts: std::collections::BTreeSet<&str> =
        (kept.ran.iter()).filter_map(|ran| ran.on.account.as_deref()).collect();
    let expected: std::collections::BTreeSet<&str> = [ACCOUNT, "second"].into();
    assert_eq!(accounts, expected, "each try records its account");
}

// With accounts added and none in use, the round runs nothing and fails as a command line that cannot run, saying no
// account is in use, and the wait every work shares holds it, the work not paused; taking an account has the outside
// checked at once under it, which lets every work on once it finds the outside well (the loop's tests of the shared
// wait take that through). Git and the loop alone, no call of the stand-in: well under a second.
#[tokio::test]
async fn with_accounts_added_and_none_in_use_nothing_runs_until_the_owner_takes_one() {
    let mut real = Real::with_no_account(On::Trial, Fake::default(), None, "true");
    real.tokens.keep("work", &Token::new(SECRET.to_string())).unwrap();
    done(&mut real, "work", AccountAct::Added);
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| failed(real, work).is_some()).await;
    assert_eq!(failed(&real, work), Some((NO_ACCOUNT.to_string(), Failure::CannotRun)));
    assert!(real.calls().is_empty(), "nothing is run");
    let outage = real
        .service
        .driver()
        .outage()
        .expect("the wait every work shares stands");
    assert_eq!(outage.failure, Failure::CannotRun);
    assert!(!real.paused(work), "the work is not paused: the wait holds it");
    done(&mut real, "work", AccountAct::Taken);
    let wake = real
        .service
        .driver()
        .wake()
        .expect("the driver asks to be told the time");
    assert!(wake.check, "the outside is checked at once under the account taken");
    assert_eq!(real.service.driver().accounts().in_use(), Some("work"));
}

#[tokio::test]
async fn a_token_that_cannot_be_given_fails_the_round_as_a_command_line_that_cannot_run_in_the_words_of_what_keeps_it()
{
    let mut real = Real::trial(Fake::default());
    // The account is added and taken, and no token is kept under its name, as where the keychain lost it.
    added_and_taken(&mut real, "work");
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| failed(real, work).is_some()).await;
    let (why, failure) = failed(&real, work).expect("the round failed");
    assert_eq!(failure, Failure::CannotRun);
    assert_eq!(
        why,
        "the token of the account work could not be read: no token is kept under the name work"
    );
    assert_eq!(real.calls().len(), 0, "the program is not run");
}

// A round given anew takes its token before it takes main in: with no account in use, the build's run takes nothing in
// and keeps nothing of it, and the program is not run, the work's branch left as the start made it. Git, the start's
// act and a refused round: well under a second, and the one test of the order.
#[tokio::test]
async fn with_no_account_in_use_a_round_that_takes_main_in_changes_nothing() {
    let mut real = Real::with_no_account(On::Acts, Fake::default(), None, "true");
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| failed(real, work).is_some()).await;
    assert_eq!(failed(&real, work), Some((NO_ACCOUNT.to_string(), Failure::CannotRun)));
    let build = real.run_of(work, "build");
    let kept = (real.data.join(carry::ROUNDS))
        .join(work.0.to_string())
        .join(format!("{}.main.json", build.0));
    assert!(!kept.exists(), "main was taken in: {}", kept.display());
    assert!(real.calls().is_empty(), "the program was run");
}
