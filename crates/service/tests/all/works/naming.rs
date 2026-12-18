//! A round given entries new to its cell of a datum whose entries each name an item (`names_item`), as the owner's
//! words in the talks of a project's items do, is given each item whole after the entry: the loop works it out through
//! what works out the views of `look` (`service::Views`), as it hands the round out, since only the loop holds the
//! driver; and the carrier puts it after the entry in the round's message (crate `context`, `with_items`). The views
//! here are the test's, which say what they were asked and what the driver held of the item as they were asked; the
//! page's are tested with the page's code (crate `web`, `routes::look`).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use decide::{BlockId, Seq};
use driver::NewItem;
use driver::entries::TALKS;
use engine::{Came, Event};
use flow::{Compiled, Has, Source};
use service::{
    Act, Carriers, Clock, HostRead, Inbox, Message, Round, RoundReply, Rounds, Scripted, Service, TokioClock, Views,
};
use store::{ItemNumber, Store, WorkNumber};
use work::talk::Who;
use work::{Spent, Time};

use crate::works::{START, act_on, add_to, new_item, slots, trial_flow};

/// The flow of a project's architect, as far as these tests need it: its items stand at a root, and its one cell, an
/// agent's, watches the owner's words in the talks of the project's items, defined by the repository's file beside the
/// flows, whose entries each name an item, and takes them as their latest twenty entries.
fn keeper() -> Compiled {
    keeper_taking("{ latest_entries = 20 }")
}

/// [`keeper`], its cell taking the owner's words in this kind, as its file writes it.
fn keeper_taking(kind: &str) -> Compiled {
    let flow = r#"
        name = "keeper"
        root = true
        order = ["keep"]
        data = ["talks"]
        [limits]
        runs = 3
        returns = 2
        calls = 3
        leaves = 3
    "#;
    let parts = [
        ("lines/main.toml", ""),
        ("blocks/kept.toml", "shown = true\n"),
        (
            "../data/talks.toml",
            include_str!("../../../../../flow/data/talks.toml"),
        ),
    ];
    let keep = format!(
        r#"
        title = "Keep the items"
        kind = "agent"
        effort = "high"
        line = "main"
        task = "Keep the items."
        watches = ["talks"]
        outputs = ["kept"]

        [kinds]
        talks = {kind}
    "#
    );
    let source = Source {
        flow: flow.to_string(),
        cells: test_support::texts(&[("keep", keep.as_str())]),
        files: test_support::texts(&parts),
    };
    let has = Has {
        sources: [TALKS.to_string()].into(),
        texts: driver::texts(),
        ..Default::default()
    };
    flow::compile(&source, &has).expect("the flow of the architect compiles")
}

/// Rounds that keep each round they are given, with its reply, and end none until the test ends it.
#[derive(Default)]
struct Kept {
    given: Mutex<Vec<(Round, RoundReply)>>,
}

impl Kept {
    /// The round given last for the work, taken out with its reply.
    fn take(&self, work: WorkNumber) -> (Round, RoundReply) {
        let mut given = self.given.lock().expect("the rounds given");
        let at = (given.iter())
            .rposition(|(round, _)| round.work == work)
            .unwrap_or_else(|| panic!("no round of {work} is given"));
        given.remove(at)
    }

    /// How many rounds are given and not yet taken out.
    fn count(&self) -> usize {
        self.given.lock().expect("the rounds given").len()
    }
}

impl Rounds for Kept {
    fn give(&self, round: Round, reply: RoundReply) {
        self.given.lock().expect("the rounds given").push((round, reply));
    }

    fn stop(&self, _: Round, reply: RoundReply) {
        reply.ended(Came::hands_in(Vec::new()), Spent::NOTHING);
    }
}

/// An item as the views were asked it: the work that asked, its project, the time, the item, and how many messages
/// the item's talk held in the driver as they were asked.
type Asked = (WorkNumber, Option<String>, Time, ItemNumber, u64);

/// The owner's message `n` to the architect as a round is given it, whole: its title, the header that says what to do
/// with a message the architect has not answered, and its words; then the item's view, where the round is given it
/// there, since an entry and the view of its item share a place in the round even where the view goes with another
/// entry.
fn from_owner(n: u64, text: &str, view: Option<String>) -> String {
    let owner_message = format!(
        "Message {n}, from owner to architect. Reply now with `talk` in `act`. If it asks for work, do \
         it, then report the result.\n\n{text}"
    );
    match view {
        Some(view) => format!("{owner_message}\n\n{view}"),
        None => owner_message,
    }
}

