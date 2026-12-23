//! A fork of a round's session asked through the handle, as the pages and the commands ask it: what it took, and what
//! its program left running, are kept with the work, whether it answered or failed having run, and nothing is kept of
//! one that was refused before its program ran. The agents' carrier is the test's, which answers each fork as the test says; what the real carrier
//! gives is tested in its own crate. Each test runs the loop on the paused clock until a round ran, then asks.

use decide::RunId;
use engine::Event;
use service::{Account, AccountChange, ForkAttempt, ForkFailed, ForkPreparation, Forked, Message, Refusal};
use store::{AccountAct, AccountKind, WorkNumber};
use work::{Left, Time, Took};

use crate::works::failing::{failing_as, flagged_in, flagged_script, unclassified_refusal_script};
use crate::works::{ACCOUNT, Pings, START, Trial, ran};

/// How long after the start the usage limit the plan's round meets resets, in milliseconds.
const RESETS_AFTER: u64 = 3_600_000;

impl Trial {
    /// Asks a fork of the run's last round that ended, while the loop takes what it is sent, as it does beside a page.
    async fn fork(
        &mut self,
        work: WorkNumber,
        run: RunId,
        question: &str,
    ) -> Result<Option<Result<Forked, String>>, Refusal> {
        self.fork_round(work, (run, None), question).await
    }

    /// Asks a fork of this round of the run, the run's last that ended where none is named, as [`Trial::fork`] does.
    async fn fork_round(
        &mut self,
        work: WorkNumber,
        (run, round): (RunId, Option<usize>),
        question: &str,
    ) -> Result<Option<Result<Forked, String>>, Refusal> {
        let handle = self.service.handle();
        let ask = handle.fork(work, run, round, (question.to_string(), "found".to_string()), true);
        tokio::pin!(ask);
        loop {
            tokio::select! {
                // The answer first where it and what its fork said are both there: the fork's task says what it took
                // before it ends, and what it said is taken after the answer is given, as a page's request gives it.
                biased;
                asked = &mut ask => return asked.map(|work| work.map(|answer| answer.map(|(forked, _)| forked))),
                message = self.inbox.recv() => {
                    match message.expect("the loop's channel stays open") {
                        // What a carrier says happened counts as answered, as `step` counts it, so that a work's
                        // letting go answered while the fork is asked is not left open.
                        Message::Happened { work, event } => {
                            self.happened(work, event);
                        }
                        message => self.service.take(message).expect("the loop takes it"),
                    }
                }
            }
        }
    }

    /// Why a preview of the round is refused, and the kind of the refusal.
    async fn preview_refused(&mut self, work: WorkNumber, run: RunId, round: usize) -> ForkAttempt {
        let handle = self.service.handle();
        let ask = handle.fork_preview(work, run, Some(round));
        tokio::pin!(ask);
        loop {
            tokio::select! {
                biased;
                asked = &mut ask => match asked {
                    Ok(Some(Err(failed))) => return failed.diagnostic.attempt,
                    other => panic!("the preview is refused: {other:?}"),
                },
                message = self.inbox.recv() => {
                    match message.expect("the loop's channel stays open") {
                        Message::Happened { work, event } => {
                            self.happened(work, event);
                        }
                        message => self.service.take(message).expect("the loop takes it"),
                    }
                }
            }
        }
    }

    /// Takes what comes until the work's fork is, and gives it.
    pub(super) async fn until_forked(&mut self) -> Event {
        loop {
            let event = self.step().await.expect("the fork's event comes");
            if matches!(event, Event::Forked { .. }) {
                return event;
            }
        }
    }

    /// The run of a round of the work that ran, once one did.
    pub(super) async fn first_run(&mut self, work: WorkNumber) -> RunId {
        while self.work(work).ran.is_empty() {
            self.step().await.expect("a round of the work runs");
        }
        self.work(work).ran[0].run
    }

    /// The run of a round of the work that ran and came back, once one did: a round that has ended is the one a fork is
    /// asked of.
    pub(super) async fn first_round_back(&mut self, work: WorkNumber) -> RunId {
        while self.work(work).records.returned.is_empty() {
            self.step().await.expect("a round of the work comes back");
        }
        self.work(work).ran[0].run
    }

    pub(super) fn will_answer(&self, answer: Result<Forked, ForkFailed>) {
        self.forks.answers.lock().expect("the forks").push_back(answer);
    }
}

/// What a fork that answered returns, whatever it took.
pub(super) fn answered(took: Took) -> Forked {
    Forked {
        into: "found".to_string(),
        answer: Some("{}".to_string()),
        text: String::new(),
        diagnostic: service::ForkDiagnostic::started(service::ForkProgress {
            end: service::ForkEnd::Returned,
            question_calls: None,
            problem: None,
        }),
        took,
        read: Some(25_800),
        first_context: Some(25_800),
        compacted_first: false,
        held: Some(25_800),
        expired: None,
        round: (RunId(1), 1),
        kept: "kept.answer".to_string(),
        account: ACCOUNT.to_string(),
        instead: None,
        usage: Vec::new(),
        account_addition: None,
        left: 0,
        on: None,
    }
}

pub(super) fn took() -> Took {
    Took {
        usd_micros: 81_000,
        uncached_tokens: 120,
        cache_written_tokens: Some(100),
        cached_tokens: 25_800,
        output_tokens: 30,
        ..Took::NOTHING
    }
}

