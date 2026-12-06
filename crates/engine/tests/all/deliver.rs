//! The deliver flow as the repository defines it (`flow/deliver`), through `handle` only: the flow of a deliverable
//! item, which has nothing to do of its own and is made of the items it depends on. Its one cell is an act of the
//! engine's own, held by a precondition until the outside writes that those items have all merged; it then runs once,
//! and the work has ended as merged. What the engine keeps for any flow is held by the tests of its loop
//! (`engine_loop`); these hold what the deliver flow adds: the act starts only on the value its precondition looks for
//! (decision conditions-and-preconditions), what people write of the item runs nothing, and the act finishes one run.

use std::path::Path;

use decide::{BlockId, Decision, End, Maker, Outsider, Pauser, Waited, decide};
use engine::{Came, Effect, Event, Given, Handed, Spent, Time, Work, handle};
use flow::{CardEntry, Compiled, Has, Kind, compile, read};

/// The deliver flow as the repository defines it, compiled against what the engine has for it.
fn deliver() -> Compiled {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow/deliver");
    let source = read(&dir).expect("the deliver flow is read");
    let has = Has {
        sources: ["dependencies".to_string()].into(),
        acts: ["deliver".to_string()].into(),
        ..Default::default()
    };
    compile(&source, &has).expect("the deliver flow compiles")
}

/// The block the outside writes: whether the items the work's item is made of have merged.
fn dependencies(flow: &Compiled) -> BlockId {
    let (block, _) = (flow.blocks.iter())
        .find(|(_, b)| b.writers.outside.as_deref() == Some("dependencies"))
        .expect("the flow has a dependencies block");
    block.clone()
}

/// The value the cell's precondition looks for in the dependencies block.
fn wanted(flow: &Compiled) -> String {
    match &flow.flow.cells()[0].requires[..] {
        [decide::Condition::Is { value, .. }] => value.clone(),
        other => panic!("the cell waits on the value of the dependencies block alone, not {other:?}"),
    }
}

fn wrote(block: &BlockId, by: Outsider, value: Option<&str>) -> Event {
    Event::Wrote {
        block: block.clone(),
        by,
        content: format!("{block} by {by:?}"),
        matters: true,
        value: value.map(str::to_string),
    }
}

/// What the cell hands in: each of its outputs, as an act of the engine's writes them.
fn delivered(flow: &Compiled) -> Vec<Handed> {
    (flow.flow.cells()[0].outputs.iter())
        .map(|block| Handed {
            block: block.clone(),
            content: format!("{block}, as the act wrote it"),
            matters: true,
            value: None,
        })
        .collect()
}

#[test]
fn the_deliver_flow_is_one_act_of_the_engines_held_until_the_items_it_is_made_of_have_merged() {
    let flow = deliver();
    assert_eq!(flow.name, "deliver");
    let [cell] = flow.flow.cells() else {
        panic!("the deliver flow has more than its one cell: {:?}", flow.flow.cells());
    };
    assert_eq!(cell.id.as_str(), "V1");
    assert_eq!(cell.applies, [], "the last cell has no condition");
    let spec = &flow.cells[0];
    assert_eq!((spec.title.as_str(), spec.kind), ("Deliver", Kind::Engine));
    assert_eq!(spec.act.as_deref(), Some("deliver"));
    // It waits until the dependencies block says the items have merged.
    assert_eq!(
        cell.requires,
        [decide::Condition::Is {
            block: dependencies(&flow),
            value: "merged".to_string(),
        }]
    );
    assert_eq!(cell.outputs, ["delivered".into()]);
    assert!(
        flow.blocks[&BlockId::from("delivered")].readers.shown,
        "the owner reads what was delivered"
    );
    // The cell is run by what the items it is made of say, each merge of one a new version; what the item is to
    // deliver people write and the owner reads, and no cell does, so that an edit of it runs nothing.
    assert_eq!(cell.runs_on, vec![dependencies(&flow)]);
    let background = &flow.blocks[&BlockId::from("background")];
    assert!(background.writers.people && background.readers.shown);
    assert_eq!(background.values, None);
    assert_eq!(background.readers.cells, vec![]);
}

#[test]
fn a_work_waits_at_its_cell_until_its_items_have_merged_then_runs_it_once_and_has_ended() {
    let flow = deliver();
    let deps = dependencies(&flow);
    let mut work = Work::default();
    let mut at = 1_800_000_000_000;
    let mut take = |work: &mut Work, event| {
        at += 1000;
        handle(&flow, work, Time(at).into(), event).expect("the event is taken")
    };
    assert_eq!(
        take(&mut work, wrote(&deps, Outsider::Outside, Some("waiting"))),
        vec![]
    );
    let waits = Decision::Wait {
        at: "V1".into(),
        on: vec![Waited::Precondition {
            on: decide::Condition::Is {
                block: deps.clone(),
                value: "merged".to_string(),
            },
            // The items it is made of merging is what makes it hold: no person can.
            by: vec![Maker::Outside {
                source: "dependencies".to_string(),
            }],
        }],
    };
    assert_eq!(decide(&flow.flow, &work.records), waits);
    // Said again, it still waits.
    assert_eq!(
        take(&mut work, wrote(&deps, Outsider::Outside, Some("waiting"))),
        vec![]
    );
    assert_eq!(decide(&flow.flow, &work.records), waits);
    let effects = take(&mut work, wrote(&deps, Outsider::Outside, Some("merged")));
    let [
        Effect::Round {
            run,
            cell,
            number: 1,
            given: Given::Task,
        },
    ] = effects.as_slice()
    else {
        panic!("the cell's first round is not given: {effects:?}");
    };
    assert_eq!(cell.as_str(), "V1");
    let came = Came::hands_in(delivered(&flow));
    let effects = take(
        &mut work,
        Event::Returned {
            run: *run,
            came,
            spent: Spent::NOTHING,
        },
    );
    assert_eq!(effects, vec![Effect::Release { end: End::Merged }]);
    assert_eq!(decide(&flow.flow, &work.records), Decision::Ended(End::Merged));
    assert_eq!(work.records.started.len(), 1);
    assert_eq!(work.records.finished.len(), 1);
    // Nothing more is decided for a work that has ended.
    assert_eq!(take(&mut work, Event::Look), vec![]);
}