/// Views that give an item as a text that says what they were asked and what the driver held, and keep it.
#[derive(Default)]
struct Shown {
    asked: Mutex<Vec<Asked>>,
}

/// What [`Shown`] gives of an item it was asked.
fn shown((work, project, now, item, said): &Asked) -> String {
    format!(
        "{item} for {work} of {project:?} at {}, its talk at message {said}.",
        now.0
    )
}

impl Views for Shown {
    fn reads_host(&self, _: &str) -> bool {
        false
    }

    fn look(
        &self,
        _: &driver::Driver,
        _: Time,
        asking: (WorkNumber, Option<&str>),
        _: &str,
        _: Option<&HostRead>,
    ) -> String {
        panic!("{} calls no tool", asking.0)
    }

    fn item(&self, driver: &driver::Driver, now: Time, asking: (WorkNumber, Option<&str>), item: ItemNumber) -> String {
        let said = (driver.works().find(|kept| kept.item.number == item)).map(|kept| work::talk::latest(kept.work));
        let asked = (
            asking.0,
            asking.1.map(str::to_string),
            now,
            item,
            said.expect("the item is held"),
        );
        let text = shown(&asked);
        self.asked.lock().expect("the items asked").push(asked);
        text
    }
}

/// A loop over a new store with the flow of the architect and the trial flow, whose rounds are kept, and whose views
/// are [`Shown`].
struct Opened {
    _dir: tempfile::TempDir,
    service: Service,
    inbox: Inbox,
    clock: Arc<TokioClock>,
    rounds: Arc<Kept>,
    views: Arc<Shown>,
}

fn opened() -> Opened {
    opened_with(keeper())
}

/// [`opened`], with this flow of the architect.
fn opened_with(keeper: Compiled) -> Opened {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let (rounds, views) = (Arc::new(Kept::default()), Arc::new(Shown::default()));
    let carriers = Carriers {
        agents: rounds.clone(),
        acts: rounds.clone(),
        tools: Arc::new(Scripted::new(Default::default())),
        outside: Arc::new(Scripted::new(Default::default())),
        host: None,
        slots: slots(),
        engine_project: Scripted::ENGINE_PROJECT.to_string(),
        children: None,
        root_level: None,
        tokens: Arc::new(service::KeptTokens::new()),
        account_programs: Vec::new(),
        halts: Scripted::halts(),
        tests_tool: None,
        fork_tool: None,
        conversation_tool: None,
        views: Some(views.clone()),
        acting: None,
    };
    let clock = Arc::new(TokioClock::new(START));
    let (service, inbox) = Service::open(
        Box::new(store),
        vec![keeper, trial_flow()],
        carriers,
        clock.clone(),
        driver::Launch::new("test", &["claude"]),
    )
    .unwrap();
    Opened {
        _dir: dir,
        service,
        inbox,
        clock,
        rounds,
        views,
    }
}

/// The owner says this in the work's item's talk, having read it to the message numbered `after`.
fn says(service: &mut Service, work: WorkNumber, after: u64, text: &str) {
    let act = Act::Talk {
        to: Who::Architect,
        after,
        text: text.to_string(),
    };
    let (acted, taken) = act_on(service, work, act);
    assert!(acted.is_ok() && taken.is_ok(), "the owner's words are taken");
}

/// The owner lets the work on.
fn lets_on(service: &mut Service, work: WorkNumber) {
    let (acted, taken) = act_on(service, work, Act::Resume { why: None });
    assert!(acted.is_ok() && taken.is_ok(), "the work is let on");
}

/// The places of the versions of the owner's words in the talks that the work holds, in order.
fn entries(service: &Service, work: WorkNumber) -> Vec<Seq> {
    let kept = service.driver().work(work).expect("the work is held");
    let versions = decide::versions(&kept.work.records);
    (versions.get(&BlockId::from(TALKS)).into_iter().flatten())
        .map(|v| v.at)
        .collect()
}

