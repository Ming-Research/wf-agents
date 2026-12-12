//! A cell asks a fork of a round of a work's session by the tool `fork`, which the loop carries out itself, since only
//! it reads the records of another work: what it gives back, what it leaves alone, and what it refuses. The words of the
//! result are the repository's file `agents/tools/fork.toml`. The agents' carrier is the test's, which answers the fork as
//! the test says; the first work the trial adds is the second work of its store (the home the items stand under is the
//! first), and the second item's is the fourth.

use decide::{HaltId, run::Failure};
use service::{
    Act, ForkAttempt, ForkDiagnostic, ForkEnd, ForkFailed, ForkPreparation, ForkProblem, ForkProgress, Forked, Script,
    Scripted,
};
use store::WorkNumber;
use work::{Ask, Halt, Work};

use crate::works::forking::{answered, took};
use crate::works::{ACCOUNT, Forks, Pings, Trial, trial_script_text};

/// The request the build of each work asks the fork by: of the first work's first run.
const REQUEST: &str = r#"{"work": 3, "run": 1, "into": "found", "question": "Which words can be read two ways?"}"#;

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
        let mut trial = Trial::opened_by(script_asking(request), carried, Scripted::halts(), forks);
        trial.take_account(ACCOUNT);
        trial
    }
}

/// The call of the tool `fork` the work made, and its result where it has one.
fn fork_call(work: &Work) -> (HaltId, Option<String>) {
    let call = (work.halts.iter())
        .find_map(|(call, what)| {
            matches!(what, Halt::Asked(Ask::Tool { name, .. }) if name == driver::timed::FORK).then_some(*call)
        })
        .expect("the work asked for the tool fork");
    (call, work.results.get(&call).map(|r| r.to_string()))
}