/// A work on the deliver flow, and the clock its events are taken at, a second apart.
struct Delivering {
    flow: Compiled,
    work: Work,
    at: u64,
}

impl Delivering {
    fn new() -> Self {
        Self {
            flow: deliver(),
            work: Work::default(),
            at: 1_800_000_000_000,
        }
    }

    /// Takes the event, which the loop must take, and gives what is to be done.
    fn take(&mut self, event: Event) -> Vec<Effect> {
        self.at += 1000;
        handle(&self.flow, &mut self.work, Time(self.at).into(), event).expect("the event is taken")
    }

    fn decision(&self) -> Decision {
        decide(&self.flow.flow, &self.work.records)
    }
}

#[test]
fn items_said_to_merge_and_then_to_wait_while_the_work_was_paused_start_nothing_once_it_is_let_on() {
    let mut d = Delivering::new();
    let deps = dependencies(&d.flow);
    let merged = wanted(&d.flow);
    assert_eq!(d.take(wrote(&deps, Outsider::Outside, Some("waiting"))), vec![]);
    let waits = d.decision();
    assert!(
        matches!(&waits, Decision::Wait { at, .. } if at.as_str() == "V1"),
        "{waits:?}"
    );
    // What people write of the item, its background, the owner reads and no cell does: it runs nothing.
    let background = BlockId::from("background");
    assert_eq!(d.take(wrote(&background, Outsider::Person, None)), vec![]);
    assert_eq!(d.decision(), waits);
    d.take(Event::Paused {
        by: Pauser::Person,
        why: None,
        waits_for: Vec::new(),
        batch: None,
    });
    // The items merge while the pause holds the act back, and one of them is then said not to have merged after all.
    assert_eq!(d.take(wrote(&deps, Outsider::Outside, Some(merged.as_str()))), vec![]);
    assert_eq!(d.take(wrote(&deps, Outsider::Outside, Some("waiting"))), vec![]);
    assert_eq!(d.take(Event::Resumed), vec![]);
    assert_eq!(d.decision(), waits);
    assert_eq!(
        d.work.records.started,
        vec![],
        "the act started while the items had not all merged"
    );
    let effects = d.take(wrote(&deps, Outsider::Outside, Some(merged.as_str())));
    assert!(
        matches!(effects.as_slice(), [Effect::Round { number: 1, .. }]),
        "{effects:?}"
    );
}

#[test]
fn a_hand_in_beside_which_the_act_writes_what_it_may_not_is_sent_back_and_the_next_finishes_its_one_run() {
    let mut d = Delivering::new();
    let deps = dependencies(&d.flow);
    let merged = wanted(&d.flow);
    let effects = d.take(wrote(&deps, Outsider::Outside, Some(merged.as_str())));
    let [Effect::Round { run, number: 1, .. }] = effects.as_slice() else {
        panic!("the act's first round is not given: {effects:?}");
    };
    let run = *run;
    // The act hands in what it delivered and, beside it, what only the items it is made of say: it is sent back.
    let mut handed = delivered(&d.flow);
    handed.push(Handed {
        block: deps.clone(),
        content: "not the act's to write".to_string(),
        matters: true,
        value: Some(merged.clone()),
    });
    let effects = d.take(Event::Returned {
        run,
        came: Came::hands_in(handed),
        spent: Spent::NOTHING,
    });
    assert!(
        matches!(effects.as_slice(), [Effect::Round { run: again, number: 2, .. }] if *again == run),
        "{effects:?}"
    );
    assert_eq!(d.work.records.finished, vec![]);
    let effects = d.take(Event::Returned {
        run,
        came: Came::hands_in(delivered(&d.flow)),
        spent: Spent::NOTHING,
    });
    assert_eq!(effects, vec![Effect::Release { end: End::Merged }]);
    // The items said to merge again start nothing more: the act has finished its one run, and the work has ended.
    assert_eq!(d.take(wrote(&deps, Outsider::Outside, Some(merged.as_str()))), vec![]);
    assert_eq!(d.decision(), Decision::Ended(End::Merged));
    assert_eq!((d.work.records.started.len(), d.work.records.finished.len()), (1, 1));
}

// The card of a deliverable item shows what people wrote of it, then what became of it.
#[test]
fn the_card_of_a_deliverable_item_shows_its_background_and_then_what_was_delivered() {
    assert_eq!(
        deliver().card,
        [
            CardEntry::Datum(BlockId::from("background")),
            CardEntry::Datum(BlockId::from("delivered"))
        ]
    );
}
