//! A project's architect changes the project's items by the tool `act`, whose batch the loop makes itself with the
//! driver it holds, as the call is handed out: before the reads the same return asks for, which see what it made; one
//! batch a return; and a request that cannot be read, or that the driver refuses, is answered with every reason,
//! nothing being made. A batch that closes pull requests is answered once the host of the project said what came of
//! each, which a stop between the batch and the close does not make twice. The work here is a project's root on the
//! keeper's flow (`keeper_flow`), whose build asks for the calls the script says; the items are numbered from #1, the
//! root's.

use std::sync::{Arc, Mutex};

use decide::HaltId;
use driver::NewItem;
use service::{Act, Message, PullClosed, Rounds, Script, Scripted};
use store::{ItemNumber, NewObservation, Observations, WorkNumber};
use work::{Ask, Halt, Time, Work};

use super::looking::HostAsked;
use crate::works::{Forks, KEEPER, Trial, home, new_item, trial_script_text};

/// The file of the tool `act` in the repository.
const ACT_FILE: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../flow/agents/tools/act.toml"));

/// The tool `act` as this file says it, the items' level the one level of the tests.
fn acting_of(file: &str) -> Arc<service::Acting> {
    let tool: flow::agents::Tool = toml::from_str(file).expect("the file of act reads");
    Arc::new(service::Acting {
        tool,
        levels: service::Levels::one("1", "The one level of the tests."),
    })
}

/// The tool `act` as the repository's file says it.
pub(super) fn acting() -> Arc<service::Acting> {
    acting_of(ACT_FILE)
}

/// The trial's script, with the keeper's build asking for these calls in its first round, as the trial's build asks
/// for the CI.
fn script_asking(asks: &str) -> Script {
    Script::read(&script_text_asking(asks)).expect("the script reads")
}

/// The text of [`script_asking`].
fn script_text_asking(asks: &str) -> String {
    format!(
        "{}\n[[flows.{KEEPER}.rounds]]\ncell = \"build\"\nasks = [{asks}]\n",
        trial_script_text()
    )
}

/// A call of the tool `act` as the script asks for it, of this batch.
fn act(batch: &str) -> String {
    format!("{{ tool = \"act\", input = '{batch}' }}")
}

/// Views that say how many works the driver holds as they are worked out, and keep it.
#[derive(Default)]
struct Counting {
    held: Mutex<Vec<usize>>,
}

impl service::Views for Counting {
    fn reads_host(&self, _: &str) -> bool {
        false
    }

    fn look(
        &self,
        driver: &driver::Driver,
        _: Time,
        _: (WorkNumber, Option<&str>),
        _: &str,
        _: Option<&service::HostRead>,
    ) -> String {
        let works = driver.works().count();
        self.held.lock().expect("the counts").push(works);
        format!("The driver holds {works} works.")
    }

    fn item(&self, _: &driver::Driver, _: Time, _: (WorkNumber, Option<&str>), item: ItemNumber) -> String {
        unreachable!("no round of these trials is given an entry that names {item}")
    }
}

/// The loop with this script, whose cells may ask for the tool `act`, and for `look` through these views.
fn trial(script: Script, views: Option<Arc<Counting>>) -> Trial {
    let forks = Forks {
        acting: Some(acting()),
        views: views.map(|views| views as Arc<dyn service::Views>),
        ..Forks::default()
    };
    Trial::opened_by(script, (None, None), Scripted::halts(), forks)
}

/// The loop with this script, whose cells may ask for the tool `act`, the acts' host closing pull requests as `host`
/// says.
fn trial_closing(script: Script, host: Arc<HostAsked>) -> Trial {
    let forks = Forks {
        acting: Some(acting()),
        host: Some(host),
        ..Forks::default()
    };
    Trial::opened_by(script, (None, None), Scripted::halts(), forks)
}

/// Adds the project's root on the keeper's flow, #1.
fn add_root(trial: &mut Trial) -> WorkNumber {
    let (item, work) = trial.add_placed(NewItem {
        flow: KEEPER.to_string(),
        root: true,
        ..new_item("Keep the project", &[])
    });
    assert_eq!(item, ItemNumber(1), "the requests name the root as #1");
    work
}

/// The project's root on the keeper's flow, #1, let on.
fn root(trial: &mut Trial) -> WorkNumber {
    let work = add_root(trial);
    trial.let_on(work);
    work
}

/// The work's calls of a tool, in the order made, each with its result where it has one.
fn calls_of(work: &Work, tool: &str) -> Vec<(HaltId, Option<String>)> {
    (work.records.halted.iter())
        .filter(
            |halted| matches!(work.halts.get(&halted.halt), Some(Halt::Asked(Ask::Tool { name, .. })) if name == tool),
        )
        .map(|halted| {
            (
                halted.halt,
                work.results
                    .get(&halted.halt)
                    .map(|r| r.read().expect("the text is held").to_string()),
            )
        })
        .collect()
}

#[tokio::test(start_paused = true)]
async fn an_insert_reads_saved_text_and_the_next_insert_reads_the_trial_version() {
    let batch = concat!(
        r##"{"why":"Fill in the request.","acts":["##,
        r##"{"change":"#2","insert":{"block":"request","version":1,"after_line":2,"text":"追加"}},"##,
        r##"{"change":"#2","insert":{"block":"request","version":2,"after_line":4,"text":"Last"}}]}"##,
    );
    let mut trial = trial(script_asking(&act(batch)), None);
    let root = add_root(&mut trial);
    let block = decide::BlockId::from("request");
    let (item, target) = trial.add_placed(NewItem {
        under: vec![ItemNumber(1)],
        writes: vec![driver::FirstWrite {
            block: block.clone(),
            content: "Intro\r\n\r\nEnd".to_owned(),
            value: None,
        }],
        ..new_item("Greet the user", &[])
    });
    assert_eq!(item, ItemNumber(2));
    trial.let_on(root);
    assert_eq!(until_acted(&mut trial, root, 1).await, ["Every act was made."]);
    trial.restart();
    let target = trial.work(target);
    assert_eq!(target.records.next_number(&block), 4);
    let at = target.records.place(&block, 3).unwrap();
    assert_eq!(
        &*target.content(&block, at).unwrap().unwrap(),
        "Intro\r\n\r\n追加\r\nEnd\r\nLast"
    );
    let actor = target.acted_for(at).expect("the write has a maker");
    assert!(matches!(actor.by, work::Actor::Architect { .. }));
    assert_eq!(actor.why.as_deref(), Some("Fill in the request."));
}