/// Gives the carrier the answer for the fork the first work's own call asks: the request names the first work, whose
/// call is made while it has not ended, so that it asks a fork as the second work's does.
fn answer_the_first_works_own_call(trial: &Trial) {
    trial.will_answer(Ok(wrote("The first work asks its own.")));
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
// asks, of the run's last round that ended, and the forked work keeps nothing but the fork and what it took. Fails
// where the call is answered with something else, where the fork is asked another question or of another round, or
// where the fork changes any other record of the work it was asked of.
#[tokio::test(start_paused = true)]
async fn a_cell_asks_a_fork_of_a_work_that_has_ended_and_is_given_what_it_wrote_in_the_block_it_named() {
    let mut trial = Trial::asking_forks(REQUEST);
    answer_the_first_works_own_call(&trial);
    let (_, first) = trial.add("Greet the user", &[]);
    assert_eq!(first, WorkNumber(3), "the request names the first work");
    trial.act(first, Act::Resume { why: None }).unwrap();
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

    let answer = "DECIDE: Keep {into}.\nReason: Preserve the same meaning.";
    trial.will_answer(Ok(wrote(answer)));
    let (_, second) = trial.add("Greet the user again", &[]);
    assert_eq!(second, WorkNumber(5));
    trial.act(second, Act::Resume { why: None }).unwrap();
    trial.drive(second).await;

    let (_, result) = fork_call(&trial.work(second));
    let result = result.expect("the call has its result");
    assert_eq!(
        result.split("\n\nThe fork cost").next(),
        Some(format!("found:\n{answer}").as_str())
    );
    assert!(result.contains("The fork cost $0.0810."), "{result}");
    assert!(result.contains("read 100% of the session"), "{result}");
    let asked = trial.forks.asked.lock().expect("the forks asked").clone();
    assert_eq!(
        asked.len(),
        2,
        "the first work's own call asked one, the second work's the other"
    );
    assert!(!asked[0].ended && asked[1].ended);
    let asked = &asked[1..];
    let last = (trial.work(first).ran.iter())
        .filter(|r| r.run == run)
        .map(|r| r.round)
        .max()
        .expect("a round of the run ran");
    assert_eq!(
        (asked[0].work, asked[0].run, asked[0].round),
        (first, run, last),
        "the run's last round that ended"
    );
    assert_eq!(asked[0].question, "Which words can be read two ways?");
    assert_eq!(asked[0].into, "found");
    assert!(asked[0].ended);
    let kept = trial.work(first);
    assert_eq!(
        kept.forked.len(),
        2,
        "what each fork took is kept with the work it was asked of"
    );
    assert_eq!(kept.forked[1].took.usd_micros, 81_000);
    assert_eq!(
        unchanged(kept),
        before,
        "nothing of the work is changed but the fork and what it took"
    );
}

// Reads: a cell that asks a fork of a work that has not ended, here its own, is given what the fork wrote in the block
// it named, as for a work that has ended: the loop asks the carrier, which gets the fork that says the work has not
// ended, and the call has no refusal. The work goes on, nothing pauses it, and what the fork took is kept with it.
// Fails where the call is refused with `has not ended`, where no fork is asked, or where the fork is taken for one of a
// work that ended.
#[tokio::test(start_paused = true)]
async fn a_cell_that_asks_a_fork_of_a_work_that_has_not_ended_is_asked_and_given_what_it_wrote() {
    let mut trial = Trial::asking_forks(REQUEST);
    let (_, work) = trial.add("Greet the user", &[]);
    assert_eq!(work, WorkNumber(3), "the request names the work that asks");
    trial.will_answer(Ok(wrote("Two readings of `later`.")));
    trial.act(work, Act::Resume { why: None }).unwrap();
    trial.drive(work).await;
    let kept = trial.work(work);
    let (_, result) = fork_call(&kept);
    let result = result.expect("the call has its result");
    assert!(result.starts_with("found:\nTwo readings of `later`."), "{result}");
    assert!(!result.contains("has not ended"), "{result}");
    let asked = trial.forks.asked.lock().expect("the forks asked").clone();
    assert_eq!(asked.len(), 1, "one fork is asked");
    assert_eq!((asked[0].work, asked[0].run), (work, decide::RunId(1)));
    assert!(!asked[0].ended, "the work it was asked of has not ended");
    assert_eq!(kept.forked.len(), 1, "what the fork took is kept with the work");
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
            r#"{"work": 3, "run": 1, "question": "Which?"}"#,
            "No fork was asked: the request is not",
        ),
        // A key the tool takes none of is no reason to ask another fork than the one named: `rond` for `round` would ask
        // the run's last round.
        (
            r#"{"work": 3, "run": 1, "rond": 1, "into": "found", "question": "Which?"}"#,
            "No fork was asked: the request is not",
        ),
        (
            r#"{"work": 99, "run": 1, "into": "found", "question": "Which?"}"#,
            "No fork was asked: there is no work",
        ),
        (
            r#"{"work": 3, "run": 9, "into": "found", "question": "Which?"}"#,
            "The fork's program did not start. The requested run has no such completed round.",
        ),
    ];
    for (request, said) in cases {
        let mut trial = Trial::asking_forks(request);
        let (_, work) = trial.add("Greet the user", &[]);
        trial.act(work, Act::Resume { why: None }).unwrap();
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
    answer_the_first_works_own_call(&trial);
    let (_, first) = trial.add("Greet the user", &[]);
    trial.act(first, Act::Resume { why: None }).unwrap();
    trial.drive(first).await;
    trial.until_released().await;
    trial.forks.script.lock().expect("the forks").waits = true;
    let (_, second) = trial.add("Greet the user again", &[]);
    trial.act(second, Act::Resume { why: None }).unwrap();
    // The plan reaches its limit of returns and waits for the owner, who lets it go on.
    while trial.work(first).fork_began.len() < 2 {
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
    assert_eq!(*trial.work(second).results[&call], *Scripted::halts().withdrawn);
    while trial.work(first).forked.len() < 2 {
        trial.step().await.expect("what the cut fork took is kept");
    }
    assert_eq!(trial.work(first).forked[1].took, crate::works::what_a_cut_fork_took());
}

/// Runs the first work to its end, its own call asking a fork too, and then a second that asks the fork this trial's
/// request names, the carrier answering each fork the second work asks as `answers` say; gives the result of the second
/// work's call and what the carrier was asked of it.
async fn asked_once(
    trial: &mut Trial,
    answers: Vec<Result<Forked, service::ForkFailed>>,
) -> (WorkNumber, String, Vec<service::Fork>) {
    answer_the_first_works_own_call(trial);
    let (_, first) = trial.add("Greet the user", &[]);
    trial.act(first, Act::Resume { why: None }).unwrap();
    trial.drive(first).await;
    trial.until_released().await;
    ask_again(trial, answers).await
}

/// Asks the same target from a new work once the original work has ended.
async fn ask_again(
    trial: &mut Trial,
    answers: Vec<Result<Forked, service::ForkFailed>>,
) -> (WorkNumber, String, Vec<service::Fork>) {
    let own = trial.forks.asked.lock().expect("the forks asked").len();
    for answer in answers {
        trial.will_answer(answer);
    }
    let (_, second) = trial.add("Greet the user again", &[]);
    trial.act(second, Act::Resume { why: None }).unwrap();
    trial.drive(second).await;
    let (_, result) = fork_call(&trial.work(second));
    // What the second work's call asked, after the first work's own.
    let asked = trial.forks.asked.lock().expect("the forks asked")[own..].to_vec();
    (second, result.expect("the call has its result"), asked)
}

// Reads: the file says `round` is the run's last that ended "where left out", so a request that names a round asks the
// fork of that round and no other. Fails where the round named is dropped for the run's last, which is a later round of
// the same run (the test checks that the run has one).
#[tokio::test(start_paused = true)]
async fn a_request_that_names_a_round_asks_the_fork_of_that_round_and_not_the_runs_last() {
    let request = r#"{"work": 3, "run": 1, "round": 1, "into": "found", "question": "Which?"}"#;
    let mut trial = Trial::asking_forks(request);
    let (_, result, asked) = asked_once(&mut trial, vec![Ok(wrote("Two."))]).await;
    assert!(result.starts_with("found:\nTwo."), "{result}");
    let last = (trial.work(WorkNumber(3)).ran.iter())
        .filter(|r| r.run.0 == 1)
        .map(|r| r.round)
        .max()
        .expect("a round of the run ran");
    assert!(
        last > 1,
        "the premise: the run has a round after the first, it has {last}"
    );
    assert_eq!(asked.len(), 1);
    assert_eq!((asked[0].work, asked[0].run.0, asked[0].round), (WorkNumber(3), 1, 1));
}

// Reads: a fork refused before its program ran or failed after it ran gives the call's result in the file's words
// for the stage and known cause, and a work that
// asked is let go on, not paused (plan B2: "comes back as the tool's text, not a pause"). What a fork that ran took is
// kept with the work it was asked of, and a refused one leaves nothing there. Fails where the call has another result,
// where the work is paused (`asked_once` takes the work to its end, and `Trial::drive` fails where a work stops at a
// pause), or where a refused fork is recorded.
#[tokio::test(start_paused = true)]
async fn a_fork_that_cannot_be_asked_is_the_calls_result_in_the_files_words_and_pauses_nothing() {
    let refused = ForkFailed::before_start("The line of the session is busy.", ForkPreparation::SessionBusy);
    let broke = ForkFailed {
        why: "The program ended with no answer.".to_string(),
        diagnostic: Box::new(ForkDiagnostic::started(ForkProgress {
            end: ForkEnd::MissingReturn,
            question_calls: None,
            problem: None,
        })),
        took: Some(took()),
        left: 0,
    };
    let mut trial = Trial::asking_forks(REQUEST);
    let (_, result, asked) = asked_once(&mut trial, vec![Err(refused)]).await;
    assert!(
        result.starts_with("The fork's program did not start. The session is busy"),
        "{result}"
    );
    assert_eq!(asked.len(), 1, "the fork was asked once");
    assert_eq!(
        trial.work(WorkNumber(3)).forked.len(),
        1,
        "only the first work's own call"
    );
    let (_, result, asked) = ask_again(&mut trial, vec![Err(broke)]).await;
    assert!(
        result.starts_with("The program ended without a structured return."),
        "{result}"
    );
    assert_eq!(asked.len(), 1, "the fork was asked once");
    assert_eq!(trial.work(WorkNumber(3)).forked.len(), 2, "keep the call that ran");
}

#[tokio::test(start_paused = true)]
async fn a_fork_tool_failure_says_its_stage_without_copying_internal_details() {
    let mut trial = Trial::asking_forks(REQUEST);
    let failed = service::ForkFailed::from("Cannot read /private/fork-test/credential");
    let (_, result, _) = asked_once(&mut trial, vec![Err(failed)]).await;
    assert!(!result.contains("/private/fork-test/credential"), "{result}");
    assert!(result.contains("The fork's program did not start."), "{result}");
    assert!(result.contains("The specific cause is unknown."), "{result}");
}

// These strings come from different parts of the carrier's diagnostic and the program's attempted answer.
const PRIVATE_DETAILS: &str = "unrelated-comment /private/fork-test/credential rejected-attempt raw-stop-line";

async fn assert_diagnostic(fork: Result<Forked, ForkFailed>, messages: &[&str]) {
    let mut trial = Trial::asking_forks(REQUEST);
    let (_, result, _) = asked_once(&mut trial, vec![fork]).await;
    for message in messages {
        assert!(result.contains(message), "missing {message:?} in {result}");
    }
    for private in PRIVATE_DETAILS.split_whitespace() {
        assert!(!result.contains(private), "{result}");
    }
}

fn text_without_return(end: ForkEnd, problem: Option<ForkProblem>, question_calls: bool) -> Forked {
    Forked {
        answer: None,
        text: PRIVATE_DETAILS.to_string(),
        diagnostic: ForkDiagnostic::started(ForkProgress {
            end,
            problem,
            question_calls: Some(question_calls),
        }),
        ..answered(took())
    }
}

#[tokio::test(start_paused = true)]
async fn the_fork_tool_gives_a_recognized_program_error_without_raw_output() {
    let forked = text_without_return(
        ForkEnd::ProgramError,
        Some(ForkProblem::Reported(Failure::Unavailable)),
        true,
    );
    assert_diagnostic(
        Ok(forked),
        &[
            "The program reported an error",
            "The model service was unavailable.",
            "The program reported a model call for the question.",
        ],
    )
    .await;
}

#[tokio::test(start_paused = true)]
async fn the_fork_tool_says_when_the_cause_of_a_program_error_is_unknown() {
    let forked = text_without_return(ForkEnd::ProgramError, None, true);
    assert_diagnostic(
        Ok(forked),
        &[
            "The program reported an error",
            "The specific cause is unknown.",
            "The program reported a model call for the question.",
        ],
    )
    .await;
}

#[tokio::test(start_paused = true)]
async fn the_fork_tool_distinguishes_plain_text_from_a_structured_reply() {
    let forked = text_without_return(ForkEnd::PlainText, None, false);
    assert_diagnostic(
        Ok(forked),
        &[
            "The program ended with plain text and no structured return.",
            "The program reported no model call for the question.",
        ],
    )
    .await;
}

fn interrupted(end: ForkEnd, problem: Option<ForkProblem>) -> ForkFailed {
    ForkFailed {
        why: PRIVATE_DETAILS.to_string(),
        diagnostic: Box::new(ForkDiagnostic::started(ForkProgress {
            end,
            problem,
            question_calls: None,
        })),
        took: Some(took()),
        left: 0,
    }
}

#[tokio::test(start_paused = true)]
async fn the_fork_tool_reports_an_incomplete_attempt_and_its_missing_evidence() {
    let failed = interrupted(ForkEnd::Incomplete { ended: 1, expected: 2 }, None);
    assert_diagnostic(
        Err(failed),
        &[
            "ended only 1 of 2 messages",
            "The specific cause is unknown.",
            "Whether the question reached the model is unknown.",
        ],
    )
    .await;
}

#[tokio::test(start_paused = true)]
async fn the_fork_tool_reports_why_a_program_was_stopped_without_the_raw_stop_line() {
    let failed = interrupted(ForkEnd::Stopped, Some(ForkProblem::Reported(Failure::PromptTooLong)));
    assert_diagnostic(
        Err(failed),
        &[
            "The program started and was stopped.",
            "The prompt exceeded the model's limit.",
            "Whether the question reached the model is unknown.",
        ],
    )
    .await;
}

#[tokio::test(start_paused = true)]
async fn the_fork_tool_gives_both_attempts_in_order_with_one_total_and_one_accounting_record() {
    let first = ForkAttempt::Started(ForkProgress {
        end: ForkEnd::ProgramError,
        problem: Some(ForkProblem::Reported(Failure::UsageLimit)),
        question_calls: Some(true),
    });
    let mut failed = ForkFailed::before_start(PRIVATE_DETAILS, ForkPreparation::CredentialUnavailable);
    failed.diagnostic.earlier = Some(first);
    failed.took = Some(took());
    failed.left = 2;
    let mut trial = Trial::asking_forks(REQUEST);
    let (_, result, asked) = asked_once(&mut trial, vec![Err(failed)]).await;
    assert!(
        result.starts_with("First attempt: The program reported an error"),
        "{result}"
    );
    assert!(result.contains("The account reached its usage limit."), "{result}");
    assert!(
        result.contains(
            "\nSecond attempt: The fork's program did not start. The account's credential could not be supplied."
        ),
        "{result}"
    );
    assert_eq!(result.matches("The fork cost $0.0810.").count(), 1, "{result}");
    assert_eq!(asked.len(), 1);
    let target = trial.work(WorkNumber(3));
    assert_eq!(
        target.fork_began.len(),
        2,
        "one beginning per call, including the target's own call"
    );
    assert_eq!(target.forked.len(), 2, "one spend per call");
    assert_eq!(target.forked[1].took, took());
    assert_eq!(target.left_behind.len(), 1);
    assert_eq!(target.left_behind[0].processes, 2);
}

// Reads: the file's words say how a result is worded: `read` for the share of the session the fork's first request read
// from the cache, `expired` in its place "where that is under half and the session's cache had expired", `compacted`
// and `shorter` before it where the program compacted the session before the fork's first call and where the first
// request held under half of what the round ended with, `unknown_cache` "where what it held or read, or what the
// session held, is not known", and `unpriced` after the cost "where what some of its calls cost is not known"; what the
// fork wrote is data, so a place written in it is not filled. Each result is the words of the file filled as it says.
// Fails where a share is worded as the other, a low share is said to be a fork that began otherwise, an unknown as a
// share, an unknown cost as a known one, or a place in the fork's own text is filled.
#[tokio::test(start_paused = true)]
async fn the_result_says_the_cache_and_the_cost_in_the_files_words_and_fills_no_place_in_what_the_fork_wrote() {
    use flow::agents::fill;
    let tool = fork_tool();
    let said = |name: &str, slots: &[(&str, &str)]| fill(&tool.texts[name], slots);
    let compacted = format!("{} ", said("compacted", &[]));
    let shorter = format!("{} ", said("shorter", &[("first", "40"), ("held", "100")]));
    // (read, first prompt, held, compacted, expired, unpriced, the words the result ends with after its cost)
    let cases = [
        (
            Some(49),
            Some(100),
            Some(100),
            false,
            None,
            false,
            said("read", &[("share", "49")]),
        ),
        (
            Some(50),
            Some(100),
            Some(100),
            false,
            None,
            false,
            said("read", &[("share", "50")]),
        ),
        (
            Some(300),
            Some(300),
            Some(100),
            false,
            None,
            false,
            said("read", &[("share", "100")]),
        ),
        // A low share of a session whose cache had expired says so, and no more.
        (
            Some(0),
            Some(100),
            Some(100),
            false,
            Some(240),
            false,
            said("expired", &[("share", "0"), ("minutes", "240")]),
        ),
        // A share that is not low says nothing of the cache's expiry.
        (
            Some(80),
            Some(100),
            Some(100),
            false,
            Some(5),
            false,
            said("read", &[("share", "80")]),
        ),
        // What was measured of how the fork began comes before the cache, each where it holds.
        (
            Some(40),
            Some(40),
            Some(100),
            false,
            None,
            false,
            format!("{shorter}{}", said("read", &[("share", "40")])),
        ),
        (
            Some(40),
            Some(40),
            Some(100),
            true,
            None,
            false,
            format!("{compacted}{shorter}{}", said("read", &[("share", "40")])),
        ),
        (
            Some(100),
            Some(100),
            Some(100),
            true,
            None,
            false,
            format!("{compacted}{}", said("read", &[("share", "100")])),
        ),
        // A held of none, with a cost some of whose calls are not priced.
        (Some(5), Some(5), Some(0), false, None, true, said("unknown_cache", &[])),
        // A first prompt the stream did not tell.
        (Some(5), None, Some(100), false, None, false, said("unknown_cache", &[])),
    ];
    let own = "{cost} {start} {cache} {into} {text}";
    let mut trial = Trial::asking_forks(REQUEST);
    answer_the_first_works_own_call(&trial);
    let (_, first) = trial.add("Greet the user", &[]);
    trial.act(first, Act::Resume { why: None }).unwrap();
    trial.drive(first).await;
    trial.until_released().await;
    for (read, first_context, held, compacted_first, expired, unpriced, after) in cases {
        let mut forked = wrote(own);
        (forked.read, forked.first_context, forked.held) = (read, first_context, held);
        (forked.compacted_first, forked.expired) = (compacted_first, expired);
        forked.took.unpriced = unpriced;
        trial.will_answer(Ok(forked));
        let (_, work) = trial.add("Greet the user again", &[]);
        trial.act(work, Act::Resume { why: None }).unwrap();
        trial.drive(work).await;
        let (_, result) = fork_call(&trial.work(work));
        let result = result.expect("the call has its result");
        let cost = format!("0.0810{}", if unpriced { said("unpriced", &[]) } else { String::new() });
        // The measured words stand after the cost, `{start}` and `{cache}` of the file's text one after the other.
        let want = fill(
            &tool.texts["answered"],
            &[
                ("into", "found"),
                ("text", own),
                ("cost", &cost),
                ("start", ""),
                ("cache", &after),
            ],
        );
        assert_eq!(
            result, want,
            "read {read:?} first {first_context:?} of {held:?}, compacted {compacted_first}, expired {expired:?}, unpriced {unpriced}"
        );
    }
}

// Reads: `wf-agents fork` refuses a question that says nothing before it asks a fork (`fork_of` in `crates/service/src/lib.rs`,
// "The question says nothing."), so that no fork is paid for with nothing to answer. The tool is the same ask by another
// way in, and a question of only blanks is no more a question there. Fails where the tool asks the fork.
#[tokio::test(start_paused = true)]
async fn a_request_whose_question_says_nothing_asks_no_fork() {
    let request = r#"{"work": 3, "run": 1, "into": "found", "question": "  \n "}"#;
    let mut trial = Trial::asking_forks(request);
    let (_, result, asked) = asked_once(&mut trial, vec![Ok(wrote("Nothing was asked."))]).await;
    assert!(
        asked.is_empty(),
        "a fork was asked with a question of blanks; the call gave: {result}"
    );
    assert!(!result.starts_with("found:"), "{result}");
}

// Reads: the engine ends while a fork a call asked is under way. Started again, it hands the call out again (a call with no
// result is still to be done) and the fork is asked again; the call is answered once, with the second fork's answer, and
// what the first fork took is recovered with the work it was asked of, as that of any fork the engine ended on is
// (decision a-fork-goes-on-from-the-records). Fails where the call is never answered, where it is answered twice (the
// trial's check fails it once the work goes on), or where the first fork's spend is lost.
#[tokio::test(start_paused = true)]
async fn a_call_whose_fork_the_engine_ended_on_is_asked_again_as_it_starts_and_answered_once() {
    let mut trial = Trial::asking_forks(REQUEST);
    answer_the_first_works_own_call(&trial);
    let (_, first) = trial.add("Greet the user", &[]);
    trial.act(first, Act::Resume { why: None }).unwrap();
    trial.drive(first).await;
    trial.until_released().await;
    trial.forks.script.lock().expect("the forks").waits = true;
    let (_, second) = trial.add("Greet the user again", &[]);
    trial.act(second, Act::Resume { why: None }).unwrap();
    while trial.work(first).fork_began.len() < 2 {
        if trial.owners_call(second).is_some() {
            trial.let_go_on(second);
        }
        trial.step().await.expect("the fork begins");
    }
    trial.forks.script.lock().expect("the forks").waits = false;
    trial.will_answer(Ok(wrote("Read again.")));
    trial.restart();
    trial.service.recover_forks().await.expect("the forks are recovered");
    let (call, _) = fork_call(&trial.work(second));
    while !trial.work(second).results.contains_key(&call) {
        if trial.owners_call(second).is_some() {
            trial.let_go_on(second);
        }
        trial.step().await.expect("the call is answered");
    }
    assert!(
        trial.work(second).results[&call].starts_with("found:\nRead again."),
        "{}",
        trial.work(second).results[&call]
    );
    assert_eq!(
        trial.forks.asked.lock().expect("the forks asked").len(),
        3,
        "the first work's own fork, the second's before the engine ended and again after"
    );
    // The engine paused the work as it started again; the owner lets it on and it goes to its end. A call answered twice
    // is failed by the trial's check as the work takes what comes next. Counting the answers kept could not fail, since
    // the engine keeps one.
    assert!(
        trial.held_by_its_start(),
        "the engine paused the work as it started again"
    );
    trial.together(false);
    trial.drive(second).await;
    assert_eq!(
        trial.work(first).forked.len(),
        3,
        "what the first work's own fork took is kept, what the fork the engine ended on took, and what the second took"
    );
}