// The fork gets the accounts it can use and the session account's limit as they stand when it is asked. The plan's
// round met the usage limit under the first account, and the owner took the second after that. An unrelated account
// serves neither the original session nor a second attempt. The scripted carriers on the paused clock: milliseconds.
#[tokio::test(start_paused = true)]
async fn a_fork_is_given_the_accounts_and_limits_as_they_stand_when_it_is_asked() {
    let mut trial = Trial::opened(
        failing_as("usage_limit", Some(RESETS_AFTER)),
        Some(Pings::default()),
        None,
    );
    trial.take_account(ACCOUNT);
    let (_, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    trial.until_the_owners_call(work).await;
    trial.let_go_on(work);
    while !trial.service.driver().limits().contains_key(ACCOUNT) {
        assert!(trial.step().await.is_some(), "the plan's round meets the limit");
    }
    let run = trial.first_round_back(work).await;
    trial.change_account(
        "second",
        AccountChange::Add {
            kind: AccountKind::Login,
            program: "claude".to_string(),
            heard: None,
        },
    );
    trial.account("second", AccountAct::Taken);
    trial.account("unrelated", AccountAct::Added);
    trial.will_answer(Ok(answered(took())));
    let asked = trial.fork(work, run, "Which words can be read two ways?").await;
    assert!(matches!(asked, Ok(Some(Ok(_)))), "{asked:?}");
    let given = trial.forks.asked.lock().expect("the forks asked").clone();
    assert_eq!(given.len(), 1);
    let choices = &given[0].accounts;
    assert_eq!(
        [choices.preferred.clone(), choices.fallback.clone()],
        [
            Some(Account {
                name: ACCOUNT.to_string(),
                kind: AccountKind::Token,
                program: "claude".to_string(),
                addition: trial.service.driver().accounts().addition(ACCOUNT),
            }),
            Some(Account {
                name: "second".to_string(),
                kind: AccountKind::Login,
                program: "claude".to_string(),
                addition: trial.service.driver().accounts().addition("second"),
            }),
        ],
        "the request carries just the session's account and the fallback as they stand"
    );
    assert_eq!(choices.resets, Some(Time(START.0 + RESETS_AFTER)));
}

// Reads: the fork's run, round and what it took are what the work keeps, as one entry of its own.
#[tokio::test(start_paused = true)]
async fn a_fork_that_answered_is_kept_with_the_work_as_the_round_it_was_asked_of_and_what_it_took() {
    let mut trial = Trial::warm();
    let (_, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    let run = trial.first_round_back(work).await;
    assert!(trial.work(work).forked.is_empty());
    trial.will_answer(Ok(Forked {
        on: Some(ran()),
        ..answered(took())
    }));
    let asked = trial.fork(work, run, "Which words can be read two ways?").await;
    assert!(matches!(asked, Ok(Some(Ok(_)))), "{asked:?}");
    let event = trial.until_forked().await;
    assert_eq!(
        event,
        Event::Forked {
            payer: None,
            run,
            round: 1,
            took: took(),
            on: Some(ran()),
        }
    );
    let kept = trial.work(work).forked;
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].on, Some(ran()));
    assert_eq!((kept[0].run, kept[0].round), (run, 1));
    assert_eq!(
        (
            kept[0].took.usd_micros,
            kept[0].took.uncached_tokens,
            kept[0].took.cache_written_tokens,
            kept[0].took.cached_tokens,
            kept[0].took.output_tokens
        ),
        (81_000, 120, Some(100), 25_800, 30)
    );
}