// Reads: the owner speaks twice in an item's talk and once in the root's while the architect's work is paused; let on,
// its round is given each item whole after the latest entry that names it, as the views gave it to the architect's
// work and its project at the moment the round was handed out, with the item's talk as the driver held it then; the
// item two entries name is given once. Once the round dealt with them, the owner speaks again, and the next round is
// given the item after the new entry alone, worked out anew. A round of a cell given no such datum is given no item.
// Fails where an item is given twice, at an entry that is not the latest naming it, as it stood before the round was
// handed out, or again with an entry the cell has dealt with.
#[tokio::test(start_paused = true)]
async fn a_round_given_new_entries_that_name_items_is_given_each_item_once_as_it_stands_as_the_round_is_handed_out() {
    let mut opened = opened();
    let service = &mut opened.service;
    let root = NewItem {
        title: "Keep the items".to_string(),
        level: Some("1".to_string()),
        default_level: "1".to_string(),
        project: "trial".to_string(),
        flow: "keeper".to_string(),
        root: true,
        ..NewItem::default()
    };
    let (root, keeping) = add_to(service, root);
    let (item, greeting) = add_to(
        service,
        NewItem {
            under: vec![root],
            ..new_item("Greet the user", &[])
        },
    );
    says(service, greeting, 0, "Is this the right order?");
    says(service, greeting, 1, "And the title?");
    says(service, keeping, 0, "What comes first?");
    assert_eq!(opened.rounds.count(), 0, "the architect's work is paused");
    tokio::time::advance(Duration::from_secs(60)).await;
    let handed = opened.clock.now().expect("the clock reads");
    lets_on(service, keeping);
    let (round, reply) = opened.rounds.take(keeping);
    let talks = entries(service, keeping);
    assert_eq!(talks.len(), 3, "an entry for each message");
    let project = Some("trial".to_string());
    let expected = BTreeMap::from([
        (
            (BlockId::from(TALKS), talks[0]),
            from_owner(1, "Is this the right order?", None),
        ),
        (
            (BlockId::from(TALKS), talks[1]),
            from_owner(
                2,
                "And the title?",
                Some(shown(&(keeping, project.clone(), handed, item, 2))),
            ),
        ),
        (
            (BlockId::from(TALKS), talks[2]),
            from_owner(
                1,
                "What comes first?",
                Some(shown(&(keeping, project.clone(), handed, root, 1))),
            ),
        ),
    ]);
    assert_eq!(round.named_items, expected);
    assert_eq!(
        opened.views.asked.lock().unwrap().len(),
        2,
        "each item is worked out once"
    );

    // The round deals with every entry it was given; the loop takes what came before its end, and then its end.
    reply.ended(Came::hands_in(Vec::new()), Spent::NOTHING);
    loop {
        let message = opened.inbox.recv().await.expect("the round's end");
        let ended = matches!(
            &message,
            Message::Happened { work, event: Event::Returned { .. } } if *work == keeping
        );
        service.take(message).expect("the loop takes it");
        if ended {
            break;
        }
    }
    tokio::time::advance(Duration::from_secs(60)).await;
    says(service, greeting, 2, "Keep it short.");
    let again = opened.clock.now().expect("the clock reads");
    let (round, _reply) = opened.rounds.take(keeping);
    let talks = entries(service, keeping);
    let expected = BTreeMap::from([(
        (BlockId::from(TALKS), talks[3]),
        from_owner(3, "Keep it short.", Some(shown(&(keeping, project, again, item, 3)))),
    )]);
    assert_eq!(round.named_items, expected);

    lets_on(service, greeting);
    let (round, _reply) = opened.rounds.take(greeting);
    assert!(round.named_items.is_empty(), "{:?}", round.named_items);
}