#[tokio::test(start_paused = true)]
async fn a_stale_insert_refuses_the_whole_batch_after_an_earlier_full_write() {
    let batch = concat!(
        r##"{"why":"Fill in the request.","acts":[{"change":"#2","write":{"request":"First"}},"##,
        r##"{"change":"#2","insert":{"block":"request","version":1,"after_line":1,"text":"More"}},"##,
        r##"{"change":"#2","insert":{"block":"request","version":2,"after_line":2,"text":"More"}},"##,
        r##"{"change":"#2","insert":{"block":"plan","version":1,"after_line":1,"text":"More"}}]}"##,
    );
    let mut trial = trial(script_asking(&act(batch)), None);
    let root = add_root(&mut trial);
    let block = decide::BlockId::from("request");
    let (item, target) = trial.add_placed(NewItem {
        under: vec![ItemNumber(1)],
        writes: vec![driver::FirstWrite {
            block: block.clone(),
            content: "Original".to_owned(),
            value: None,
        }],
        ..new_item("Greet the user", &[])
    });
    assert_eq!(item, ItemNumber(2));
    trial.let_on(root);
    let result = until_acted(&mut trial, root, 1).await.remove(0);
    assert!(
        result.contains("`request` is now version 2; the insert named version 1"),
        "{result}"
    );
    assert!(result.contains("`request` has no line 2"), "{result}");
    assert!(result.contains("`plan` is not written by you"), "{result}");
    let work = trial.work(target);
    assert_eq!(work.records.next_number(&block), 2);
    let at = work.records.place(&block, 1).unwrap();
    assert_eq!(&*work.content(&block, at).unwrap().unwrap(), "Original");
}

/// Takes what comes until each of the work's first calls of the tool `act` has its result, letting the work's runs go
/// on at their limits; gives their results.
async fn until_acted(trial: &mut Trial, work: WorkNumber, calls: usize) -> Vec<String> {
    loop {
        let acted = calls_of(&trial.work(work), "act");
        if acted.len() >= calls && acted[..calls].iter().all(|(_, result)| result.is_some()) {
            return acted[..calls].iter().filter_map(|(_, result)| result.clone()).collect();
        }
        if trial.owners_call(work).is_some() {
            trial.let_go_on(work);
            continue;
        }
        if trial.step().await.is_none() {
            panic!(
                "nothing more comes, and work {} is at {:?}",
                work.0,
                trial.decision(work)
            );
        }
    }
}

/// Whether each of the work's calls of the tool `act` made its batch, in the order made, as the store kept it with the
/// call's answer; none where it kept nothing.
fn made_of(trial: &Trial, work: WorkNumber) -> Vec<Option<bool>> {
    let calls: Vec<HaltId> = calls_of(&trial.work(work), "act")
        .into_iter()
        .map(|(halt, _)| halt)
        .collect();
    let kept = (trial.service.driver().batch_outcomes(work, &calls)).expect("what came of the batches is read");
    calls
        .iter()
        .map(|call| kept.get(call).map(|outcome| outcome.made))
        .collect()
}

/// How many works the driver holds.
fn works(trial: &Trial) -> usize {
    trial.service.driver().works().count()
}

// The batch of a return is made before every other call of the return, whatever their order: a view the return asks
// before its batch is worked out once the item the batch adds is held. The result names the number the add's `as` got,
// and the root depends on the item added under it.
#[tokio::test(start_paused = true)]
async fn a_batch_is_made_before_the_reads_its_return_asks_and_they_see_what_it_made() {
    let views = Arc::new(Counting::default());
    let batch = concat!(
        r##"{"why": "The greeting comes first.", "acts": "##,
        r##"[{"add": "Greet the user", "as": "a", "flow": "trial", "under": ["#1"]}]}"##,
    );
    let look = "{ tool = \"look\", input = '[{\"items\": 0}]' }";
    let mut trial = trial(script_asking(&format!("{look}, {}", act(batch))), Some(views.clone()));
    let work = root(&mut trial);
    let before = works(&trial);
    let results = until_acted(&mut trial, work, 1).await;
    let added = ItemNumber(before as u64 + 1);
    assert_eq!(results, [format!("Every act was made.\n`a` is {added}.")]);
    let held = views.held.lock().expect("the counts").clone();
    assert_eq!(
        held,
        [before + 1],
        "the view is worked out once, and sees the item the batch added"
    );
    let root = (trial.service.driver().works())
        .find(|kept| kept.head.item == ItemNumber(1))
        .map(|kept| kept.item.depends_on.clone())
        .expect("the root");
    assert!(root.contains(&added), "the root depends on the item added under it");
}

// A batch that waits for the host's word on a pull request is still made before the other calls of its return: the view
// the return asks sees the item the batch adds. Fails where the view is worked out while the host is asked.
#[tokio::test(start_paused = true)]
async fn a_batch_that_waits_for_the_host_is_made_before_the_reads_its_return_asks() {
    let views = Arc::new(Counting::default());
    let batch = concat!(
        r##"{"why": "It merged by hand.", "acts": [{"add": "Greet the user", "as": "a", "flow": "trial", "##,
        r##""under": ["#1"]}, {"change": "a", "merged_outside": 559}]}"##,
    );
    let look = "{ tool = \"look\", input = '[{\"items\": 0}]' }";
    let text = format!(
        "{}\n[[merged]]\nproject = \"trial\"\nnumber = 559\n",
        script_text_asking(&format!("{look}, {}", act(batch)))
    );
    let mut trial = trial(Script::read(&text).expect("the script reads"), Some(views.clone()));
    let work = root(&mut trial);
    let before = works(&trial);
    until_acted(&mut trial, work, 1).await;
    while views.held.lock().expect("the counts").is_empty() {
        trial.step().await.expect("the view is asked for");
    }
    assert_eq!(*views.held.lock().expect("the counts"), [before + 1]);
}

// A call of act withdrawn while the host is asked makes no batch, and the calls kept behind it are not carried out: the
// work is cancelled before the loop takes what the host said. Fails where the answer makes the batch of a withdrawn
// call, or a call kept behind it is carried out after it was withdrawn.
#[tokio::test(start_paused = true)]
async fn a_batch_withdrawn_while_the_host_is_asked_is_not_made_nor_are_the_calls_behind_it() {
    let views = Arc::new(Counting::default());
    let batch = concat!(
        r##"{"why": "It merged by hand.", "acts": [{"add": "Greet the user", "as": "a", "flow": "trial", "##,
        r##""under": ["#1"]}, {"change": "a", "merged_outside": 559}]}"##,
    );
    let look = "{ tool = \"look\", input = '[{\"items\": 0}]' }";
    let text = format!(
        "{}\n[[merged]]\nproject = \"trial\"\nnumber = 559\n",
        script_text_asking(&format!("{look}, {}", act(batch)))
    );
    let mut trial = trial(Script::read(&text).expect("the script reads"), Some(views.clone()));
    let work = root(&mut trial);
    let before = works(&trial);
    let held_back = loop {
        if trial.owners_call(work).is_some() {
            trial.let_go_on(work);
            continue;
        }
        let message = (trial.next_message().await).expect("the host says whether the pull request merged");
        if matches!(message, Message::PullsAsked { .. }) {
            break message;
        }
        trial.taken(message);
    };
    trial
        .act(work, Act::Cancel { why: None })
        .expect("the work is cancelled");
    trial.taken(held_back);
    while trial.step().await.is_some() {}
    assert_eq!(works(&trial), before, "the withdrawn batch was made");
    assert_eq!(*views.held.lock().expect("the counts"), Vec::<usize>::new());
}

