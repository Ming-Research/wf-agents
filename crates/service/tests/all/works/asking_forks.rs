//! A cell asks a fork of a round of a work's session by the tool `fork`, which the loop carries out itself, since only
//! it reads the records of another work: what it gives back, what it leaves alone, and what it refuses. The words of the
//! result are the repository's file `agents/tools/fork.toml`. The agents' carrier is the test's, which answers the fork as
//! the test says; the first work the trial adds is the second work of its store (the home the items stand under is the
//! first), and the second item's is the fourth.

use decide::CallId;
use service::{Act, Forked, Script, Scripted};
use store::WorkNumber;
use work::{Ask, Call, Work};

use crate::works::forking::{answered, took};
use crate::works::{ACCOUNT, Forks, Pings, Trial, trial_script_text};

/// The request the build of each work asks the fork by: of the first work's first run.
const REQUEST: &str = r#"{"work": 2, "run": 1, "into": "found", "question": "Which words can be read two ways?"}"#;

/// The trial's script, the build asking a fork by this request where it asks the CI.
fn script_asking(request: &str) -> Script {
    let ci = r#"asks = [{ tool = "ci", input = "the work's branch" }]"#;
    let text = trial_script_text();
    assert!(text.contains(ci), "the trial's build asks the CI");
    Script::read(&text.replace(ci, &format!("asks = [{{ tool = \"fork\", input = '{request}' }}]")))
        .expect("the script reads")
}

/// The words of the tool `fork` as the repository's file gives them.
fn fork_tool() -> flow::agents::Tool {
    toml::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../flow/agents/tools/fork.toml"
    )))
    .expect("the file of the tool reads")
}

impl Trial {
    /// Takes what comes until what the ended work held is let go.
    async fn until_released(&mut self) {
        while self.step().await.expect("what the work held is let go") != engine::Event::Released {}
    }

    /// The loop as [`Trial::warm`] has it, with the tool `fork` carried out by the loop, whose build asks this request.
    fn asking_forks(request: &str) -> Trial {
        let forks = Forks {
            tool: Some(fork_tool()),
            ..Forks::default()
        };
        let carried = (Some(Pings::default()), None);
        let mut trial = Trial::opened_by(script_asking(request), carried, Scripted::calls(), forks);
        trial.take_account(ACCOUNT);
        trial
    }
}

/// The call of the tool `fork` the work made, and its result where it has one.
fn fork_call(work: &Work) -> (CallId, Option<String>) {
    let call = (work.calls.iter())
        .find_map(|(call, what)| {
            matches!(what, Call::Asked(Ask::Tool { name, .. }) if name == driver::timed::FORK).then_some(*call)
        })
        .expect("the work asked for the tool fork");
    (call, work.results.get(&call).cloned())
}

/// What a fork that answered wrote, in the block `found`.
fn wrote(text: &str) -> Forked {
    Forked {
        answer: Some(serde_json::json!({"outcome": {"dealt_with": [], "outputs": {"found": text}}}).to_string()),
        ..answered(took())
    }
}

// Reads: a cell that asks a fork of a work that has ended is given what the fork wrote in the block it named, what it
// cost and how much of the session it read from the cache, in the file's words; the fork is the one the command line
// asks, of the run's last round that ran, and the forked work keeps nothing but the fork and what it took. Fails where
// the call is answered with something else, where the fork is asked another question or of another round, or where
// the fork changes any other record of the work it was asked of.
#[tokio::test(start_paused = true)]
async fn a_cell_asks_a_fork_of_a_work_that_has_ended_and_is_given_what_it_wrote_in_the_block_it_named() {
    let mut trial = Trial::asking_forks(REQUEST);
    let (_, first) = trial.add("Greet the user", &[]);
    assert_eq!(first, WorkNumber(2), "the request names the first work");
    trial.act(first, Act::Resume).unwrap();
    let run = trial.first_run(first).await;
    assert_eq!(run.0, 1, "the request names the first run");
    trial.drive(first).await;
    trial.until_released().await;
    let unchanged = |mut work: Work| {
        work.forked.clear();
        work.fork_began.clear();
        work.moments.clear();
        work
    };
    let before = unchanged(trial.work(first));

    trial.will_answer(Ok(wrote("Two readings of `later`.")));
    let (_, second) = trial.add("Greet the user again", &[]);
    assert_eq!(second, WorkNumber(4));
    trial.act(second, Act::Resume).unwrap();
    trial.drive(second).await;

    let (_, result) = fork_call(&trial.work(second));
    let result = result.expect("the call has its result");
    assert!(result.starts_with("found:\nTwo readings of `later`."), "{result}");
    assert!(result.contains("The fork cost $0.0810."), "{result}");
    assert!(result.contains("read 100% of the session"), "{result}");
    let asked = trial.forks.asked.lock().expect("the forks asked").clone();
    assert_eq!(asked.len(), 1, "one fork, the other call being refused");
    let last = (trial.work(first).ran.iter())
        .filter(|r| r.run == run)
        .map(|r| r.round)
        .max()
        .expect("a round of the run ran");
    assert_eq!(
        (asked[0].work, asked[0].run, asked[0].round),
        (first, run, last),
        "the run's last round that ran"
    );
    assert_eq!(asked[0].question, "Which words can be read two ways?");
    assert_eq!(asked[0].into, "found");
    assert!(asked[0].ended);
    let kept = trial.work(first);
    assert_eq!(
        kept.forked.len(),
        1,
        "what the fork took is kept with the work it was asked of"
    );
    assert_eq!(kept.forked[0].took.usd_micros, 81_000);
    assert_eq!(
        unchanged(kept),
        before,
        "nothing of the work is changed but the fork and what it took"
    );
}