#[tokio::test(start_paused = true)]
async fn a_fork_that_ran_and_gave_no_answer_is_kept_with_what_it_took_and_says_why_it_failed() {
    let mut trial = Trial::warm();
    let (_, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    let run = trial.first_round_back(work).await;
    trial.will_answer(Err(ForkFailed {
        why: "The fork wrote no answer.".to_string(),
        diagnostic: Box::new(service::ForkDiagnostic::started(service::ForkProgress {
            end: service::ForkEnd::MissingReturn,
            question_calls: None,
            problem: None,
        })),
        took: Some(took()),
        left: 2,
        on: Some(Box::new(ran())),
    }));
    let asked = trial.fork(work, run, "Which words can be read two ways?").await;
    let Ok(Some(Err(said))) = asked else {
        panic!("a failed fork says why: {asked:?}");
    };
    assert!(said.starts_with("The fork wrote no answer."), "{said}");
    assert!(said.contains("It cost $0.0810."), "{said}");
    trial.until_forked().await;
    let kept = trial.work(work);
    assert_eq!(kept.forked.len(), 1);
    assert_eq!(kept.forked[0].took.usd_micros, 81_000);
    assert_eq!(kept.forked[0].on, Some(ran()));
    // What its program left running is kept with the round it was asked of, before what it took.
    let left: Vec<_> = (kept.left_behind.iter()).map(|l| (l.of.clone(), l.processes)).collect();
    assert_eq!(left, [(Left::Fork { run, round: 1 }, 2)]);
    assert!(
        kept.left_behind[0].at < kept.forked[0].at,
        "kept before what the fork took"
    );
}

#[tokio::test(start_paused = true)]
async fn a_fork_refused_before_its_program_ran_is_kept_nowhere_and_the_next_one_is_kept_alone() {
    let mut trial = Trial::warm();
    let (_, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    let run = trial.first_round_back(work).await;
    trial.will_answer(Err(ForkFailed::from("No account is in use.")));
    let refused = trial.fork(work, run, "Which words can be read two ways?").await;
    assert!(matches!(refused, Ok(Some(Err(_)))), "{refused:?}");
    assert!(trial.work(work).forked.is_empty());
    assert!(trial.work(work).left_behind.is_empty());
    // The next fork's entry is the first the loop is sent of forks: the refused one sent none.
    let next = Took {
        usd_micros: 7_000,
        ..took()
    };
    trial.will_answer(Ok(answered(next)));
    trial.fork(work, run, "And these?").await.expect("asked");
    let event = trial.until_forked().await;
    assert_eq!(
        event,
        Event::Forked {
            payer: None,
            run,
            round: 1,
            took: next,
            on: None,
        }
    );
    assert_eq!(trial.work(work).forked.len(), 1);
}

// Reads: the owner's background of the item, a fork of a round of a work that goes on is of a round that has ended. A
// fork of a work that has not ended no longer waits for the line's lock, which a round under way held and so kept it
// from a round not ended; so the request itself refuses a round with no end. The work's first round is asked as soon as
// it is recorded as begun, before it has returned. Fails where the request is passed on to the carrier.
#[tokio::test(start_paused = true)]
async fn a_fork_of_a_round_that_has_not_ended_is_refused_and_asks_no_carrier() {
    let mut trial = Trial::warm();
    let (_, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    let run = trial.first_run(work).await;
    let kept = trial.work(work);
    let returned = kept.records.returned.iter().filter(|r| r.run == run).count();
    assert_eq!(
        returned, 0,
        "the round has not come back: the test asks while it is under way"
    );
    trial.will_answer(Ok(answered(took())));
    let asked = trial.fork(work, run, "Which words can be read two ways?").await;
    assert!(
        matches!(asked, Ok(Some(Err(_)))),
        "a round under way is refused: {asked:?}"
    );
    assert!(trial.forks.asked.lock().expect("the forks asked").is_empty());
}

// A round the model service's safety check flagged is not forked: a fork begins at the round's last message, which is
// the message refused, so it would meet the refusal again and cost a round. The request is refused, saying so, and asks
// no carrier; a round of the same work that came before it is forked as any other. Fails where the fork of the flagged
// round is given to a carrier, or where the earlier round is refused.
#[tokio::test(start_paused = true)]
async fn a_fork_of_the_round_the_services_safety_check_flagged_is_refused_and_one_of_an_earlier_round_is_asked() {
    let (mut trial, work) = flagged_in(Trial::warm_scripted(flagged_script())).await;
    let run = (trial.work(work).records.started.iter())
        .find(|s| s.cell.as_str() == "plan")
        .expect("the plan ran")
        .run;
    trial.will_answer(Ok(answered(took())));
    match trial
        .fork_round(work, (run, Some(4)), "Which words can be read two ways?")
        .await
    {
        Ok(Some(Err(why))) => assert!(why.contains("flagged by the service's safety check"), "{why}"),
        other => panic!("the fork is refused: {other:?}"),
    }
    assert_eq!(
        trial.preview_refused(work, run, 4).await,
        ForkAttempt::NotStarted(ForkPreparation::Flagged)
    );
    assert!(trial.forks.asked.lock().expect("the forks asked").is_empty());
    trial
        .fork_round(work, (run, Some(1)), "Which words can be read two ways?")
        .await
        .expect("asked");
    let forks = trial.forks.asked.lock().expect("the forks asked").clone();
    assert_eq!(forks.len(), 1);
    // Where the program can fork only at the session's end, the refusal says that the last round was flagged.
    let origin = forks[0].origin.as_ref().expect("the round ran in a session");
    assert_eq!(origin.last_refused, Some(driver::history::LastRefusal::Flagged));
}

// A round the Codex program's safety check refused, which an earlier release kept as an unclassified error whose words
// carry the refusal, is not forked either: its last message is the one refused. Fails where the fork of such a round is
// given to a carrier.
#[tokio::test(start_paused = true)]
async fn a_fork_of_a_round_an_earlier_release_kept_a_codex_refusal_of_as_an_unclassified_error_is_refused() {
    let (mut trial, work) = flagged_in(Trial::warm_scripted(unclassified_refusal_script())).await;
    let run = (trial.work(work).records.started.iter())
        .find(|s| s.cell.as_str() == "plan")
        .expect("the plan ran")
        .run;
    trial.will_answer(Ok(answered(took())));
    match trial
        .fork_round(work, (run, Some(4)), "Which words can be read two ways?")
        .await
    {
        Ok(Some(Err(why))) => assert!(why.contains("flagged by the service's safety check"), "{why}"),
        other => panic!("the fork is refused: {other:?}"),
    }
    assert!(trial.forks.asked.lock().expect("the forks asked").is_empty());
}

// Reads: where no round is named, the round asked is the run's last that has ended, not the last that ran: the run is
// at its second round, which has begun and not come back, and the fork is of the first; a request that names the second
// is refused, saying it has not ended, and asks no carrier. Fails where the round under way is asked, or the first is
// not.
#[tokio::test(start_paused = true)]
async fn a_fork_with_no_round_named_is_of_the_runs_last_round_that_ended_and_the_round_under_way_is_refused() {
    let mut trial = Trial::warm();
    let (_, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    let run = trial.first_round_back(work).await;
    let second_under_way = |trial: &Trial| {
        let kept = trial.work(work);
        let back = kept.records.returned.iter().filter(|r| r.run == run).count();
        back == 1 && kept.ran.iter().any(|r| r.run == run && r.round == 2)
    };
    while !second_under_way(&trial) {
        trial.step().await.expect("the run's second round begins");
    }
    trial.will_answer(Ok(answered(took())));
    let asked = trial.fork(work, run, "Which words can be read two ways?").await;
    assert!(matches!(asked, Ok(Some(Ok(_)))), "{asked:?}");
    let forks = trial.forks.asked.lock().expect("the forks asked").clone();
    assert_eq!(forks.len(), 1);
    assert_eq!((forks[0].run, forks[0].round), (run, 1), "the round that ended");
    // Where the program can fork only at the session's end, the refusal says that the last round is under way.
    let origin = forks[0].origin.as_ref().expect("the round ran in a session");
    assert_eq!(origin.last_refused, Some(driver::history::LastRefusal::UnderWay));
    let named = trial
        .fork_round(work, (run, Some(2)), "Which words can be read two ways?")
        .await;
    let Ok(Some(Err(why))) = named else {
        panic!("a round under way is refused: {named:?}");
    };
    assert!(why.contains("Round 2") && why.contains("has not ended"), "{why}");
    assert_eq!(
        trial.preview_refused(work, run, 2).await,
        ForkAttempt::NotStarted(ForkPreparation::RoundUnderWay)
    );
    assert_eq!(trial.forks.asked.lock().expect("the forks asked").len(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_fork_of_a_work_that_has_ended_is_kept_with_it_too() {
    let mut trial = Trial::warm();
    let (_, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    let run = trial.first_round_back(work).await;
    trial.drive(work).await;
    trial.will_answer(Ok(answered(took())));
    let asked = trial.fork(work, run, "Which words can be read two ways?").await;
    assert!(matches!(asked, Ok(Some(Ok(_)))), "{asked:?}");
    trial.until_forked().await;
    let kept = trial.work(work).forked;
    assert_eq!(kept.len(), 1, "an ended work keeps what its fork took");
    assert_eq!(kept[0].took.usd_micros, 81_000);
}

// Reads: a fork is kept as begun, at a place before what it took, with the run, the round and its number, before its
// answer is given: what a fork the engine ends on took is read from that entry. Once it ends, none of its kind is left.
#[tokio::test(start_paused = true)]
async fn a_fork_is_kept_as_begun_before_what_it_took_and_is_unended_until_that_is_kept() {
    let mut trial = Trial::warm();
    let (_, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    let run = trial.first_round_back(work).await;
    trial.will_answer(Ok(answered(took())));
    trial
        .fork(work, run, "Which words can be read two ways?")
        .await
        .expect("asked");
    let kept = trial.work(work);
    assert_eq!(kept.fork_began.len(), 1, "begun before it answered");
    assert_eq!(
        (kept.fork_began[0].run, kept.fork_began[0].round, kept.fork_began[0].n),
        (run, 1, 1)
    );
    assert_eq!(work::unended_forks(&kept).len(), 1, "what it took is not kept yet");
    trial.until_forked().await;
    let kept = trial.work(work);
    assert!(kept.fork_began[0].at < kept.forked[0].at, "begun before it ended");
    assert!(work::unended_forks(&kept).is_empty(), "ended once what it took is kept");
}

// Reads: no fork begins once the engine is to stop, as no round does: the fork is refused, saying why, and kept nowhere.
// Fails where a fork asked after a stop was asked for begins as before.
#[tokio::test(start_paused = true)]
async fn a_fork_asked_once_the_engine_is_to_stop_is_refused_and_kept_nowhere() {
    let mut trial = Trial::warm();
    let (_, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    let run = trial.first_round_back(work).await;
    let (reply, _) = tokio::sync::oneshot::channel();
    trial.take(Message::Stop {
        at_once: false,
        works: store::OnRestart::Held,
        reply,
    });
    trial.will_answer(Ok(answered(took())));
    let asked = trial.fork(work, run, "Which words can be read two ways?").await;
    let Ok(Some(Err(said))) = asked else {
        panic!("a fork asked after a stop is refused: {asked:?}");
    };
    assert!(said.contains("to stop"), "{said}");
    let kept = trial.work(work);
    assert!(kept.fork_began.is_empty() && kept.forked.is_empty());
}

// Reads: whoever asks a fork gives the request up, and the fork is cut and kept with what it took, which no one is told:
// its program is stopped, and a fork the carrier ends so takes what its stream says. Fails where the fork is dropped with
// the request, and nothing is kept of what it took.
#[tokio::test(start_paused = true)]
async fn a_fork_whose_request_is_given_up_is_cut_and_kept_with_what_it_took() {
    let mut trial = Trial::warm();
    let (_, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    let run = trial.first_round_back(work).await;
    trial.forks.script.lock().expect("the forks").waits = true;
    let handle = trial.service.handle();
    let mut ask = Box::pin(handle.fork(
        work,
        run,
        None,
        ("Which words can be read two ways?".to_string(), "found".to_string()),
        true,
    ));
    loop {
        tokio::select! {
            _ = &mut ask => panic!("the fork waits to be cut"),
            message = trial.inbox.recv() => {
                match message.expect("the loop's channel stays open") {
                    Message::Happened { work, event } => {
                        trial.happened(work, event);
                    }
                    message => trial.service.take(message).expect("the loop takes it"),
                }
                if !trial.work(work).fork_began.is_empty() {
                    break;
                }
            }
        }
    }
    drop(ask);
    let event = trial.until_forked().await;
    assert_eq!(
        event,
        Event::Forked {
            payer: None,
            run,
            round: 1,
            took: super::what_a_cut_fork_took(),
            on: None,
        }
    );
    assert!(work::unended_forks(&trial.work(work)).is_empty());
}

// Reads: a fork that began and was not recorded as ended, the engine having ended, is recorded as the engine starts
// again, with what the carrier says it took; one recorded as ended is not asked about again. Fails where the engine
// ending first loses what the fork took.
#[tokio::test(start_paused = true)]
async fn a_fork_the_engine_ended_on_is_kept_with_what_it_took_as_the_engine_starts_again_and_once() {
    let mut trial = Trial::warm();
    let (_, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    let run = trial.first_run(work).await;
    let (reply, answer) = tokio::sync::oneshot::channel();
    trial.take(Message::ForkBegins {
        payer: None,
        reading: None,
        work,
        run,
        round: 1,
        n: 3,
        reply,
    });
    assert!(
        answer.await.expect("the loop answered").is_ok(),
        "the loop recorded the beginning"
    );
    trial.restart();
    assert_eq!(
        work::unended_forks(&trial.work(work)).len(),
        1,
        "the engine ended before it was kept"
    );
    trial.service.recover_forks().await.expect("the forks are recovered");
    let kept = trial.work(work);
    assert!(work::unended_forks(&kept).is_empty());
    assert_eq!(kept.forked.len(), 1);
    assert_eq!(
        kept.forked[0].took.usd_micros,
        super::what_a_left_fork_took().usd_micros
    );
    assert_eq!((kept.forked[0].run, kept.forked[0].round), (run, 1));
    assert_eq!(kept.forked[0].on, Some(ran()), "what recovery read it ran on");
    let lefts: Vec<_> = (trial.forks.script.lock().expect("the forks").lefts.iter())
        .map(|l| (l.work, l.run, l.round, l.n))
        .collect();
    assert_eq!(lefts, [(work, run, 1, 3)]);
    trial.service.recover_forks().await.expect("nothing is left to recover");
    assert_eq!(trial.work(work).forked.len(), 1, "once");
    assert_eq!(trial.forks.script.lock().expect("the forks").lefts.len(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_fork_recovers_the_prices_acknowledged_at_its_start() {
    async fn begin(
        trial: &mut Trial,
        inbox: &mut tokio::sync::mpsc::UnboundedReceiver<Message>,
        request: &service::Fork,
        n: usize,
    ) -> driver::prices::ForkPrices {
        let (answer, ()) = tokio::join!(request.teller.begins(request.run, request.round, n), async {
            trial.take(inbox.recv().await.expect("the carrier asks to begin"));
        });
        answer.expect("the beginning was kept")
    }

    let mut trial = Trial::warm_scripted(service::Script::read("").expect("the default script"));
    let (_, work) = trial.add("Recover the prices at the fork's start", &[]);
    trial.let_on(work);
    let run = trial.first_round_back(work).await;
    let shape = driver::prices::Shape {
        written: 2.0,
        output: Some(5.0),
        read_most: 0.1,
    };
    let price =
        |view: &driver::prices::ForkPrices| view.learned_for("claude", [super::MODEL], &shape).into_values().next();
    let mut checkpoints = Vec::new();
    let (to, mut inbox) = tokio::sync::mpsc::unbounded_channel();
    let ask = |trial: &Trial, run| {
        service::fork_of(
            trial.service.driver(),
            (work, run, Some(1)),
            ("Which reports apply?".to_string(), "found".to_string()),
            (
                service::ForkTeller::new(work, to.clone()),
                tokio::sync::watch::channel(false).1,
            ),
        )
        .expect("the work")
        .expect("the fork can be requested")
    };
    let finish = |trial: &mut Trial, run| {
        trial.happened(
            work,
            Event::Forked {
                payer: None,
                run,
                round: 1,
                took: Took::NOTHING,
                on: None,
            },
        );
    };
    let report = |trial: &mut Trial, line: &str, uncached_tokens, cached_tokens, usd_micros| {
        trial.happened(
            work,
            Event::Pinged {
                line: line.to_string(),
                session: 0,
                failed: None,
                spent: work::Spent {
                    took: Took {
                        usd_micros,
                        uncached_tokens,
                        cache_written_tokens: Some(0),
                        cached_tokens,
                        ..Took::NOTHING
                    },
                    ..work::Spent::NOTHING
                },
                on: None,
            },
        );
    };
    let reviewer_opened = |trial: &Trial| {
        trial
            .service
            .driver()
            .tally(work)
            .expect("the tally")
            .began_on(&trial.work(work), "reviewer", 0)
            .is_some()
    };

    finish(&mut trial, run); // An older end that had no recorded start.
    let request = ask(&trial, run);
    assert!(price(&trial.service.driver().fork_prices(work, run, 1)).is_none());
    let completed = begin(&mut trial, &mut inbox, &request, 1).await;
    assert!(price(&completed).is_none(), "no reports at the first start");
    checkpoints.push((trial.work(work), price(&completed)));
    let request = ask(&trial, run);
    report(&mut trial, "engineer", 16, 0, 64);
    report(&mut trial, "engineer", 0, 16, 16);
    report(&mut trial, "reviewer", 0, 16, 32);
    let waiting = trial.work(work);
    assert!(
        !reviewer_opened(&trial),
        "the reviewer's ping is waiting for its session"
    );
    let first = begin(&mut trial, &mut inbox, &request, 2).await;
    let original = price(&first).expect("the reports received while the request waited give a fit");
    assert_eq!(
        (original.input, original.read),
        (4.0, 1.0),
        "only the engineer's reports"
    );
    checkpoints.push((trial.work(work), Some(original)));
    // One end closes the earliest start of this round (file 1), even though file 2 has also begun.
    finish(&mut trial, run);
    let later_request = ask(&trial, run);

    let other = loop {
        let event = trial.step().await.expect("the reviewer's round runs");
        if let Event::Ran { run: other, .. } = event
            && reviewer_opened(&trial)
        {
            break other;
        }
    };
    assert_ne!(other, run);
    while trial.work(work).records.returned.iter().all(|end| end.run != other) {
        trial.step().await.expect("the reviewer comes back");
    }
    let other_request = ask(&trial, other);
    begin(&mut trial, &mut inbox, &other_request, 1).await;
    finish(&mut trial, other);
    let other_request = ask(&trial, other);
    let other_open = begin(&mut trial, &mut inbox, &other_request, 2).await;
    let second = begin(&mut trial, &mut inbox, &later_request, 4).await;
    let with_reviewer = price(&second).expect("the reviewer now contributes");
    assert_eq!(with_reviewer.input, 4.0);
    assert!(
        (with_reviewer.read - 1.2).abs() < 1e-12,
        "the deferred ping joined the fit"
    );
    checkpoints.push((trial.work(work), Some(with_reviewer)));
    let final_request = ask(&trial, run);
    report(&mut trial, "engineer", 16, 0, 32);
    let third = begin(&mut trial, &mut inbox, &final_request, 6).await;
    let after_report = price(&third).expect("the late report still gives a fit");
    // The fresh-only reports give input = (1/4 + 1/2) / ((1/4)^2 + (1/2)^2).
    assert!((after_report.input - 2.4).abs() < 1e-12);
    assert!((after_report.read - 1.2).abs() < 1e-12);
    checkpoints.push((trial.work(work), Some(after_report)));

    let outline = flow::Outline::of(&super::trial_flow());
    let as_named = |_: &str, model: &str| model.to_string();
    let mut at_starts = driver::history::Tally::default();
    let mut at_reports = driver::history::Tally::of_outline(&outline, &waiting, &as_named);
    for (i, (prefix, expected)) in checkpoints.iter().enumerate() {
        at_starts.catch_up_outline(&outline, prefix, &as_named);
        assert_eq!(price(&at_starts.fork_prices("claude")), *expected, "start {i}");
        if i > 0 {
            at_reports.catch_up_outline(&outline, prefix, &as_named);
            assert_eq!(
                price(&at_reports.fork_prices("claude")),
                *expected,
                "start {i} with the deferred ping indexed separately"
            );
        }
    }

    trial.restart();
    trial.service.recover_forks().await.expect("the forks are recovered");
    let recovered = trial.forks.script.lock().expect("the forks");
    let got: Vec<_> = recovered
        .lefts
        .iter()
        .map(|fork| (fork.run, fork.round, fork.n, fork.next_file, price(&fork.prices)))
        .collect();
    assert_eq!(
        got,
        [
            (run, 1, 2, Some(4), Some(original)),
            (other, 1, 2, None, price(&other_open)),
            (run, 1, 4, Some(6), Some(with_reviewer)),
            (run, 1, 6, None, Some(after_report)),
        ]
    );
    assert!(work::unended_forks(&trial.work(work)).is_empty());
}

#[tokio::test(start_paused = true)]
async fn recovery_supplies_a_forks_historical_ping_prices_after_a_flow_move() {
    use decide::Seq;
    use store::{KeptFlow, Storage, Store};

    let mut trial = Trial::warm();
    let flow = repo_flows::deliver();
    let mut outline = flow::Outline::of(&flow);
    let cell = outline.cells[0].id.clone();
    outline.cells[0].agent = true;
    let mut store = Store::open(&trial.path).expect("the store");
    for line in ["old", "new"] {
        outline.cells[0].line = Some(line.to_string());
        store
            .keep_flow(&KeptFlow {
                version: line.to_string(),
                name: flow.name.clone(),
                files: Default::default(),
                outline: outline.to_json(),
            })
            .expect("the flow version is kept");
    }
    let mut kept = work::Work::default();
    let run = RunId(1);
    kept.added_on("old".to_string());
    kept.flows.push(work::OnFlow {
        at: Seq(10),
        version: Some("new".to_string()),
    });
    kept.moments.push(work::Moment {
        from: Seq(1),
        at: START,
        launch: None,
        applied: None,
    });
    kept.records.push_started(decide::Started {
        run,
        at: Seq(1),
        cell,
        because: Vec::new(),
        basis: Default::default(),
    });
    let spent = |usd_micros, uncached_tokens, cached_tokens| work::Spent {
        took: Took {
            usd_micros,
            uncached_tokens,
            cached_tokens,
            cache_written_tokens: Some(0),
            ..Took::NOTHING
        },
        ..work::Spent::NOTHING
    };
    for (round, at, line, model, input, read) in [
        (1, 2, "old", "sonnet", 3_000, 30_000),
        (2, 12, "new", "opus", 6_000, 60_000),
    ] {
        kept.records.push_rounds(decide::Round { run, at: Seq(at) });
        kept.given.insert((run, round), work::Given::Task);
        let mut on = super::ran_on(None);
        on.model = model.to_string();
        kept.ran.push(work::Ran {
            at: Seq(at + 1),
            run,
            round,
            attempt: 1,
            on,
        });
        kept.measured.push(work::Measured {
            at: Seq(at + 2),
            run,
            round,
            attempt: 1,
            measures: Default::default(),
        });
        kept.records.push_returned(decide::Returned {
            run,
            at: Seq(at + 3),
            ended: decide::Ending::CameBack,
            calls_line: None,
            failed: None,
        });
        kept.spent.insert((run, round), spent(input, 1_000, 0));
        kept.pinged.push(work::Pinged {
            at: Seq(at + 4),
            line: line.to_string(),
            session: 0,
            spent: spent(read, 0, 100_000),
            failed: None,
            on: None,
        });
    }
    for (at, round, n) in [(7, 1, 1), (17, 2, 2), (18, 1, 3)] {
        kept.fork_began.push(work::ForkBegan {
            payer: None,
            reading: None,
            at: Seq(at),
            run,
            round,
            n,
        });
    }
    kept.records.push_abandoned(decide::Abandoned {
        at: Seq(19),
        run,
        guarded: false,
        why: None,
    });
    kept.records.push_cancels(Seq(20));
    let (_, number) = store
        .add(
            &store::First {
                title: "Recover a historical fork".to_string(),
                level: None,
                project: None,
                depends_on: Vec::new(),
                tags: Vec::new(),
                continues: None,
            },
            &flow.name,
            START,
            &kept,
            Default::default(),
        )
        .expect("the work is kept");
    drop(store);

    trial.restart();
    trial.service.recover_forks().await.expect("the fork is recovered");
    let recovered = trial.forks.script.lock().expect("the forks");
    let [early, another_round, late] = recovered.lefts.as_slice() else {
        panic!("three forks were sent for recovery")
    };
    let shape = driver::prices::Shape {
        written: 1.25,
        output: Some(5.0),
        read_most: 0.1,
    };
    assert_eq!(
        (early.next_file, another_round.next_file, late.next_file),
        (Some(3), None, None)
    );
    let both = &[("sonnet", 3.0, 0.3), ("opus", 6.0, 0.6)];
    for (left, round, n, expected) in [
        (early, 1, 1, &[("sonnet", 3.0, 0.3)][..]),
        (another_round, 2, 2, &both[..]),
        (late, 1, 3, &both[..]),
    ] {
        assert_eq!((left.work, left.run, left.round, left.n), (number, run, round, n));
        assert_eq!(left.program.as_deref(), Some("claude"));
        let prices = left.prices.learned_for("claude", ["sonnet", "opus"], &shape);
        assert_eq!(
            prices.len(),
            expected.len(),
            "prices at the start of fork {n}: {prices:?}"
        );
        for &(model, input, read) in expected {
            let price = &prices[&("claude".to_string(), model.to_string())];
            assert!((price.input - input).abs() < 1e-12);
            assert!((price.read - read).abs() < 1e-12);
        }
    }
}

#[tokio::test(start_paused = true)]
async fn recovery_keeps_both_fork_charges_when_a_later_rounds_line_is_unreadable() {
    use decide::{CellId, Seq};
    use store::{KeptFlow, Storage, Store};

    let mut trial = Trial::warm();
    let flow = repo_flows::deliver();
    let outline = flow::Outline::of(&flow);
    let version = "historical";
    let mut store = Store::open(&trial.path).expect("the store");
    store
        .keep_flow(&KeptFlow {
            version: version.to_string(),
            name: flow.name.clone(),
            files: Default::default(),
            outline: outline.to_json(),
        })
        .expect("the historical flow is kept");
    let mut kept = work::Work::default();
    kept.added_on(version.to_string());
    kept.moments.push(work::Moment {
        from: Seq(1),
        at: START,
        launch: None,
        applied: None,
    });
    let run = RunId(1);
    let later = RunId(8);
    for (run, at, cell) in [
        (run, 1, outline.cells[0].id.clone()),
        (later, 8, CellId::from("missing")),
    ] {
        kept.records.push_started(decide::Started {
            run,
            at: Seq(at),
            cell,
            because: Vec::new(),
            basis: Default::default(),
        });
        kept.records.push_rounds(decide::Round { run, at: Seq(at + 1) });
        kept.given.insert((run, 1), work::Given::Task);
        kept.ran.push(work::Ran {
            at: Seq(at + 2),
            run,
            round: 1,
            attempt: 1,
            on: super::ran_on(None),
        });
        kept.records.push_returned(decide::Returned {
            run,
            at: Seq(at + 3),
            ended: decide::Ending::CameBack,
            calls_line: None,
            failed: None,
        });
        kept.spent.insert((run, 1), work::Spent::NOTHING);
        kept.records.push_abandoned(decide::Abandoned {
            at: Seq(at + 4),
            run,
            guarded: false,
            why: None,
        });
    }
    for (at, n) in [(6, 1), (7, 3)] {
        kept.fork_began.push(work::ForkBegan {
            payer: None,
            reading: None,
            at: Seq(at),
            run,
            round: 1,
            n,
        });
    }
    kept.records.push_cancels(Seq(13));
    let (_, number) = store
        .add(
            &store::First {
                title: "Recover forks despite a later unreadable round".to_string(),
                level: None,
                project: None,
                depends_on: Vec::new(),
                tags: Vec::new(),
                continues: None,
            },
            &flow.name,
            START,
            &kept,
            Default::default(),
        )
        .expect("the work is kept");
    drop(store);

    trial.restart();
    let tally = trial.service.driver().tally(number).expect("the work is held");
    assert_eq!(
        tally.first_unreadable().map(|(run, round, _)| (run, round)),
        Some((later, 1))
    );
    let handle = trial.service.handle();
    // The stop is taken after startup recovery. A failure in recovery ends the launch before it answers the stop.
    let (result, stopped) = tokio::join!(
        trial.service.run(trial.inbox),
        handle.stop(true, store::OnRestart::Held),
    );
    let durable = Store::open(&trial.path)
        .expect("the store")
        .load(number)
        .expect("the work");
    assert_eq!(durable.forked.len(), 2, "each charge should be kept: {result:?}");
    assert_eq!(result, Ok(store::EndHow::Stopped));
    stopped.expect("the service answered the stop");
    assert!(work::unended_forks(&durable).is_empty());
}

// Reads: a fork whose carrier broke after it said it began, so that its task ended without saying what it took, is
// ended by an entry of what it took not being known, as every fork that began is ended by one; the fork asked after it
// is ended by its own, and none is left unended. Fails where the broken fork is left with no end, which the next
// fork's end would be taken for, leaving its own beginning unended to be recorded again as the engine starts.
#[tokio::test(start_paused = true)]
async fn a_fork_whose_carrier_broke_after_it_began_is_ended_by_a_spend_not_known_and_the_next_fork_by_its_own() {
    let mut trial = Trial::warm();
    let (_, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    let run = trial.first_round_back(work).await;
    trial.forks.script.lock().expect("the forks").panics = true;
    let broken = trial.fork(work, run, "Which words can be read two ways?").await;
    let Ok(Some(Err(said))) = broken else {
        panic!("a fork whose carrier broke says so: {broken:?}");
    };
    assert!(said.contains("task failed"), "{said}");
    let event = trial.until_forked().await;
    assert_eq!(
        event,
        Event::Forked {
            payer: None,
            run,
            round: 1,
            took: Took::not_known(),
            on: None,
        }
    );
    assert!(
        work::unended_forks(&trial.work(work)).is_empty(),
        "the broken fork has its end"
    );
    trial.will_answer(Ok(answered(took())));
    trial
        .fork(work, run, "Which words can be read two ways?")
        .await
        .expect("asked");
    assert_eq!(
        work::unended_forks(&trial.work(work)).len(),
        1,
        "begun, and not ended yet"
    );
    trial.until_forked().await;
    let kept = trial.work(work);
    assert_eq!(kept.fork_began.len(), 2);
    assert_eq!(kept.forked.len(), 2);
    assert!(work::unended_forks(&kept).is_empty());
}

// Reads: the contract of `Message::ForkBegins` (a fork is begun only where the loop recorded its beginning, and the
// reply says so, or refuses): a beginning the engine's own rules refuse, here of a round the run never had, is
// answered with a refusal, so that the carrier does not start the program of a fork whose cost no record would hold.
// Fails where the loop answers that it recorded what it did not.
#[tokio::test(start_paused = true)]
async fn a_beginning_the_work_does_not_take_is_refused_in_the_reply_and_kept_nowhere() {
    let mut trial = Trial::warm();
    let (_, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    let run = trial.first_run(work).await;
    let (reply, mut answer) = tokio::sync::oneshot::channel();
    trial.take(Message::ForkBegins {
        payer: None,
        reading: None,
        work,
        run,
        round: 99,
        n: 1,
        reply,
    });
    let said = answer.try_recv().expect("the loop answered at once");
    assert!(
        said.is_err(),
        "no beginning was recorded, and the reply says it was: {said:?}"
    );
    assert!(trial.work(work).fork_began.is_empty());
}

// Reads: the engine that is to stop at once refuses a beginning as the one that is to stop when nothing is under way
// does (`stop` and `stop --now` both end the engine, so a fork begun after either is one whose cost may go
// unrecorded). Fails where only the plain stop refuses.
#[tokio::test(start_paused = true)]
async fn a_fork_asked_once_the_engine_is_to_stop_at_once_is_refused_too() {
    let mut trial = Trial::warm();
    let (_, work) = trial.add("Greet the user", &[]);
    trial.let_on(work);
    let run = trial.first_run(work).await;
    let (stop_reply, _) = tokio::sync::oneshot::channel();
    trial.take(Message::Stop {
        at_once: true,
        works: store::OnRestart::Held,
        reply: stop_reply,
    });
    let (reply, mut answer) = tokio::sync::oneshot::channel();
    trial.take(Message::ForkBegins {
        payer: None,
        reading: None,
        work,
        run,
        round: 1,
        n: 1,
        reply,
    });
    let said = answer.try_recv().expect("the loop answered at once");
    let failed = said.expect_err("the fork was refused");
    assert_eq!(
        failed.diagnostic.attempt,
        service::ForkAttempt::NotStarted(service::ForkPreparation::EngineStopping)
    );
    assert!(trial.work(work).fork_began.is_empty());
}

// Reads: each fork the engine ended on is recorded once as the engine starts again, whichever work it was asked in:
// one of a work that has ended as of one still going, each asked of the carrier with its own work, run, round and
// number. Fails where only the works that have not ended are looked at, or one fork's record stands for another's.
#[tokio::test(start_paused = true)]
async fn forks_the_engine_ended_on_are_recorded_for_a_work_that_ended_and_for_one_that_did_not() {
    let mut trial = Trial::warm();
    let (_, ended) = trial.add("Greet the user", &[]);
    let (_, going) = trial.add("Greet the user again", &[]);
    trial.let_on(ended);
    trial.let_on(going);
    let ended_run = trial.first_run(ended).await;
    let going_run = trial.first_run(going).await;
    trial.drive(ended).await;
    for (work, run, n) in [(ended, ended_run, 2), (going, going_run, 5)] {
        let (reply, answer) = tokio::sync::oneshot::channel();
        trial.take(Message::ForkBegins {
            payer: None,
            reading: None,
            work,
            run,
            round: 1,
            n,
            reply,
        });
        assert!(answer.await.expect("the loop answered").is_ok());
    }
    trial.restart();
    trial.service.recover_forks().await.expect("recovered");
    for work in [ended, going] {
        let kept = trial.work(work);
        assert!(
            work::unended_forks(&kept).is_empty(),
            "work {} is left with one",
            work.0
        );
        assert_eq!(kept.forked.len(), 1, "work {}", work.0);
        assert_eq!(
            kept.forked[0].took.usd_micros,
            super::what_a_left_fork_took().usd_micros
        );
    }
    let mut lefts: Vec<_> = (trial.forks.script.lock().expect("the forks").lefts.iter())
        .map(|l| (l.work, l.run, l.round, l.n))
        .collect();
    lefts.sort();
    let mut said = vec![(ended, ended_run, 1, 2), (going, going_run, 1, 5)];
    said.sort();
    assert_eq!(lefts, said);
}