/// The result of a batch the root's architect asks for with answering on, how many works the batch added and whether the
/// store kept it as made, under the tool `act` of this file.
async fn asked_with_answering(batch: &str, file: &str) -> (String, usize, Vec<Option<bool>>) {
    let forks = Forks {
        acting: Some(acting_of(file)),
        ..Forks::default()
    };
    let mut trial = Trial::opened_by(script_asking(&act(batch)), (None, None), Scripted::halts(), forks);
    let (reply, mut answer) = tokio::sync::oneshot::channel();
    trial.take(Message::SetArchitectAnswers { answering: true, reply });
    answer.try_recv().expect("the loop answers").expect("the switch is on");
    let work = root(&mut trial);
    let before = works(&trial);
    let result = until_acted(&mut trial, work, 1).await.remove(0);
    let added = works(&trial) - before;
    (result, added, made_of(&trial, work))
}

/// What the refusal of an `account` key says of act number `n`, which is a `change`.
fn account_refused(n: usize) -> String {
    format!(
        "Nothing was done, as the batch was refused:\n\
         - act {n}, `change`: an item's account is the owner's and no act changes it; a work paused for a safety \
         refusal stays paused for the owner."
    )
}

// No act of the architect names an account, whether answering is on or not and whatever else the batch holds: a
// `change` that carries `account`, a name or null, is refused whole in words that say whose the account is, and the
// add before it is not made. Fails where the architect's batch pins, rebinds or unpins an item, or makes any act of
// a batch that asks for it.
#[tokio::test(start_paused = true)]
async fn an_architects_change_naming_an_account_is_refused_whole_and_makes_nothing() {
    let add = r##"{"add": "Compare the greeting", "as": "a", "flow": "trial", "under": ["#1"]}"##;
    for (account, hold) in [
        (r#""comparison-account""#, r#", "hold_before_merge": true"#),
        ("null", ""),
    ] {
        let batch = format!(
            r##"{{"why": "Compare the models.", "acts": [{add}, {{"change": "a", "account": {account}{hold}}}]}}"##
        );
        let (result, added, made) = asked_with_answering(&batch, ACT_FILE).await;
        assert_eq!(result, account_refused(2));
        assert_eq!(added, 0, "the add of the refused batch is not made");
        assert_eq!(made, [Some(false)], "the batch is kept as refused");
    }
}

// An old session that still pins and lets the work on in one batch is refused at the pin, and the work stays as it was.
// The refusal does not depend on the words of the flow: it holds on a flow whose `act` still declares `account`.
// Fails where the engine takes the key because the flow's file declares it.
#[tokio::test(start_paused = true)]
async fn an_old_flows_account_property_does_not_let_the_architect_pin_and_resume_in_one_batch() {
    // The file as it stood before the property was taken out, or the repository's file where it already is.
    let declared = match ACT_FILE.contains("\naccount = {") {
        true => ACT_FILE.to_string(),
        false => ACT_FILE.replace(
            "hold_before_merge = { type = \"boolean\" }",
            "account = { type = [\"string\", \"null\"] }\nhold_before_merge = { type = \"boolean\" }",
        ),
    };
    assert!(declared.contains("\naccount = {"), "the old file declares `account`");
    let batch = concat!(
        r##"{"why": "Try the other account.", "acts": ["##,
        r##"{"add": "Refused work", "as": "a", "flow": "trial", "under": ["#1"]}, "##,
        r##"{"change": "a", "account": "other"}, {"resume": "a"}]}"##,
    );
    let (result, added, made) = asked_with_answering(batch, &declared).await;
    assert_eq!(result, account_refused(2));
    assert_eq!(added, 0);
    assert_eq!(made, [Some(false)]);
}

#[tokio::test(start_paused = true)]
async fn the_architect_can_set_a_merge_hold_in_the_batch_that_adds_the_item() {
    let batch = concat!(
        r##"{"why": "Read the comparison before it merges.", "acts": ["##,
        r##"{"add": "Compare the greeting", "as": "comparison", "flow": "trial", "under": ["#1"]}, "##,
        r##"{"change": "comparison", "hold_before_merge": true}]}"##,
    );
    let mut trial = trial(script_asking(&act(batch)), None);
    let (reply, mut answer) = tokio::sync::oneshot::channel();
    trial.take(Message::SetArchitectAnswers { answering: true, reply });
    answer.try_recv().expect("the loop answers").expect("the switch is on");
    let work = root(&mut trial);

    let result = until_acted(&mut trial, work, 1).await.remove(0);
    assert_eq!(made_of(&trial, work), [Some(true)], "{result}");
    let driver = trial.service.driver();
    let item = &driver.work(WorkNumber(2)).expect("the comparison work is added").item;
    assert!(item.holds_before_merge, "the comparison holds before its merge");
    let change = item.changes().last().expect("the hold was recorded");
    assert_eq!(change.why.as_deref(), Some("Read the comparison before it merges."));
    assert!(matches!(&change.by, Some(work::Actor::Architect { work: 1, .. })));
}

// A new session the architect asks for is kept with its line and the architect's call across a restart, and begins
// nothing: an item added under the open root runs at once, so the batch puts it on hold, and the request leaves it so.
#[tokio::test(start_paused = true)]
async fn the_architects_session_request_keeps_its_line_and_attribution_across_restart() {
    let why = "The next round should read the updated project rules.";
    let batch = format!(
        concat!(
            r##"{{"why": "{}", "acts": ["##,
            r##"{{"add": "Compare the greeting", "as": "comparison", "flow": "trial", "under": ["#1"]}}, "##,
            r##"{{"hold": "comparison", "reason": "Read the rules first."}}, "##,
            r##"{{"new_session": "comparison", "line": "engineer"}}]}}"##
        ),
        why
    );
    let mut trial = trial(script_asking(&act(&batch)), None);
    let (reply, mut answer) = tokio::sync::oneshot::channel();
    trial.take(Message::SetArchitectAnswers { answering: true, reply });
    answer.try_recv().expect("the loop answers").expect("the switch is on");
    let architect = root(&mut trial);

    let result = until_acted(&mut trial, architect, 1).await.remove(0);
    assert_eq!(made_of(&trial, architect), [Some(true)], "{result}");
    let call = trial
        .work(architect)
        .records
        .halted
        .last()
        .expect("the architect's call")
        .clone();
    trial.restart();

    let work = trial.work(WorkNumber(2));
    let sessions: Vec<_> = work.sessions.iter().collect();
    let [session] = sessions.as_slice() else {
        panic!("one session request was recorded: {sessions:?}");
    };
    assert_eq!(session.line, "engineer");
    let kept = trial
        .service
        .driver()
        .work(WorkNumber(2))
        .expect("the comparison work is kept");
    assert!(kept.item.hold.is_some(), "the session request leaves the item on hold");
    assert!(work.records.rounds.is_empty(), "the request begins no round");
    assert_eq!(
        work.acted_for(session.at),
        Some(&work::Acted {
            by: work::Actor::Architect {
                project: "trial".to_string(),
                work: architect.0,
                run: call.run,
                call: call.halt,
            },
            why: Some(why.to_string()),
        })
    );
}

// A return holds one batch: a second in the same return is refused, says so, and makes nothing, while the first is
// made.
#[tokio::test(start_paused = true)]
async fn a_second_batch_in_one_return_is_refused_and_makes_nothing() {
    let first = concat!(
        r##"{"why": "The greeting comes first.", "acts": "##,
        r##"[{"add": "Greet the user", "flow": "trial", "under": ["#1"]}]}"##,
    );
    let second = concat!(
        r##"{"why": "And the goodbye.", "acts": "##,
        r##"[{"add": "Say goodbye", "flow": "trial", "under": ["#1"]}]}"##,
    );
    let mut trial = trial(script_asking(&format!("{}, {}", act(first), act(second))), None);
    let work = root(&mut trial);
    let before = works(&trial);
    let results = until_acted(&mut trial, work, 2).await;
    assert_eq!(
        results,
        [
            "Every act was made.",
            "Nothing was done: one return holds one batch of `act`, and this is a second. Put every act in one batch.",
        ]
    );
    assert_eq!(works(&trial), before + 1, "only the first batch's item was added");
    assert_eq!(
        made_of(&trial, work),
        [Some(true), Some(false)],
        "the second is kept as refused"
    );
}

// A request whose acts cannot be read is answered with every fault, each by the act it is of, and nothing of it is
// made, not even the act that reads.
#[tokio::test(start_paused = true)]
async fn a_request_that_cannot_be_read_says_each_fault_and_makes_nothing() {
    let batch = concat!(
        r##"{"why": "Tidy.", "acts": [{"add": "Greet the user", "flow": "trial", "under": ["#1"]}, "##,
        r##"{"hold": "b", "reason": "Wait."}, {"resume": "#1", "follow": "#1"}, "##,
        r##"{"talk": "#1", "to": "owner", "text": "Hello."}]}"##,
    );
    let mut trial = trial(script_asking(&act(batch)), None);
    let work = root(&mut trial);
    let before = works(&trial);
    let results = until_acted(&mut trial, work, 1).await;
    assert_eq!(
        results,
        ["Nothing was done, as the batch was refused:\n\
             - act 2, `hold`: \"b\" names no item: write an item as \"#721\", or as the `as` of an earlier `add`.\n\
             - act 3, `?`: it names more than one act: `resume`, `follow`.\n\
             - act 4, `talk`: `talk` needs `after`."]
    );
    assert_eq!(works(&trial), before, "nothing was added");
    assert_eq!(made_of(&trial, work), [Some(false)], "the batch is kept as refused");
}

// A batch the driver refuses is answered with every refusal at once, in the tool's words, and makes nothing: here a
// change of an item of another project, #2, and a hold of the root.
#[tokio::test(start_paused = true)]
async fn a_batch_the_driver_refuses_says_every_refusal_in_the_tools_words() {
    let batch = concat!(
        r##"{"why": "Tidy.", "acts": [{"change": "#2", "title": "Say goodbye politely"}, "##,
        r##"{"hold": "#1", "reason": "Wait."}]}"##,
    );
    let mut trial = trial(script_asking(&act(batch)), None);
    let work = root(&mut trial);
    let (other, _) = trial.add_placed(NewItem {
        project: "elsewhere".to_string(),
        ..home()
    });
    assert_eq!(other, ItemNumber(2));
    let results = until_acted(&mut trial, work, 1).await;
    assert_eq!(
        results,
        ["Nothing was done, as the batch was refused:\n\
             - act 1, `change`: #2 is of another project, or of none: you reach only your project's items.\n\
             - act 2, `hold`: #1 is your root: on it you only `talk` and change which items it depends on.\n\
             Each reason is judged on the items as this batch's acts would leave them, not as they stand now."]
    );
    let title = (trial.service.driver().works())
        .find(|kept| kept.head.item == other)
        .map(|kept| kept.item.title.clone());
    assert_eq!(title.as_deref(), Some("Home"));
}

// A fresh opinion from a person takes a build past its send-back limit while the batch is checked. The refusal names
// the request act that wrote it even when an earlier request act expanded to two, and the refusal keeps neither change.
// The root runs from its add, so its first round fails, which the engine pauses it for: its batch is made only once the
// owner lets it on, with #2 waiting at its limit.
#[tokio::test(start_paused = true)]
async fn a_refused_go_on_names_the_earlier_act_that_removed_the_limit() {
    let batch = concat!(
        r##"{"why": "Tidy.", "acts": [{"change": "#2", "title": "Greet politely", "level": "1"}, "##,
        r##"{"change": "#2", "write": {"opinions": "Use a shorter greeting."}}, "##,
        r##"{"go_on": "#2"}, {"go_on": "#3"}]}"##,
    );
    let text = format!(
        "{}[[flows.{KEEPER}.rounds]]\ncell = \"plan\"\nfails = \"The command line program could not start.\"\n",
        script_text_asking(&act(batch))
    );
    let mut script = Script::read(&text).expect("the script reads");
    script.flows.extend(super::acts::objecting().flows);
    let mut trial = trial(script, None);
    let keeper = add_root(&mut trial);
    let under_root = |title| NewItem {
        under: vec![ItemNumber(1)],
        ..new_item(title, &[])
    };
    let (item, work) = trial.add_placed(under_root("Greet the user"));
    let (idle, _) = trial.add_placed(under_root("Say goodbye"));
    assert_eq!((item, idle), (ItemNumber(2), ItemNumber(3)));
    trial.let_on(work);
    trial.until_the_owners_call(work).await;
    trial.let_go_on(work);
    let at_limit = |decision: &decide::Decision| {
        matches!(decision, decide::Decision::Wait { at, on } if at.as_str() == "build"
            && on.contains(&decide::Waited::Limit { runs: 3, by: "review".into() }))
    };
    trial.until(work, at_limit).await;
    let before = trial.work(work).records.written.len();
    assert!(
        decide::paused(&trial.work(keeper).records),
        "the root's failed round paused it"
    );
    trial.let_on(keeper);
    let results = until_acted(&mut trial, keeper, 1).await;
    assert!(at_limit(&trial.decision(work)));
    assert_eq!(trial.work(work).records.written.len(), before);
    assert_eq!(trial.service.driver().work(work).unwrap().item.title, "Greet the user");
    assert_eq!(made_of(&trial, keeper), [Some(false)]);
    assert_eq!(
        results,
        ["Nothing was done, as the batch was refused:\n\
          - act 3, `go_on`: #2 would no longer wait at its limit at build after act 2 in this batch.\n\
          - act 4, `go_on`: #3 waits at no limit that you let it go on past.\n\
          Each reason is judged on the items as this batch's acts would leave them, not as they stand now.\n\
          - not made, though not refused: 1 `change`, 2 `change`."]
    );
}

// A request that names the new acts wrongly is answered with every fault, nothing being made: an observation not
// written as one, an `observations` that neither takes in nor deletes, a `tell` with no words, a `close_pull` with no
// number and an `observe` with no text.
#[tokio::test(start_paused = true)]
async fn a_request_whose_new_acts_cannot_be_read_says_each_fault_and_makes_nothing() {
    let batch = concat!(
        r##"{"why": "Tidy.", "acts": [{"observations": ["OO12"], "delete": true}, {"observations": ["O12"]}, "##,
        r##"{"tell": "two", "text": " "}, {"close_pull": "PR12"}, {"observe": "Slow"}]}"##,
    );
    let mut trial = trial(script_asking(&act(batch)), None);
    let work = root(&mut trial);
    let before = works(&trial);
    let results = until_acted(&mut trial, work, 1).await;
    assert_eq!(
        results,
        ["Nothing was done, as the batch was refused:\n\
             - act 1, `observations`: \"OO12\" names no observation: write one as \"O12\".\n\
             - act 2, `observations`: `observations` takes either `take_into` or `\"delete\": true`.\n\
             - act 3, `tell`: `tell` needs `text`.\n\
             - act 4, `close_pull`: `close_pull` holds \"PR12\", which it does not take.\n\
             - act 5, `observe`: `observe` needs `text`."]
    );
    assert_eq!(works(&trial), before, "nothing was added");
}

// The page reads its tag list again when the loop says observations changed. Adding and deleting through `act`
// change the tag list and send this notice. A refused batch and a batch that changes only items leave it alone.
#[tokio::test(start_paused = true)]
async fn an_architect_batch_tells_the_page_when_its_observations_change() {
    let cases = [
        (
            r#"{"why":"Keep it.","acts":[{"observe":"A slow greeting","text":"It takes a second.","tags":["speed"]}]}"#,
            false,
            true,
            true,
        ),
        (
            r#"{"why":"It was fixed.","acts":[{"observations":["O1"],"delete":true}]}"#,
            true,
            true,
            false,
        ),
        (
            r##"{"why":"Tidy.","acts":[{"observations":["O1"],"delete":true},{"hold":"#1","reason":"Wait."}]}"##,
            true,
            false,
            true,
        ),
        (
            r##"{"why":"A test is needed.","acts":[{"add":"Test the greeting","flow":"trial","under":["#1"]}]}"##,
            false,
            true,
            false,
        ),
    ];
    let mut told = Vec::new();
    for (batch, tagged_before, made, tagged_after) in cases {
        let mut trial = trial(script_asking(&act(batch)), None);
        let work = root(&mut trial);
        let observations = Observations::open(&trial.path).expect("the observations open");
        if tagged_before {
            let project = project_of(&trial, work);
            let existing = NewObservation {
                text: "It takes a second.".to_string(),
                title: Some("A slow greeting".to_string()),
                tags: vec!["speed".to_string()],
                project: project.clone(),
                reported_by: project,
                engine_work: None,
            };
            assert_eq!(observations.add(&existing, Time(0)).expect("kept"), 1);
        }
        let mut changes = trial.service.handle().changes();
        until_acted(&mut trial, work, 1).await;
        assert_eq!(made_of(&trial, work), [Some(made)], "{batch}");
        let tags = observations.tags().expect("the tag list");
        let names: Vec<&str> = tags.iter().map(|tag| tag.tag.as_str()).collect();
        let expected: &[&str] = if tagged_after { &["speed"] } else { &[] };
        assert_eq!(names, expected, "{batch}");
        let mut observed = false;
        while let Ok(changed) = changes.try_recv() {
            observed |= changed.observations;
        }
        told.push(observed);
    }
    assert_eq!(told, [true, true, false, false], "add, delete, refusal, item only");
}

/// The project of the work's item.
fn project_of(trial: &Trial, work: WorkNumber) -> String {
    (trial.service.driver().work(work))
        .and_then(|kept| kept.item.project.clone())
        .expect("the item has a project")
}

// A batch that closes a pull request is answered once the host said what came of it: the result says what the batch
// made, then that the pull request is closed, and the host was asked once, of the work's project, and closed it, with
// the act's comment said on it. Fails where the host is asked to close it twice, which the host would answer alike.
#[tokio::test(start_paused = true)]
async fn a_batch_that_closes_a_pull_request_is_answered_with_what_the_host_did() {
    let batch = concat!(
        r##"{"why": "The greeting is done another way.", "acts": "##,
        r##"[{"close_pull": 12, "comment": "The new greeting replaces it."}]}"##,
    );
    let host = Arc::new(HostAsked::closing(Ok(PullClosed::Closed)));
    let mut trial = trial_closing(script_asking(&act(batch)), host.clone());
    let work = root(&mut trial);
    let results = until_acted(&mut trial, work, 1).await;
    assert_eq!(results, ["Every act was made.\nPR12 is closed."]);
    let said = "The project's architect closed this pull request: The new greeting replaces it.";
    assert_eq!(host.closed(), [(12, said.to_string())]);
    assert_eq!(host.found_closed(), Vec::<u64>::new(), "the host was asked again");
    assert_eq!(host.asked_to_close(&project_of(&trial, work)), 1);
}

// The host's refusal to close is said in the result with the host's words, the batch being made: nothing says the pull
// request is closed. Fails where the refusal is dropped or said as a close.
#[tokio::test(start_paused = true)]
async fn a_close_the_host_refuses_is_said_with_why() {
    let batch = r##"{"why": "The greeting is done another way.", "acts": [{"close_pull": 12}]}"##;
    let refused = "GitHub refused: the App may not write pull requests";
    let host = Arc::new(HostAsked::closing(Err(refused.to_string())));
    let mut trial = trial_closing(script_asking(&act(batch)), host.clone());
    let work = root(&mut trial);
    let results = until_acted(&mut trial, work, 1).await;
    assert_eq!(
        results,
        [format!(
            "Every act was made.\nPR12 was not closed: the host said: {refused}"
        )]
    );
    assert_eq!(host.closed(), Vec::<(u64, String)>::new());
    assert_eq!(host.asked_to_close(&project_of(&trial, work)), 1);
}

// A stop after the host closed a batch's pull request and before the loop took what the host said keeps the batch and
// answers its call once: started again, the engine gives the call again, does not make its batch again, and asks the
// host again, which finds the pull request closed where the process before had closed it; the call is answered with
// that. The process before is stopped once the host's answer has come to its loop, so that the case is the same
// whatever order the runtime runs its tasks in. Fails where the item is added twice, the host is asked again by the
// process that closed it or more than once after the start, or the call is never answered.
#[tokio::test(start_paused = true)]
async fn a_close_cut_off_by_a_stop_is_made_once_and_the_call_answered_after_the_start() {
    let batch = concat!(
        r##"{"why": "The greeting is done another way.", "acts": ["##,
        r##"{"add": "Greet the user", "as": "a", "flow": "trial", "under": ["#1"]}, {"close_pull": 12}]}"##,
    );
    let host = Arc::new(HostAsked::closing(Ok(PullClosed::Closed)));
    let mut trial = trial_closing(script_asking(&act(batch)), host.clone());
    let work = root(&mut trial);
    let project = project_of(&trial, work);
    let before = works(&trial);
    // Taken until the host has said what came of the close, which is held back from the loop, as from a process that
    // stops before it takes it.
    let stale_callback = loop {
        if trial.owners_call(work).is_some() {
            trial.let_go_on(work);
            continue;
        }
        let message = (trial.next_message().await).expect("the host says what came of the close");
        if matches!(message, Message::PullsClosed { .. }) {
            break message;
        }
        trial.taken(message);
    };
    let said = "The project's architect closed this pull request: The greeting is done another way.";
    assert_eq!(host.closed(), [(12, said.to_string())]);
    assert_eq!(host.asked_to_close(&project), 1);
    let waiting = trial.service.driver().pull_closings().expect("the closes are read");
    assert_eq!(waiting.len(), 1, "the batch waits for the host as the process stops");
    trial.restart_and_lift();
    let results = until_acted(&mut trial, work, 1).await;
    let added = ItemNumber(before as u64 + 1);
    assert_eq!(
        results,
        [format!("Every act was made.\n`a` is {added}.\nPR12 is closed.")]
    );
    assert_eq!(works(&trial), before + 1, "the batch's item is added once");
    assert_eq!(
        host.closed(),
        [(12, said.to_string())],
        "the pull request is closed once"
    );
    assert_eq!(
        host.found_closed(),
        [12],
        "the host is asked once after the start, and finds it closed"
    );
    assert_eq!(host.asked_to_close(&project), 2);
    let results_before = trial.service.driver().work(work).unwrap().work.records.done.len();
    trial.taken(stale_callback);
    assert_eq!(
        trial.service.driver().work(work).unwrap().work.records.done.len(),
        results_before
    );
    assert_eq!(works(&trial), before + 1);
    assert!(
        trial
            .service
            .driver()
            .pull_closings()
            .expect("the closes are read")
            .is_empty(),
        "the batch waits once its call is answered"
    );
}

// In an ordinary work the sender comes from the run, and its own item is the
// only one it can address. The build's one round makes every call asked, and the
// loop stops once each has its result, given in the order they were asked.
async fn sent_by_a_line(inputs: &[&str]) -> (Trial, WorkNumber, Vec<String>) {
    let requests = (inputs.iter())
        .map(|input| format!("{{ tool = \"conversation\", input = '{input}' }}"))
        .collect::<Vec<_>>()
        .join(", ");
    let text = trial_script_text().replace(r#"{ tool = "ci", input = "the work's branch" }"#, &requests);
    assert!(text.contains(&requests));
    let script = Script::read(&text).expect("the build asks for messages");
    let forks = Forks {
        acting: Some(acting()),
        not_kept: ["conversation".to_owned()].into(),
        ..Forks::default()
    };
    let mut trial = Trial::opened_by(script, (None, None), Scripted::halts(), forks);
    let root = add_root(&mut trial);
    let (_, work) = trial.add("First item", &[]);
    let write = |text: &str| Act::Talk {
        to: work::talk::Who::Architect,
        after: 0,
        text: text.to_string(),
    };
    trial.act(root, write("A different item.")).expect("root message");
    trial.act(work, write("Guidance for this item.")).expect("item message");
    trial.let_on(work);
    loop {
        let calls = calls_of(&trial.work(work), "conversation");
        if calls.len() == inputs.len() && calls.iter().all(|(_, result)| result.is_some()) {
            let results = calls.into_iter().filter_map(|(_, result)| result).collect();
            return (trial, work, results);
        }
        if trial.owners_call(work).is_some() {
            trial.let_go_on(work);
        } else {
            assert!(trial.step().await.is_some(), "the build never received its results");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn an_item_line_sends_as_itself_and_a_restart_keeps_one_send_and_its_result() {
    use work::talk::Who;
    let (mut trial, work, results) = sent_by_a_line(&[r#"{"to":"owner","text":"A note from the build."}"#]).await;
    let result = &results[0];
    assert!(result.contains("message 2"), "{result}");
    for restart in [true, false] {
        let stored = trial.work(work);
        assert_eq!(stored.talked.len(), 2);
        let sent = &stored.talked[1];
        assert_eq!((&sent.who, &sent.to), (&Who::Line("engineer".into()), &Who::Owner));
        assert_eq!(
            sent.after, 0,
            "a message with nothing to answer claimed to answer the owner"
        );
        assert_eq!(sent.text, "A note from the build.");
        let call = calls_of(&stored, "conversation")[0].0;
        let actor = &stored.acted_for(sent.at).expect("a run made the request").by;
        let actor = serde_json::to_value(actor).expect("the recorded actor");
        assert_eq!(actor["Line"]["work"], work.0);
        assert_eq!(actor["Line"]["call"], call.0);
        assert_eq!(
            &*stored.results[&call].read().expect("the text is held"),
            result.as_str()
        );
        if restart {
            trial.restart();
        }
    }
}

// One round reads the talk and makes four requests a line may not make: of another item, as another sender, to its own
// line, and to the owner marked as asking for nothing, which only a message to a line can be. Each is refused alone,
// and none says anything of the other item.
#[tokio::test(start_paused = true)]
async fn a_work_line_can_read_its_items_talk_but_cannot_name_another_item_or_sender() {
    let (trial, work, results) = sent_by_a_line(&[
        r#"{"before":0}"#,
        r#"{"item":1,"before":0}"#,
        r#"{"from":"architect","to":"owner","text":"Forward this."}"#,
        r#"{"to":"engineer","text":"Wake myself."}"#,
        r#"{"to":"owner","text":"For your information.","fyi":true}"#,
    ])
    .await;
    let [page, refusals @ ..] = results.as_slice() else {
        panic!("every call has its result: {results:?}")
    };
    assert!(page.contains("Guidance for this item."), "{page}");
    assert!(page.contains("owner") && page.contains("architect"), "{page}");
    assert!(!page.contains("A different item."), "{page}");
    assert_eq!(refusals.len(), 4);
    assert!(refusals[3].contains("marked fyi"), "{}", refusals[3]);
    for refusal in refusals {
        assert!(refusal.contains("refused"), "{refusal}");
        assert!(!refusal.contains("A different item."), "{refusal}");
    }
    assert_eq!(trial.work(work).talked.len(), 1);
}

// The architect asks in an item's talk, takes the question back and reads the talk: the read says it was withdrawn
// and why. Fails where `conversation` gives the question alone.
#[tokio::test(start_paused = true)]
async fn the_conversation_says_a_withdrawn_question_with_its_reason() {
    let batch = concat!(
        r##"{"why": "The other answer settled it.", "acts": ["##,
        r##"{"ask_item": "#3", "choice": {"ask": "Which greeting?", "options": ["##,
        r##"{"does": "Say hello", "follows": "Short."}, "##,
        r##"{"does": "Say good morning", "follows": "Longer."}], "##,
        r##""recommends": 1, "why": "Short reads well."}}, "##,
        r##"{"withdraw_question": "#3", "message": 1, "reason": "Another answer settled it."}]}"##,
    );
    let read = r#"{ tool = "conversation", input = '{"item":3,"before":0}' }"#;
    let script = script_asking(&format!("{}, {read}", act(batch)));
    let forks = Forks {
        acting: Some(acting()),
        not_kept: ["conversation".to_owned()].into(),
        ..Forks::default()
    };
    let mut trial = Trial::opened_by(script, (None, None), Scripted::halts(), forks);
    let work = add_root(&mut trial);
    let (item, _) = trial.add("First item", &[]);
    assert_eq!(item, ItemNumber(3), "the requests name the item as #3");
    trial.let_on(work);
    let acted = until_acted(&mut trial, work, 1).await;
    assert_eq!(acted, ["Every act was made."]);
    let page = loop {
        if let Some((_, Some(result))) = calls_of(&trial.work(work), "conversation").first() {
            break result.clone();
        }
        assert!(trial.step().await.is_some(), "the read never had its result");
    };
    assert!(
        page.contains("Which greeting?\nWithdrawn: Another answer settled it."),
        "{page}"
    );
}

// The end of an item as merged outside the engine is made where the project's host says the pull request is merged,
// whatever the watch of main read, the item being one an earlier act of the batch adds; and is refused with the host's
// words where it does not, nothing of the batch being made. Fails where the call is answered before the host is asked,
// an added item is not asked about, or a refusal is taken as merged.
#[tokio::test(start_paused = true)]
async fn an_end_as_merged_outside_is_made_only_where_the_host_says_the_pull_request_is_merged() {
    let batch = |pull: u64| {
        format!(
            concat!(
                r##"{{"why": "It merged by hand.", "acts": [{{"add": "Greet the user", "as": "a", "flow": "trial", "##,
                r##""under": ["#1"]}}, {{"change": "a", "merged_outside": {}}}]}}"##,
            ),
            pull
        )
    };
    let text = |pull: u64| {
        format!(
            "{}\n[[merged]]\nproject = \"trial\"\nnumber = 559\n",
            script_text_asking(&act(&batch(pull)))
        )
    };
    for (pull, merged) in [(559, true), (561, false)] {
        let mut trial = trial(Script::read(&text(pull)).expect("the script reads"), None);
        let work = root(&mut trial);
        let results = until_acted(&mut trial, work, 1).await;
        let ended = (trial.service.driver().works()).any(|listed| listed.end == Some(decide::End::MergedOutside));
        assert_eq!(ended, merged, "PR{pull}: {results:?}");
        match merged {
            true => assert!(results[0].starts_with("Every act was made."), "{results:?}"),
            false => {
                let why = "PR561 is not taken as merged into your project's main: the host has no pull request 561.";
                assert!(results[0].contains(why), "{results:?}");
                assert_eq!(works(&trial), 1, "the item the batch adds was made");
            }
        }
    }
}

// The rule of one batch to a return holds while the first waits for the host: the second is kept behind it, and refused
// once the first is made. Reference: the refusal of a second batch, as the test of two batches above has it, and the
// plan's rule that the batch is made before the other calls of its return. Fails where the second asks or is made while
// the first waits, or is never answered.
#[tokio::test(start_paused = true)]
async fn a_second_batch_kept_behind_one_that_waits_for_the_host_is_refused_after_it_is_made() {
    let first = concat!(
        r##"{"why": "It merged by hand.", "acts": [{"add": "Greet the user", "as": "a", "flow": "trial", "##,
        r##""under": ["#1"]}, {"change": "a", "merged_outside": 559}]}"##,
    );
    let second = concat!(
        r##"{"why": "And the goodbye.", "acts": "##,
        r##"[{"add": "Say goodbye", "flow": "trial", "under": ["#1"]}]}"##,
    );
    let text = format!(
        "{}\n[[merged]]\nproject = \"trial\"\nnumber = 559\n",
        script_text_asking(&format!("{}, {}", act(first), act(second)))
    );
    let mut trial = trial(Script::read(&text).expect("the script reads"), None);
    let work = root(&mut trial);
    let before = works(&trial);
    let results = until_acted(&mut trial, work, 2).await;
    assert!(results[0].starts_with("Every act was made."), "{results:?}");
    assert_eq!(
        results[1],
        "Nothing was done: one return holds one batch of `act`, and this is a second. Put every act in one batch."
    );
    assert_eq!(works(&trial), before + 1, "only the first batch's item was added");
    assert_eq!(made_of(&trial, work), [Some(true), Some(false)]);
}

// Nothing is kept while the host is asked, so a process that stops then asks again after its start, makes the batch
// once, and works out the view the return asked beside it only after it. Reference: the plan's "keeps nothing before the
// answer, so a restart asks again", and decision effects-known-as-done. Fails where the call is never answered after the
// start, the item is added twice or not at all, or the view does not see it.
#[tokio::test(start_paused = true)]
async fn a_batch_whose_host_was_asked_as_the_process_stopped_is_asked_again_and_made_once() {
    let views = Arc::new(Counting::default());
    let batch = concat!(
        r##"{"why": "It merged by hand.", "acts": [{"add": "Greet the user", "as": "a", "flow": "trial", "##,
        r##""under": ["#1"]}, {"change": "a", "merged_outside": 559}]}"##,
    );
    let look = "{ tool = \"look\", input = '[{\"items\": 0}]' }";
    let text = format!(
        "{}\n[[merged]]\nproject = \"trial\"\nnumber = 559\n",
        script_text_asking(&format!("{look}, {}", act(batch)))
    );
    let mut trial = trial(Script::read(&text).expect("the script reads"), Some(views.clone()));
    let work = root(&mut trial);
    let before = works(&trial);
    loop {
        if trial.owners_call(work).is_some() {
            trial.let_go_on(work);
            continue;
        }
        let message = (trial.next_message().await).expect("the host says whether the pull request merged");
        // The answer is never taken: the process stops first.
        if matches!(message, Message::PullsAsked { .. }) {
            break;
        }
        trial.taken(message);
    }
    assert_eq!(works(&trial), before, "the batch was made before the host was heard");
    trial.restart_and_lift();
    let results = until_acted(&mut trial, work, 1).await;
    let added = ItemNumber(before as u64 + 1);
    assert_eq!(results, [format!("Every act was made.\n`a` is {added}.")]);
    while views.held.lock().expect("the counts").is_empty() {
        trial.step().await.expect("the view is asked for");
    }
    assert_eq!(works(&trial), before + 1);
    assert_eq!(*views.held.lock().expect("the counts"), [before + 1]);
}

struct NoticeOffer {
    work: WorkNumber,
    cell: decide::CellId,
    number: usize,
    kind: flow::Kind,
    notice: Option<(u64, String)>,
}

/// Records the notice offered at dispatch, then lets the scripted carrier answer the round.
struct NoticeRounds {
    scripted: Arc<Scripted>,
    offers: Mutex<Vec<NoticeOffer>>,
}

impl Rounds for NoticeRounds {
    fn give(&self, round: service::Round, reply: service::RoundReply) {
        self.offers.lock().unwrap().push(NoticeOffer {
            work: round.work,
            cell: round.cell.id.clone(),
            number: round.number,
            kind: round.cell.kind,
            notice: round.project_notice.clone(),
        });
        self.scripted.give(round, reply);
    }

    fn stop(&self, round: service::Round, reply: service::RoundReply) {
        self.scripted.stop(round, reply);
    }

    fn release(&self, release: service::Release, reply: service::ReleaseReply) {
        self.scripted.release(release, reply);
    }
}

async fn take_notice_event(service: &mut service::Service, inbox: &mut service::Inbox, waiting_for: &str) {
    let message = tokio::time::timeout(std::time::Duration::from_secs(120), inbox.recv())
        .await
        .unwrap_or_else(|_| panic!("no event while waiting for {waiting_for}"))
        .expect("the loop's channel is open");
    service.take(message).expect("the loop takes the event");
}

#[tokio::test(start_paused = true)]
async fn a_published_notice_is_read_at_dispatch_and_does_not_open_work() {
    let publish = act(r#"{"why":"Conserve CI.","acts":[{"publish_notice":"Batch checks."}]}"#);
    let script = Script::read(&format!(
        "{}\n{}",
        script_text_asking(&publish),
        r#"
[[flows.engineer.rounds]]
cell = "R0"
took = {ms = 30000}
hands_in = [{block = "tree_entries", content = "principle lean-agent-input"}]
[[flows.engineer.rounds]]
cell = "R1"
took = {ms = 60000}
[[flows.study.rounds]]
cell = "R0"
took = {ms = 30000}
hands_in = [{block = "tree_entries", content = "principle lean-agent-input"}]
[[flows.study.rounds]]
cell = "R1"
took = {ms = 60000}
"#,
    ))
    .unwrap();
    let scripted = Arc::new(Scripted::new(script));
    let rounds = Arc::new(NoticeRounds {
        scripted: scripted.clone(),
        offers: Mutex::new(Vec::new()),
    });
    let carriers = service::Carriers {
        agents: rounds.clone(),
        acts: rounds.clone(),
        tools: scripted.clone(),
        outside: scripted.clone(),
        host: Some(scripted),
        slots: [("trial".to_string(), super::SLOTS), ("other".to_string(), super::SLOTS)].into(),
        engine_project: Scripted::ENGINE_PROJECT.to_string(),
        children: None,
        root_level: None,
        run_pages: Default::default(),
        tokens: Arc::new(service::KeptTokens::new()),
        account_programs: service::Swap::new(Vec::new()),
        halts: Scripted::halts(),
        fork_tool: None,
        conversation_tool: None,
        item_text_tool: None,
        views: None,
        acting: Some(acting()),
    };
    let flows = super::notice_flows()
        .into_iter()
        .chain([super::keeper_flow(), repo_flows::home()])
        .collect();
    let (mut service, mut inbox) = service::Service::open(
        Box::new(store::Store::in_memory().unwrap()),
        flows,
        carriers,
        Arc::new(service::TokioClock::new(super::START)),
        driver::Launch::new("test", &["claude"]),
    )
    .expect("the loop opens");
    let (root, architect) = super::add_placed(
        &mut service,
        NewItem {
            flow: KEEPER.to_string(),
            root: true,
            ..new_item("Keep the project", &[])
        },
    );
    let let_on = |service: &mut service::Service, work| {
        let (acted, taken) = super::let_on(service, work);
        taken.expect("the loop takes the owner's request");
        acted.expect("the work is let on");
    };
    let with_flow = |title: &str, flow: &str, project: &str, root: ItemNumber| NewItem {
        project: project.into(),
        under: vec![root],
        flow: flow.into(),
        writes: vec![driver::FirstWrite {
            block: "background".into(),
            content: "Check the plan.".into(),
            value: None,
        }],
        ..new_item(title, &[])
    };
    let (_, engineer) = super::add_placed(&mut service, with_flow("Existing engineer", "engineer", "trial", root));
    let (_, study) = super::add_placed(&mut service, with_flow("Existing study", "study", "trial", root));
    let (_, later_engineer) = super::add_placed(&mut service, with_flow("Later engineer", "engineer", "trial", root));
    let is_offer = |offer: &NoticeOffer, work, cell, number| {
        offer.work == work && offer.cell.as_str() == cell && offer.number == number
    };
    let offered = |work, cell, number| {
        rounds
            .offers
            .lock()
            .unwrap()
            .iter()
            .any(|offer| is_offer(offer, work, cell, number))
    };
    for work in [engineer, study] {
        let_on(&mut service, work);
    }
    while ![engineer, study].into_iter().all(|work| offered(work, "R0", 1)) {
        take_notice_event(&mut service, &mut inbox, "both existing works to begin").await;
    }
    assert!(rounds.offers.lock().unwrap().iter().all(|offer| offer.notice.is_none()));
    let_on(&mut service, architect);
    while service.driver().project_notice("trial").unwrap().is_none() {
        take_notice_event(&mut service, &mut inbox, "the architect to publish the notice").await;
    }
    assert!(
        service
            .driver()
            .work(later_engineer)
            .unwrap()
            .work
            .records
            .started
            .is_empty()
    );

    let (_, later_study) = super::add_placed(&mut service, with_flow("Later study", "study", "trial", root));
    let (other_root, _) = super::add_placed(
        &mut service,
        NewItem {
            project: "other".into(),
            ..home()
        },
    );
    let (_, foreign) = super::add_placed(
        &mut service,
        with_flow("Another project's study", "study", "other", other_root),
    );
    for work in [later_engineer, later_study, foreign] {
        let_on(&mut service, work);
    }
    let recipients = [
        (engineer, "R1"),
        (study, "R1"),
        (later_engineer, "R0"),
        (later_study, "R0"),
    ];
    // The root's review follows its build, which publishes the notice before producing code.
    let controls = [(architect, "review", 1), (later_study, "S1", 1), (foreign, "R0", 1)];
    let expected: Vec<_> = recipients
        .iter()
        .map(|&(work, cell)| (work, cell, 1))
        .chain(controls)
        .collect();
    while let Some(&(work, cell, number)) = expected
        .iter()
        .find(|&&(work, cell, number)| !offered(work, cell, number))
    {
        let waiting_for = format!("work {} to offer {cell} round {number}", work.0);
        take_notice_event(&mut service, &mut inbox, &waiting_for).await;
    }
    let offers = rounds.offers.lock().unwrap();
    for (work, cell) in recipients {
        let offer = offers.iter().find(|offer| is_offer(offer, work, cell, 1)).unwrap();
        assert_eq!(
            offer.notice,
            Some((1, "Batch checks.".into())),
            "work {} at {cell}",
            work.0
        );
    }
    for (work, cell, number) in controls {
        let offer = offers.iter().find(|offer| is_offer(offer, work, cell, number)).unwrap();
        if cell == "S1" {
            assert_eq!(offer.kind, flow::Kind::Engine);
        } else {
            assert_eq!(offer.kind, flow::Kind::Agent);
        }
        assert_eq!(offer.notice, None, "work {} at {cell}", work.0);
    }
}