// An item's view is sent once, after its latest entry. Even when the latest entry is an ordinary message, each answer
// carries its own original question and chosen consequences in the round. A repeated click queues no second answer.
#[tokio::test(start_paused = true)]
async fn a_round_gets_each_exact_item_choice_beside_a_single_current_view_of_the_item() {
    let mut opened = opened();
    let service = &mut opened.service;
    let (root, keeping) = add_to(
        service,
        NewItem {
            title: "Keep the items".to_string(),
            level: Some("1".to_string()),
            default_level: "1".to_string(),
            project: "trial".to_string(),
            flow: "keeper".to_string(),
            root: true,
            ..NewItem::default()
        },
    );
    let (item, study) = add_to(
        service,
        NewItem {
            under: vec![root],
            ..new_item("Study one of the cases", &[])
        },
    );
    let (marked, taken) = act_on(
        service,
        study,
        Act::Pause {
            why: Some("Choose what the study covers.".to_string()),
            waits_for: Vec::new(),
            waits_on_owner: true,
        },
    );
    assert!(marked.is_ok() && taken.is_ok());
    let mark = decide::owner_hold(&service.driver().work(study).unwrap().work.records)
        .unwrap()
        .at;
    for (position, ask) in ["Which case comes first?", "Which result goes into the report?"]
        .into_iter()
        .enumerate()
    {
        let question = work::talk::ItemQuestion {
            version: 1,
            ask: ask.to_string(),
            options: vec![
                work::Way {
                    does: "Use the first".to_string(),
                    follows: "It can go ahead now.".to_string(),
                }
                .into(),
                work::Way {
                    does: "Use both".to_string(),
                    follows: "Compare both results before proceeding.".to_string(),
                }
                .into(),
            ],
            recommends: 1,
            why: "The first is ready.".to_string(),
            pause: None,
        };
        service
            .take(Message::Happened {
                work: study,
                event: if position == 0 {
                    Event::AskedAtPause {
                        question,
                        replaces: Some(mark),
                        by: work::Actor::Owner,
                    }
                } else {
                    Event::AskedInTalk { question }
                },
            })
            .unwrap();
    }
    for after in 2..14 {
        service
            .take(Message::Happened {
                work: study,
                event: Event::Talked {
                    who: Who::Architect,
                    to: Who::Owner,
                    after,
                    text: format!("A later message after {after}."),
                },
            })
            .unwrap();
    }
    for (message, option) in [(1, 2), (2, 1), (1, 2)] {
        let (acted, taken) = act_on(
            service,
            study,
            Act::AnswerItemQuestion {
                message,
                version: 1,
                option,
            },
        );
        assert!(acted.is_ok() && taken.is_ok(), "{acted:?} {taken:?}");
    }
    says(service, study, 14, "One more thing.");
    let talks = entries(service, keeping);
    assert_eq!(talks.len(), 3, "two answers and one ordinary message");
    let handed = opened.clock.now().unwrap();
    lets_on(service, keeping);
    let (round, _reply) = opened.rounds.take(keeping);
    let key = |index: usize| (BlockId::from(TALKS), talks[index]);
    assert_eq!(
        round.named_items,
        BTreeMap::from([
            (key(0), "Question: Which case comes first?\nThe owner chose: Use both\nWhat follows from this choice: Compare both results before proceeding.".to_string()),
            (key(1), "Question: Which result goes into the report?\nThe owner chose: Use the first\nWhat follows from this choice: It can go ahead now.".to_string()),
            (
                key(2),
                from_owner(
                    15,
                    "One more thing.",
                    Some(shown(&(keeping, Some("trial".to_string()), handed, item, 15)))
                )
            ),
        ])
    );
    let kept = service.driver().work(study).unwrap();
    assert!(decide::paused(&kept.work.records));
    assert!(kept.work.records.started.is_empty());
    assert_eq!(decide::owner_hold(&kept.work.records).unwrap().at, mark);
}

#[tokio::test(start_paused = true)]
async fn a_start_answer_tells_the_architect_the_effect_that_was_kept() {
    let mut opened = opened();
    let service = &mut opened.service;
    let (root, keeping) = add_to(
        service,
        NewItem {
            title: "Keep the items".to_string(),
            level: Some("1".to_string()),
            default_level: "1".to_string(),
            flow: "keeper".to_string(),
            project: "trial".to_string(),
            root: true,
            ..NewItem::default()
        },
    );
    let (_, work) = add_to(
        service,
        NewItem {
            under: vec![root],
            ..new_item("Greet the user", &[])
        },
    );
    let question = serde_json::from_value(serde_json::json!({
        "version": 1,
        "ask": "Should work start?",
        "options": [
            { "does": "Start", "follows": "Begin preparing the greeting.", "action": "resume" },
            { "does": "Keep paused", "follows": "Wait for the owner to release it.", "action": "keep_paused" }
        ],
        "recommends": 2,
        "why": "The owner still has to review the greeting."
    }))
    .unwrap();
    service
        .take(Message::Happened {
            work,
            event: Event::AskedAtPause {
                question,
                replaces: None,
                by: work::Actor::Owner,
            },
        })
        .unwrap();
    let (acted, taken) = act_on(
        service,
        work,
        Act::AnswerItemQuestion {
            message: 1,
            version: 1,
            option: 2,
        },
    );
    assert!(acted.is_ok() && taken.is_ok(), "{acted:?} {taken:?}");
    assert!(decide::paused(&service.driver().work(work).unwrap().work.records));
    lets_on(service, keeping);
    let (round, _reply) = opened.rounds.take(keeping);
    assert_eq!(round.named_items.len(), 1, "{:?}", round.named_items);
    let material = round.named_items.values().next().unwrap();
    assert!(material.starts_with(
        "Question: Should work start?\nThe owner chose: Keep paused\nWhat follows from this choice: Wait for the owner to release it.\nThe work stayed paused.\n"
    ), "{material}");
}

