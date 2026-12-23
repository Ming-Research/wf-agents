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
use crate::works::{ACCOUNT, Forks, Pings, Trial, add_home, new_item, trial_script_text};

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

fn plan_asking(request: &str) -> Script {
    let mut script = script_asking(request);
    let rounds = &mut script.flows.get_mut("trial").unwrap().rounds;
    let asks = rounds
        .iter_mut()
        .find(|round| round.cell == "build")
        .unwrap()
        .asks
        .take();
    let plan = rounds.iter_mut().find(|round| round.cell == "plan").unwrap();
    plan.hands_in = None;
    plan.dealt_with = None;
    plan.asks = asks;
    script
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
        Self::with_fork_script(script_asking(request))
    }

    fn with_fork_script(script: Script) -> Trial {
        let forks = Forks {
            tool: Some(fork_tool()),
            ..Forks::default()
        };
        let carried = (Some(Pings::default()), None);
        let mut trial = Trial::opened_by(script, carried, Scripted::halts(), forks);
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
    (
        call,
        work.results
            .get(&call)
            .map(|r| r.read().expect("the text is held").to_string()),
    )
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
// asks, of the run's last round that ended, and the forked work keeps nothing but the fork and what it took. A fork one
// work asks of another's round is paid by the work that asks, and the first work's own call asked a fork of itself, which
// it pays. Fails where the call is answered with something else, where the fork is asked another question or of another
// round, where the fork changes any other record of the work it was asked of, or where the fork is counted on the forked
// work, on both or on neither.
#[tokio::test(start_paused = true)]
async fn a_cell_asks_a_fork_of_a_work_that_has_ended_and_is_given_what_it_wrote_in_the_block_it_named() {
    let mut trial = Trial::asking_forks(REQUEST);
    answer_the_first_works_own_call(&trial);
    let (_, first) = trial.add("Greet the user", &[]);
    assert_eq!(first, WorkNumber(3), "the request names the first work");
    trial.let_on(first);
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
    trial.let_on(second);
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
    let spent = |work: WorkNumber| {
        let forks = trial.work(work).spent_beside_rounds();
        forks
            .iter()
            .map(|beside| beside.spent.took.usd_micros)
            .collect::<Vec<_>>()
    };
    assert_eq!(spent(first), [81_000], "its own fork alone");
    assert_eq!(spent(second), [81_000], "the fork it asked of the first work");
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
    trial.let_on(work);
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
    assert!(!decide::paused(&kept.records), "nothing paused the work");
}

// A call that asks what a fork would find is answered in the file's words and asks no fork: nothing is kept with the
// work looked at. Fails where a fork is asked or recorded, or where the answer does not say what was found.
#[tokio::test(start_paused = true)]
async fn a_cell_that_asks_for_a_preview_is_told_what_a_fork_would_find_and_no_fork_is_asked() {
    let mut trial = Trial::asking_forks(r#"{"work": 3, "run": 1, "round": 1, "preview": true}"#);
    let (_, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    trial.drive(work).await;
    let kept = trial.work(work);
    let (_, result) = fork_call(&kept);
    let result = result.expect("the call has its result");
    assert_eq!(
        result,
        "Round 1 of run 1 can be forked. Its session held 12000 tokens. The cache let it go 5 minutes ago. A fork may \
         cost $0.1000, plus its answer. `into` may name `found`. A fork does not hold the results of what the round asked the engine for."
    );
    assert!(trial.forks.asked.lock().expect("the forks asked").is_empty());
    assert!(kept.fork_began.is_empty() && kept.forked.is_empty() && kept.paid.is_empty());
}

// Two works' forks of one round cut off with the engine are each recorded as it starts again, with their own payer.
// Fails where a recovered fork is charged to the work forked though another asked it, or to the wrong asker.
#[tokio::test(start_paused = true)]
async fn forks_cut_off_with_the_engine_are_paid_by_the_works_that_asked_them() {
    let mut trial = Trial::asking_forks(REQUEST);
    let (_, first) = trial.add("The round to fork", &[]);
    trial.let_on(first);
    trial.first_round_back(first).await;
    let (_, second) = trial.add("One asker", &[]);
    let (_, third) = trial.add("Another asker", &[]);
    for (n, payer) in [(2, second), (3, third)] {
        trial.take(service::Message::Happened {
            work: first,
            event: engine::Event::ForkBegan {
                run: decide::RunId(1),
                round: 1,
                n,
                reading: None,
                payer: Some(payer.0),
            },
        });
    }
    trial.restart();
    trial.service.recover_forks().await.expect("the forks are recorded");
    let kept = trial.work(first);
    assert_eq!(
        kept.forked.iter().map(|fork| fork.payer).collect::<Vec<_>>(),
        [Some(second.0), Some(third.0)]
    );
    for asker in [second, third] {
        let paid = trial.work(asker).paid;
        assert_eq!(paid.len(), 1, "{asker}");
        assert_eq!(paid[0].of, first.0);
        assert_eq!(paid[0].on, Some(crate::works::ran()), "the payer keeps what it ran on");
    }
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
            "The fork's program did not start. The request did not name a block for the answer.",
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
        trial.let_on(work);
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

#[tokio::test(start_paused = true)]
async fn a_fork_asked_to_read_the_original_tree_is_refused_when_the_round_has_no_tree_version() {
    let request = r#"{"work": 3, "run": 1, "round": 1, "into": "found", "question": "Read the relevant design files.", "read_tree": true}"#;
    let mut trial = Trial::with_fork_script(plan_asking(request));
    let (_, work) = trial.add("Greet the user", &[]);
    // If the request falls through to an ordinary fork, let it finish so the result shows the error.
    trial.will_answer(Ok(wrote("An ordinary fork ran.")));
    trial.let_on(work);
    while trial.work(work).results.is_empty() {
        trial.step().await.expect("the fork call receives its refusal");
    }

    let kept = trial.work(work);
    let (_, result) = fork_call(&kept);
    let result = result.expect("the call has its result");
    assert!(result.starts_with("The fork's program did not start."), "{result}");
    assert!(result.contains("design tree") && result.contains("version"), "{result}");
    assert!(trial.forks.asked.lock().expect("the forks asked").is_empty());
    assert!(kept.fork_began.is_empty() && kept.forked.is_empty());
}

/// The tree version the plan of each work commits, which its build is then given.
const TREE_VERSION: &str = "1111111111111111111111111111111111111111 2222222222222222222222222222222222222222";

/// The trial's script with a tree: the plan hands in at once and commits the tree, the review is content, and the
/// build asks the CI and then, in its second run, a fork of the first round of its first run in the first work.
fn tree_script() -> Script {
    let text = trial_script_text();
    let from = text.find("[[flows.trial.rounds]]").expect("the plan's first round");
    let to = text.find("# The build runs the CI").expect("the build's rounds");
    let plan = format!(
        "[[flows.trial.rounds]]\ncell = \"plan\"\nhands_in = [{{ block = \"plan\" }}]\n\
         commits = [{{ block = \"tree\", content = \"{TREE_VERSION}\" }}]\n\n"
    );
    let request = r#"{"work": 3, "run": 2, "round": 1, "into": "found", "question": "Read.", "read_tree": true}"#;
    let asks = format!(
        "\n[[flows.trial.rounds]]\ncell = \"build\"\nrun = 2\nasks = [{{ tool = \"fork\", input = '{request}' }}]\n"
    );
    let text = format!("{}{plan}{}{asks}", &text[..from], &text[to..]).replace("value = \"no\"", "value = \"yes\"");
    Script::read(&text).expect("the script reads")
}

/// The loop with the tool `fork` and a flow that keeps the tree, and its first work, whose own build asks the fork.
fn tree_trial(files: bool) -> (Trial, store::ItemNumber, WorkNumber) {
    let forks = Forks {
        tool: Some(fork_tool()),
        tree: Some(files),
        ..Forks::default()
    };
    let carried = (Some(Pings::default()), None);
    let mut trial = Trial::opened_by(tree_script(), carried, Scripted::halts(), forks);
    trial.take_account(ACCOUNT);
    let (item, work) = trial.add("The round to fork", &[]);
    assert_eq!(work, WorkNumber(3), "the request names the first work");
    trial.let_on(work);
    (trial, item, work)
}

/// Takes what comes until the work's call of the fork has its result.
async fn until_forked(trial: &mut Trial, work: WorkNumber) -> String {
    loop {
        let kept = trial.work(work);
        let asked = (kept.halts.values())
            .any(|halt| matches!(halt, Halt::Asked(Ask::Tool { name, .. }) if name == driver::timed::FORK));
        if asked && let (_, Some(result)) = fork_call(&kept) {
            return result;
        }
        assert!(trial.step().await.is_some(), "no answer: {:?}", trial.decision(work));
    }
}

/// What a trial started for `caller` of the first work's build was handed, and that its answer reached the call once.
fn assert_started_from_the_round(trial: &Trial, fork: &service::Fork, caller: WorkNumber) {
    let target = WorkNumber(3);
    let source = fork.tree_trial.as_ref().expect("an isolated fork");
    assert_eq!((fork.work, fork.run.0, fork.round), (target, 2, 1));
    assert_eq!((source.caller, source.project.as_str()), (caller, "trial"));
    assert_eq!(source.tries.len(), 1);
    assert_eq!(source.tries[0].tree.as_deref(), Some(TREE_VERSION));
    assert!(source.entry_directories.iter().any(|dir| dir == "decisions/"));
    let (call, _) = fork_call(&trial.work(caller));
    let kept = trial.work(caller);
    assert_eq!(kept.records.done.iter().filter(|done| done.halt == call).count(), 1);
    let target = trial.work(target);
    assert_eq!((target.fork_began.len(), target.forked.len()), (1, 1));
    assert!(target.forked[0].took == took() && target.forked[0].reading.is_some());
}

// The whole path from the tool's call to the answer, asked by the forked work itself: it starts once with the source
// the original round held, is answered once, and keeps its record and cost.
#[tokio::test(start_paused = true)]
async fn an_isolated_fork_starts_from_the_recorded_round_and_answers_its_own_work_once() {
    let (mut trial, _, target) = tree_trial(true);
    trial.will_answer(Ok(wrote("The work read its own tree.")));
    let answered = until_forked(&mut trial, target).await;
    assert!(answered.contains("The work read its own tree."), "{answered}");
    let asked = trial.forks.asked.lock().expect("the forks asked").clone();
    let [fork] = asked.as_slice() else {
        panic!("started {} times", asked.len());
    };
    assert_started_from_the_round(&trial, fork, target);
}

// The same, asked by another work of the project. The forked work is closed once its build's first round is recorded,
// so that it asks nothing itself.
#[tokio::test(start_paused = true)]
async fn an_isolated_fork_answers_another_work_of_its_project_once() {
    let (mut trial, item, target) = tree_trial(true);
    while !trial.work(target).records.returned.iter().any(|r| r.run.0 == 2) {
        assert!(trial.step().await.is_some(), "no round: {:?}", trial.decision(target));
    }
    trial.scope(service::ScopeAct::Close(item));
    trial.will_answer(Ok(wrote("Another work read it.")));
    let (_, other) = trial.add("The work asking", &[]);
    trial.let_on(other);
    let answered = until_forked(&mut trial, other).await;
    assert!(answered.contains("Another work read it."), "{answered}");
    let asked = trial.forks.asked.lock().expect("the forks asked").clone();
    let [fork] = asked.as_slice() else {
        panic!("started {} times", asked.len());
    };
    assert_started_from_the_round(&trial, fork, other);
}

// A trial the engine stopped under before it answered starts once more for the call still waiting, from the same
// source, and the first start's record and cost stay.
#[tokio::test(start_paused = true)]
async fn an_interrupted_isolated_fork_starts_once_more_from_the_same_source() {
    let (mut trial, _, target) = tree_trial(true);
    trial.forks.script.lock().expect("the forks").waits = true;
    while trial.work(target).fork_began.is_empty() {
        assert!(trial.step().await.is_some(), "no trial: {:?}", trial.decision(target));
    }
    // The carrier saves its exchange once the start is recorded: the stop comes after that.
    while trial.forks.saved.lock().expect("the saved answers").is_empty() {
        tokio::task::yield_now().await;
    }
    trial.restart();
    trial.service.recover_forks().await.unwrap();
    trial.will_answer(Ok(wrote("Read again.")));
    assert!(until_forked(&mut trial, target).await.contains("Read again."));

    let asked = trial.forks.asked.lock().expect("the forks asked").clone();
    let [first, second] = asked.as_slice() else {
        panic!("started {} times", asked.len());
    };
    let (first, second) = (first.tree_trial.as_ref().unwrap(), second.tree_trial.as_ref().unwrap());
    assert_eq!((second.call, &second.tries[0].tree), (first.call, &first.tries[0].tree));
    assert!(first.previous.is_none() && second.previous.is_some());
    let kept = trial.work(target);
    let forks: Vec<_> = kept
        .forked
        .iter()
        .map(|end| end.reading.as_ref().expect("its record").fork)
        .collect();
    assert_eq!(forks, [1, 2]);
    assert_eq!(kept.forked[1].took, took());
    assert_ne!(kept.forked[0].took, kept.forked[1].took);
}

// A flow whose agents may not read files lets no trial read the tree.
#[tokio::test(start_paused = true)]
async fn an_isolated_fork_is_refused_where_the_original_flow_let_agents_read_no_file() {
    let (mut trial, _, target) = tree_trial(false);
    let result = until_forked(&mut trial, target).await;
    assert!(result.contains("permission to read"), "{result}");
    assert!(trial.forks.asked.lock().expect("the forks asked").is_empty());
    assert!(trial.work(target).fork_began.is_empty());
}

#[tokio::test(start_paused = true)]
async fn an_isolated_fork_checks_both_projects_before_looking_for_the_tree() {
    let request = r#"{"work": 3, "run": 1, "round": 1, "into": "found", "question": "Read the relevant design files.", "read_tree": true}"#;
    let mut trial = Trial::with_fork_script(plan_asking(request));
    let (_, target) = trial.add("Original work", &[]);
    assert_eq!(target, WorkNumber(3));
    let home = add_home(&mut trial.service, "two");
    let (_, other) = trial.add_placed(driver::NewItem {
        project: "two".to_string(),
        under: vec![home],
        ..new_item("Work in another project", &[])
    });

    trial.let_on(other);
    while trial.work(other).results.is_empty() {
        trial.step().await.expect("the fork call receives its refusal");
    }

    let (_, result) = fork_call(&trial.work(other));
    let result = result.expect("the call has its result");
    assert!(result.starts_with("The fork's program did not start."), "{result}");
    assert!(result.contains("same recorded project"), "{result}");
    assert!(trial.forks.asked.lock().expect("the forks asked").is_empty());
    assert!(trial.work(target).fork_began.is_empty());
}

/// The restart fixture stops the caller at its outstanding request and keeps the start and terminal exchange.
async fn saved_isolated_fork(same_project: bool) -> (Trial, work::fork_tree::Reading) {
    let request = r#"{"work": 3, "run": 1, "into": "found", "question": "Read the design files.", "read_tree": true}"#;
    let mut trial = Trial::with_fork_script(plan_asking(request));
    let (item, target) = trial.add("The round to fork", &[]);
    trial.let_on(target);
    let run = trial.first_round_back(target).await;
    assert_eq!(run.0, 1);
    trial.scope(service::ScopeAct::Close(item));

    let (_, caller) = if same_project {
        trial.add("The work asking for evidence", &[])
    } else {
        let home = add_home(&mut trial.service, "two");
        trial.add_placed(driver::NewItem {
            project: "two".into(),
            under: vec![home],
            ..new_item("The work asking from another project", &[])
        })
    };
    trial.let_on(caller);
    while trial
        .work(caller)
        .halts
        .values()
        .all(|halt| !matches!(halt, Halt::Asked(Ask::Tool { name, .. }) if name == driver::timed::FORK))
    {
        if trial.owners_call(caller).is_some() {
            trial.let_go_on(caller);
        }
        if trial.step().await.is_none() {
            panic!(
                "the caller reached {:?} before asking for a fork",
                trial.decision(caller)
            );
        }
    }
    let (call, _) = fork_call(&trial.work(caller));
    let answer = wrote("The saved answer.").answer.unwrap();
    let reading = work::fork_tree::Reading {
        caller: caller.0,
        call,
        target: target.0,
        project: "trial".into(),
        run,
        round: 1,
        attempt: 1,
        message: "original-message".into(),
        program: "claude".into(),
        model: "model".into(),
        effort: None,
        commit: "commit".into(),
        tree: "tree".into(),
        fork: 1,
        into: "found".into(),
        form_digest: "form".into(),
        starts: vec![work::fork_tree::Start {
            number: 1,
            version: None,
            opening: "opening".into(),
            question: "question".into(),
            replies: Vec::new(),
            ended: work::fork_tree::End::Answered,
            answer_digest: Some("verified".into()),
            stop: None,
            cache: work::fork_tree::Cache {
                read: Some(47),
                first_context: Some(60),
                compacted: true,
                held: Some(100),
                expired: None,
            },
        }],
    };
    trial
        .forks
        .saved
        .lock()
        .expect("the saved answers")
        .push((reading.clone(), answer));
    let mut beginning = reading.clone();
    beginning.starts[0].ended = work::fork_tree::End::Interrupted;
    beginning.starts[0].answer_digest = None;
    trial.take(service::Message::Happened {
        work: target,
        event: engine::Event::ForkBegan {
            payer: None,
            reading: Some(Box::new(beginning)),
            run,
            round: 1,
            n: 1,
        },
    });
    (trial, reading)
}

fn keep_isolated_answer(trial: &mut Trial, reading: work::fork_tree::Reading) {
    trial.take(service::Message::Happened {
        work: WorkNumber(reading.target),
        event: engine::Event::ForkRead {
            payer: None,
            run: reading.run,
            round: reading.round,
            took: took(),
            reading: Box::new(reading),
            on: None,
        },
    });
}

// The caller can be interrupted before its saved result is taken any number of times. The target's prior answer
// and cost are enough to complete the call, even when the target has no tree from which another trial could start.
#[tokio::test(start_paused = true)]
async fn an_isolated_fork_replies_after_two_restarts_without_another_start_or_charge() {
    let (mut trial, reading) = saved_isolated_fork(true).await;
    let (target, caller, call) = (WorkNumber(reading.target), WorkNumber(reading.caller), reading.call);
    keep_isolated_answer(&mut trial, reading);
    let before = trial.work(target);

    for stop_again in [true, false] {
        trial.restart();
        trial.service.recover_forks().await.unwrap();
        loop {
            let message = trial.next_message().await.expect("the saved answer returns");
            if matches!(&message, service::Message::TrialResult { work, call: halt, .. }
             if *work == caller && *halt == call)
            {
                if !stop_again {
                    trial.taken(message);
                }
                break;
            }
            trial.taken(message);
        }
    }
    let result = fork_call(&trial.work(caller)).1.expect("the caller kept the result");
    assert!(result.contains("The saved answer."), "{result}");
    assert!(result.contains("47%") && result.contains("compacted"), "{result}");
    assert!(trial.forks.asked.lock().expect("the forks asked").is_empty());
    let after = trial.work(target);
    assert_eq!(after.fork_began, before.fork_began);
    assert_eq!(after.forked, before.forked);
}

// The saved transcript and its cost must be available to a queued caller before the first driver read after opening.
#[tokio::test(start_paused = true)]
async fn an_isolated_fork_recovers_its_answer_and_cost_before_redelivering_the_call() {
    let (mut trial, reading) = saved_isolated_fork(true).await;
    let (target, caller, call) = (WorkNumber(reading.target), WorkNumber(reading.caller), reading.call);
    assert!(trial.work(target).forked.is_empty());

    trial.restart();
    trial.service.recover_forks().await.unwrap();
    while !trial.work(caller).results.contains_key(&call) {
        trial.step().await.expect("the recovered call is answered");
    }

    let result = trial.work(caller).results[&call].read().expect("the text is held");
    assert!(result.contains("The saved answer."), "{result}");
    let target = trial.work(target);
    assert_eq!(target.fork_began.len(), 1);
    assert_eq!(target.forked.len(), 1);
    assert_eq!(target.forked[0].took, crate::works::what_a_left_fork_took());
    assert_eq!(target.forked[0].reading.as_deref(), Some(&reading));
    assert!(trial.forks.asked.lock().expect("the forks asked").is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_restarted_call_keeps_the_isolated_forks_recorded_refusal() {
    use work::fork_tree::{End, Reason, Stage, Stop};
    let (mut trial, mut reading) = saved_isolated_fork(true).await;
    let (target, caller, call) = (WorkNumber(reading.target), WorkNumber(reading.caller), reading.call);
    let start = &mut reading.starts[0];
    start.ended = End::Refused;
    start.answer_digest = None;
    start.stop = Some(Stop {
        stage: Stage::Final,
        reason: Reason::Limit,
    });
    keep_isolated_answer(&mut trial, reading);

    trial.restart();
    trial.service.recover_forks().await.unwrap();
    while !trial.work(caller).results.contains_key(&call) {
        trial.step().await.expect("the recovered call is refused");
    }
    let result = trial.work(caller).results[&call].read().expect("the text is held");
    assert!(result.contains("final answer validation"), "{result}");
    assert!(result.contains("The read or evidence limit was reached."), "{result}");
    let history = format!(
        "Query `forked.reading` on {target} for the trial of {caller}, call {}.",
        call.0
    );
    assert!(result.contains(&history), "{result}");
    assert_eq!(trial.work(target).forked.len(), 1);
    assert!(trial.forks.asked.lock().expect("the forks asked").is_empty());
    assert_eq!(trial.forks.script.lock().expect("the forks").trial_answers_read, 0);
}

// Recovery accounts for a start even when its caller has no authority to use its saved answer.
#[tokio::test(start_paused = true)]
async fn recovery_keeps_the_charge_without_reading_another_projects_answer() {
    let (mut trial, reading) = saved_isolated_fork(false).await;
    let (target, caller, call) = (WorkNumber(reading.target), WorkNumber(reading.caller), reading.call);

    trial.restart();
    trial.service.recover_forks().await.unwrap();
    while !trial.work(caller).results.contains_key(&call) {
        trial.step().await.expect("the recovered call is refused");
    }

    let result = trial.work(caller).results[&call].read().expect("the text is held");
    assert!(result.contains("same recorded project"), "{result}");
    let target = trial.work(target);
    assert_eq!(target.fork_began.len(), 1);
    assert_eq!(target.forked.len(), 1);
    assert_eq!(target.forked[0].took, crate::works::what_a_left_fork_took());
    assert!(trial.forks.asked.lock().expect("the forks asked").is_empty());
    assert_eq!(trial.forks.script.lock().expect("the forks").trial_answers_read, 0);
}

#[tokio::test(start_paused = true)]
async fn recovery_keeps_the_charge_after_the_asking_work_is_cancelled() {
    let (mut trial, reading) = saved_isolated_fork(true).await;
    let (target, caller, call) = (WorkNumber(reading.target), WorkNumber(reading.caller), reading.call);
    trial.act(caller, Act::Cancel { why: None }).unwrap();

    trial.restart();
    trial.service.recover_forks().await.unwrap();
    while !trial.work(caller).results.contains_key(&call) {
        trial.step().await.expect("the withdrawn call is recorded");
    }

    assert_eq!(
        *trial.work(caller).results[&call].read().expect("the text is held"),
        *Scripted::halts().withdrawn
    );
    let target = trial.work(target);
    assert_eq!(target.fork_began.len(), 1);
    assert_eq!(target.forked.len(), 1);
    assert_eq!(target.forked[0].reading.as_deref(), Some(&reading));
    assert_eq!(target.forked[0].took, crate::works::what_a_left_fork_took());
    assert!(trial.forks.asked.lock().expect("the forks asked").is_empty());
    assert_eq!(trial.forks.script.lock().expect("the forks").trial_answers_read, 0);
}

#[tokio::test(start_paused = true)]
async fn a_saved_isolated_answer_is_withdrawn_when_cancel_is_taken_before_its_delivery() {
    let (mut trial, reading) = saved_isolated_fork(true).await;
    let (caller, call) = (WorkNumber(reading.caller), reading.call);
    keep_isolated_answer(&mut trial, reading.clone());
    trial.restart();
    trial.service.recover_forks().await.unwrap();
    loop {
        let message = trial
            .next_message()
            .await
            .expect("the recovered answer reaches the loop");
        if matches!(&message, service::Message::TrialResult { work, call: halt, .. } if *work == caller && *halt == call)
        {
            trial.act(caller, Act::Cancel { why: None }).unwrap();
            assert_eq!(
                *trial.work(caller).results[&call].read().expect("the text is held"),
                *Scripted::halts().withdrawn,
                "withdrawal does not wait for the isolated task's reply"
            );
            trial.taken(message);
            break;
        }
        trial.taken(message);
    }
    assert_eq!(
        *trial.work(caller).results[&call].read().expect("the text is held"),
        *Scripted::halts().withdrawn
    );
}

#[tokio::test(start_paused = true)]
async fn a_later_isolated_end_does_not_close_an_earlier_unrecorded_end() {
    let (mut trial, first) = saved_isolated_fork(true).await;
    let target = WorkNumber(first.target);
    let mut later = first.clone();
    later.fork = 2;
    trial.take(service::Message::Happened {
        work: target,
        event: engine::Event::ForkBegan {
            payer: None,
            run: later.run,
            round: later.round,
            n: later.fork,
            reading: Some(Box::new(later.clone())),
        },
    });
    keep_isolated_answer(&mut trial, later);
    let record = trial.work(target);
    let unended = work::unended_forks(&record);
    assert_eq!(unended.iter().map(|began| began.n).collect::<Vec<_>>(), [first.fork]);
}

#[tokio::test(start_paused = true)]
async fn an_interrupted_isolated_fork_keeps_its_reads_and_rechecks_its_original_tree() {
    let (mut trial, mut reading) = saved_isolated_fork(true).await;
    let (target, caller, call) = (WorkNumber(reading.target), WorkNumber(reading.caller), reading.call);
    let start = &mut reading.starts[0];
    start.ended = work::fork_tree::End::Interrupted;
    start.answer_digest = None;
    start.replies.push(work::fork_tree::Reply {
        parts: vec![work::fork_tree::Part {
            path: Some("design/decisions/first.md".into()),
            from: 1,
            last: Some(20),
            next: Some(21),
            refusal: None,
        }],
        request: "request".into(),
        digest: "reply".into(),
        written: true,
        acknowledged: false,
        model_called: false,
    });
    trial.forks.saved.lock().expect("the saved exchanges")[0] = (reading.clone(), String::new());
    trial.restart();
    trial.service.recover_forks().await.unwrap();
    while !trial.work(caller).results.contains_key(&call) {
        trial.step().await.expect("the waiting call is retried");
    }
    let result = trial.work(caller).results[&call].read().expect("the text is held");
    assert!(result.contains("design tree version could not be verified"), "{result}");
    let target = trial.work(target);
    assert_eq!(target.forked.len(), 1);
    assert_eq!(target.forked[0].reading.as_deref(), Some(&reading));
    assert_eq!(target.forked[0].took, crate::works::what_a_left_fork_took());
    assert!(trial.forks.asked.lock().expect("the forks asked").is_empty());
    assert_eq!(trial.forks.script.lock().expect("the forks").trial_answers_read, 0);
}

#[tokio::test(start_paused = true)]
async fn an_ordinary_fork_can_still_be_asked_from_another_project() {
    let mut trial = Trial::with_fork_script(plan_asking(REQUEST));
    answer_the_first_works_own_call(&trial);
    trial.will_answer(Ok(wrote("The ordinary cross-project answer.")));
    let (_, target) = trial.add("Original work", &[]);
    trial.let_on(target);
    trial.first_round_back(target).await;
    let home = add_home(&mut trial.service, "two");
    let (_, caller) = trial.add_placed(driver::NewItem {
        project: "two".into(),
        under: vec![home],
        ..new_item("The work asking from another project", &[])
    });
    trial.let_on(caller);
    while trial.work(caller).results.is_empty() {
        trial.step().await.expect("the ordinary fork answers");
    }
    let result = fork_call(&trial.work(caller)).1.unwrap();
    assert!(result.contains("The ordinary cross-project answer."), "{result}");
    let asked = trial.forks.asked.lock().expect("the forks asked");
    assert_eq!(asked.len(), 2);
    assert!(
        asked
            .iter()
            .all(|fork| fork.work == target && fork.tree_trial.is_none())
    );
}

// Reads: the work that asked gives the call up (it is cancelled) while its fork runs: the fork is cut, the call has the
// carriers' words for a withdrawn call, and what the cut fork took is kept with the work it was asked of. Fails where the
// fork goes on for ever, or the call is left with no result.
#[tokio::test(start_paused = true)]
async fn a_fork_asked_by_a_tool_is_cut_where_the_work_that_asked_is_cancelled() {
    let mut trial = Trial::asking_forks(REQUEST);
    answer_the_first_works_own_call(&trial);
    let (_, first) = trial.add("Greet the user", &[]);
    trial.let_on(first);
    trial.drive(first).await;
    trial.until_released().await;
    trial.forks.script.lock().expect("the forks").waits = true;
    let (_, second) = trial.add("Greet the user again", &[]);
    trial.let_on(second);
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
    assert_eq!(
        *trial.work(second).results[&call].read().expect("the text is held"),
        *Scripted::halts().withdrawn
    );
    while trial.work(first).forked.len() < 2 {
        trial.step().await.expect("what the cut fork took is kept");
    }
    assert_eq!(trial.work(first).forked[1].took, crate::works::what_a_cut_fork_took());
}

// Reads: a cell whose call asks for a round's message to be sent again is given the fork's whole return, a request for
// tools among it: the loop reads the request, prepares the fork at the round before in the session and asks the carrier
// to send the message. The carrier is scripted, so the return's form is not checked here. Fails where the request is
// refused, where it is carried out as a question, whose block the return does not hold, or where another round is sent
// or begun at.
#[tokio::test(start_paused = true)]
async fn a_cell_that_asks_for_a_message_to_be_sent_again_is_given_the_whole_return() {
    let mut trial = Trial::asking_forks(r#"{"work": 3, "resend": {"run": 1, "round": 2}}"#);
    let answer = r#"{"tools":{"query":[{"sql":"SELECT 1"}]}}"#;
    let forked = Forked {
        answer: Some(answer.to_string()),
        ..answered(took())
    };
    // One work is enough: it asks for a message of a round of its own.
    trial.will_answer(Ok(forked));
    let (_, first) = trial.add("Greet the user", &[]);
    assert_eq!(first, WorkNumber(3), "the request names the first work");
    trial.let_on(first);
    // The work goes no further than the call's result: what comes after it reads nothing of the fork.
    let answered = |work: &Work| {
        (work.halts.iter()).any(|(call, what)| {
            matches!(what, Halt::Asked(Ask::Tool { name, .. }) if name == driver::timed::FORK)
                && work.results.contains_key(call)
        })
    };
    while !answered(&trial.work(first)) {
        if trial.owners_call(first).is_some() {
            trial.let_go_on(first);
        }
        trial.step().await.expect("the fork is answered");
    }
    let result = fork_call(&trial.work(first)).1.expect("the call has its result");
    let asked = trial.forks.asked.lock().expect("the forks asked").clone();
    assert!(result.starts_with(&format!("{answer}\n\nThe fork cost $")), "{result}");
    let [fork] = asked.as_slice() else {
        panic!("one fork is asked: {asked:?}");
    };
    assert_eq!((fork.work, fork.run.0, fork.round), (WorkNumber(3), 1, 1));
    let resend = fork.resend.as_ref().expect("a message to send");
    assert_eq!((resend.run.0, resend.round), (1, 2));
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
    trial.let_on(first);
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
    trial.let_on(second);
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
// for the stage and known cause, and a work that asked is let go on, not paused (plan B2: "comes back as the tool's
// text, not a pause"). What a fork that ran took is kept with the work it was asked of, and a refused one leaves
// nothing there. The result tells the diagnostic's facts and none of the words the carrier kept of the failure, which
// are for the command line, and a fork that ran twice, its first start met by the usage limit, is told in order with
// its one cost, one beginning, one spend and the processes it left. The words each diagnostic is told in are the unit
// tests of the tool's. Fails where the call has another result, where the work is paused (`asked_once` takes the work
// to its end, and `Trial::drive` fails where a work stops at a pause), where a refused fork is recorded, where the
// program's text or the failure's words reach the caller, or where the two starts are counted more or less than once.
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
        on: None,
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
    // These strings come from different parts of the carrier's diagnostic and the program's attempted answer.
    let private = [
        "unrelated-comment",
        "/private/fork-test/credential",
        "rejected-attempt",
        "raw-stop-line",
    ];
    let details = private.join(" ");
    let no_details = |result: &str| {
        for detail in private {
            assert!(!result.contains(detail), "{result}");
        }
    };
    let text_only = Forked {
        answer: None,
        text: details.clone(),
        diagnostic: ForkDiagnostic::started(ForkProgress {
            end: ForkEnd::ProgramError,
            problem: Some(ForkProblem::Reported(Failure::Unavailable)),
            question_calls: Some(true),
        }),
        ..answered(took())
    };
    let (_, result, _) = ask_again(&mut trial, vec![Ok(text_only)]).await;
    assert!(result.contains("The model service was unavailable."), "{result}");
    no_details(&result);
    let mut twice = ForkFailed::before_start(details, ForkPreparation::CredentialUnavailable);
    twice.diagnostic.earlier = Some(ForkAttempt::Started(ForkProgress {
        end: ForkEnd::ProgramError,
        problem: Some(ForkProblem::Reported(Failure::UsageLimit)),
        question_calls: Some(true),
    }));
    twice.took = Some(took());
    twice.left = 2;
    let (began, spent) = {
        let target = trial.work(WorkNumber(3));
        (target.fork_began.len(), target.forked.len())
    };
    let (_, result, asked) = ask_again(&mut trial, vec![Err(twice)]).await;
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
    no_details(&result);
    assert_eq!(asked.len(), 1);
    let target = trial.work(WorkNumber(3));
    assert_eq!(target.fork_began.len(), began + 1, "one beginning for the call");
    assert_eq!(target.forked.len(), spent + 1, "one spend for the call");
    assert_eq!(target.forked[spent].took, took());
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
    trial.let_on(first);
    trial.drive(first).await;
    trial.until_released().await;
    for (read, first_context, held, compacted_first, expired, unpriced, after) in cases {
        let mut forked = wrote(own);
        (forked.read, forked.first_context, forked.held) = (read, first_context, held);
        (forked.compacted_first, forked.expired) = (compacted_first, expired);
        forked.took.unpriced = unpriced;
        trial.will_answer(Ok(forked));
        let (_, work) = trial.add("Greet the user again", &[]);
        trial.let_on(work);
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
    trial.let_on(first);
    trial.drive(first).await;
    trial.until_released().await;
    trial.forks.script.lock().expect("the forks").waits = true;
    let (_, second) = trial.add("Greet the user again", &[]);
    trial.let_on(second);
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
        trial.work(second).results[&call]
            .read()
            .expect("the text is held")
            .starts_with("found:\nRead again."),
        "{}",
        trial.work(second).results[&call].read().expect("the text is held")
    );
    assert_eq!(
        trial.forks.asked.lock().expect("the forks asked").len(),
        3,
        "the first work's own fork, the second's before the engine ended and again after"
    );
    // The start closed the running scope; the owner opens it again and the work goes to its end. A call answered twice
    // is failed by the trial's check as the work takes what comes next. Counting the answers kept could not fail, since
    // the engine keeps one.
    assert!(trial.held_by_its_start(), "the start closed the running scope");
    trial.open_what_the_start_closed();
    trial.drive(second).await;
    assert_eq!(
        trial.work(first).forked.len(),
        3,
        "what the first work's own fork took is kept, what the fork the engine ended on took, and what the second took"
    );
}