// Reads: a work that has not ended is not forked by the tool, since its line's lock would be held while its next round
// waits for it where no page shows it: the call is answered with the file's sentence, no program is asked, nothing is
// kept and the work goes on. Fails where the tool asks the fork, which the test's carrier has no answer for.
#[tokio::test(start_paused = true)]
async fn a_cell_that_asks_a_fork_of_a_work_that_has_not_ended_is_refused_with_no_fork_asked() {
    let mut trial = Trial::asking_forks(REQUEST);
    let (_, work) = trial.add("Greet the user", &[]);
    assert_eq!(work, WorkNumber(2), "the request names the work that asks");
    trial.act(work, Act::Resume).unwrap();
    trial.drive(work).await;
    let kept = trial.work(work);
    let (_, result) = fork_call(&kept);
    let result = result.expect("the call has its result");
    assert!(result.starts_with("No fork was asked: "), "{result}");
    assert!(result.contains("has not ended"), "{result}");
    assert!(trial.forks.asked.lock().expect("the forks asked").is_empty());
    assert!(kept.forked.is_empty() && kept.fork_began.is_empty() && kept.left_behind.is_empty());
    assert!(
        kept.records.pauses.last().is_some_and(|pause| !pause.paused),
        "the work was let on, and nothing paused it"
    );
}

// Reads: a request the tool cannot ask, which is not of its shape, names a work there is none of, or a run of the work
// that had no round that ran, is answered in the file's words and asks no fork. Fails where any is asked, or answered
// with no sentence.
#[tokio::test(start_paused = true)]
async fn a_request_the_tool_cannot_ask_is_answered_in_the_files_words_and_asks_no_fork() {
    let cases = [
        (
            r#"{"work": "two", "run": 1, "into": "found", "question": "Which?"}"#,
            "No fork was asked: the request is not",
        ),
        (
            r#"{"work": 2, "run": 1, "question": "Which?"}"#,
            "No fork was asked: the request is not",
        ),
        (
            r#"{"work": 99, "run": 1, "into": "found", "question": "Which?"}"#,
            "No fork was asked: there is no work",
        ),
        (
            r#"{"work": 2, "run": 9, "into": "found", "question": "Which?"}"#,
            "No answer was given: ",
        ),
    ];
    for (request, said) in cases {
        let mut trial = Trial::asking_forks(request);
        let (_, work) = trial.add("Greet the user", &[]);
        trial.act(work, Act::Resume).unwrap();
        trial.drive(work).await;
        let (_, result) = fork_call(&trial.work(work));
        let result = result.expect("the call has its result");
        assert!(result.starts_with(said), "{request}: {result}");
        assert!(
            trial.forks.asked.lock().expect("the forks asked").is_empty(),
            "{request}"
        );
        assert!(trial.work(work).fork_began.is_empty(), "{request}");
    }
}

// Reads: the work that asked gives the call up (it is cancelled) while its fork runs: the fork is cut, the call has the
// carriers' words for a withdrawn call, and what the cut fork took is kept with the work it was asked of. Fails where the
// fork goes on for ever, or the call is left with no result.
#[tokio::test(start_paused = true)]
async fn a_fork_asked_by_a_tool_is_cut_where_the_work_that_asked_is_cancelled() {
    let mut trial = Trial::asking_forks(REQUEST);
    let (_, first) = trial.add("Greet the user", &[]);
    trial.act(first, Act::Resume).unwrap();
    trial.drive(first).await;
    trial.until_released().await;
    trial.forks.script.lock().expect("the forks").waits = true;
    let (_, second) = trial.add("Greet the user again", &[]);
    trial.act(second, Act::Resume).unwrap();
    // The plan reaches its limit of returns and waits for the owner, who lets it go on.
    while trial.work(first).fork_began.is_empty() {
        if trial.owners_call(second).is_some() {
            trial.let_go_on(second);
        }
        trial.step().await.expect("the fork begins");
    }
    trial.act(second, Act::Cancel { why: None }).unwrap();
    let (call, _) = fork_call(&trial.work(second));
    while !trial.work(second).results.contains_key(&call) {
        trial.step().await.expect("the fork is cut and the call answered");
    }
    assert_eq!(trial.work(second).results[&call], Scripted::calls().withdrawn);
    while trial.work(first).forked.is_empty() {
        trial.step().await.expect("what the cut fork took is kept");
    }
    assert_eq!(trial.work(first).forked[0].took, crate::works::what_a_cut_fork_took());
}