// Reads: the owner speaks once in the talks of three items and of the root while the architect's work is paused, and
// its cell takes the owner's words as a queue of three; let on, its first round is given the three earliest entries,
// each with its item, and not the root, whose entry is the fourth. Once the round dealt with them, the next is given
// the fourth with the root, though nothing new was said. Fails where the first round is given the latest three, or
// four items, or where the fourth waits for something new to be said.
#[tokio::test(start_paused = true)]
async fn a_round_given_new_entries_as_a_queue_is_given_the_items_of_the_earliest_and_the_next_round_the_rest() {
    let mut opened = opened_with(keeper_taking("{ new_entries = 3 }"));
    let service = &mut opened.service;
    let root = NewItem {
        title: "Keep the items".to_string(),
        level: Some("1".to_string()),
        default_level: "1".to_string(),
        project: "trial".to_string(),
        flow: "keeper".to_string(),
        root: true,
        ..NewItem::default()
    };
    let (root, keeping) = add_to(service, root);
    let mut items = Vec::new();
    for title in ["Greet the user", "Say goodbye", "Ask the name"] {
        let (item, work) = add_to(
            service,
            NewItem {
                under: vec![root],
                ..new_item(title, &[])
            },
        );
        says(service, work, 0, "Is this the right order?");
        items.push(item);
    }
    says(service, keeping, 0, "What comes first?");
    tokio::time::advance(Duration::from_secs(60)).await;
    let handed = opened.clock.now().expect("the clock reads");
    lets_on(service, keeping);
    let (round, reply) = opened.rounds.take(keeping);
    let talks = entries(service, keeping);
    assert_eq!(talks.len(), 4, "an entry for each message");
    let project = Some("trial".to_string());
    let expected: BTreeMap<(BlockId, Seq), String> = (0..3)
        .map(|n| {
            let given = shown(&(keeping, project.clone(), handed, items[n], 1));
            (
                (BlockId::from(TALKS), talks[n]),
                from_owner(1, "Is this the right order?", Some(given)),
            )
        })
        .collect();
    assert_eq!(round.named_items, expected);

    // The round deals with every entry it was given; the loop takes what came before its end, and then its end.
    reply.ended(Came::hands_in(Vec::new()), Spent::NOTHING);
    loop {
        let message = opened.inbox.recv().await.expect("the round's end");
        let ended = matches!(
            &message,
            Message::Happened { work, event: Event::Returned { .. } } if *work == keeping
        );
        service.take(message).expect("the loop takes it");
        if ended {
            break;
        }
    }
    let again = opened.clock.now().expect("the clock reads");
    let (round, _reply) = opened.rounds.take(keeping);
    let expected = BTreeMap::from([(
        (BlockId::from(TALKS), talks[3]),
        from_owner(1, "What comes first?", Some(shown(&(keeping, project, again, root, 1)))),
    )]);
    assert_eq!(round.named_items, expected);
}

#[tokio::test(start_paused = true)]
async fn an_architect_gets_the_exact_three_owner_messages_of_one_item_even_when_none_is_on_the_latest_page() {
    let mut opened = opened_with(keeper_taking("{ new_entries = 3 }"));
    let service = &mut opened.service;
    let (root, keeping) = add_to(
        service,
        NewItem {
            title: "Keep the items".to_string(),
            level: Some("1".to_string()),
            default_level: "1".to_string(),
            project: "trial".to_string(),
            flow: "keeper".to_string(),
            root: true,
            ..NewItem::default()
        },
    );
    let (_, work) = add_to(
        service,
        NewItem {
            under: vec![root],
            ..new_item("Verify the premises", &[])
        },
    );
    for n in 1..=15 {
        says(service, work, n - 1, &format!("Check premise [{n}]."));
    }
    lets_on(service, keeping);
    let (round, _reply) = opened.rounds.take(keeping);
    let notices = entries(service, keeping);
    assert_eq!(round.named_items.len(), 3);
    for (i, at) in notices.iter().take(3).enumerate() {
        let given = &round.named_items[&(BlockId::from(TALKS), *at)];
        assert!(given.contains(&format!("Check premise [{}].", i + 1)), "{given}");
        assert_eq!(given.matches("Check premise").count(), 1, "{given}");
    }
    assert_eq!(opened.views.asked.lock().unwrap().len(), 1);
}
