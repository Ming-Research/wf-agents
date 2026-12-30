//! What the tests of several commands build alike: items, works and the texts a line holds.

use web::record::{RecordChange, RecordEarlier, RecordPart};
use web::talks::Side;
use web::works::{
    FirstItem, Halt, Item, ItemChange, ItemChanged, Items, Maker, Now, Pauser, Person, QuestionPage, Run, SessionWhy,
    Spent, State, Step, Summary, Waited, WorkPage,
};

use super::items::{Listing, list};

/// The item of the trial flow of this number as it was added, at level 1, depending on these, by someone not kept.
pub(super) fn first_of(number: u64, depends_on: &[u64]) -> FirstItem {
    FirstItem {
        title: format!("item {number}"),
        level: Some("1".to_string()),
        depends_on: depends_on.to_vec(),
        tags: Vec::new(),
        continues: None,
        by: None,
    }
}

/// An item of the trial flow, merged where `merged`, depending on these, carrying these tags.
pub(super) fn item(number: u64, merged: bool, depends_on: &[u64], tags: &[&str]) -> Item {
    Item {
        number,
        title: format!("item {number}"),
        level: Some("1".to_string()),
        project: Some("script".to_string()),
        added: 0,
        depends_on: depends_on.to_vec(),
        main_dependent: None,
        tags: tags.iter().map(|t| t.to_string()).collect(),
        continues: None,
        account: None,
        holds_before_merge: false,
        queue_first: None,
        order: depends_on.to_vec(),
        hold: None,
        work: Summary {
            number,
            item: number,
            flow: "trial".to_string(),
            delivers: false,
            root: false,
            added: 0,
            paused: None,
            paused_by: None,
            leads: false,
            mq: None,
            state: if merged { State::Merged } else { State::Stuck },
            now: if merged {
                Now::Merged { time: None }
            } else {
                Now::Stalled {
                    at: "merge".to_string(),
                    on: Vec::new(),
                    by: Vec::new(),
                    why: "Nothing new runs this last cell, and no cell can write what runs it.".to_string(),
                }
            },
            cells: Vec::new(),
            spent: Spent::default(),
            pinged: Spent::default(),
            forked: Spent::default(),
            last: None,
            from: None,
            bar: String::new(),
            bar_span: None,
            bar_lots: Vec::new(),
            sent_back: 0,
            waits: Vec::new(),
            ahead: 0,
            level: Some("1".to_string()),
            cell_level: None,
            raise: None,
            held: None,
            pull: None,
            changed: None,
            look_failed: None,
            look_pending: false,
            lately: None,
            unreadable: false,
            followed: false,
            news: Vec::new(),
            unread_messages: Vec::new(),
            seen: 0,
            talked: 0,
            did_changed: None,
        },
    }
}

pub(super) fn items(items: Vec<Item>) -> Items {
    Items { items, outage: None }
}

/// The owner's pause of a work at its first cell, with this reason.
pub(super) fn paused_for(why: Option<&str>) -> Now {
    Now::Paused {
        at: "S1".to_string(),
        by: Pauser::Owner,
        ran: false,
        why: why.map(str::to_string),
        actor: Some(service::Actor::Owner),
        hold: None,
        goes_despite_hold: false,
    }
}

/// A work of the trial flow with this many runs, new sessions and changes of its item, and this many questions, the
/// first `open` of them not answered.
pub(super) fn work(runs: u64, sessions: u64, changes: u64, questions: u64, open: u64) -> WorkPage {
    let item = item(1, false, &[], &[]);
    let mut steps: Vec<Step> = (1..=runs)
        .map(|n| {
            Step::Run(Run {
                run: n,
                cell: "plan".to_string(),
                at: n,
                time: n,
                because: Vec::new(),
                basis: Vec::new(),
                rounds: Vec::new(),
                halts: Vec::new(),
                end: None,
                spent: Spent::default(),
            })
        })
        .collect();
    steps.extend((1..=sessions).map(|n| Step::Session {
        at: n,
        time: n,
        line: "engineer".to_string(),
        why: SessionWhy::Owner,
        actor: None,
        reason: None,
    }));
    let questions = (1..=questions)
        .map(|n| QuestionPage {
            name: format!("q{n:03}"),
            cell: "plan".to_string(),
            version: Some(n),
            engine: false,
            waits: true,
            withdrawn: None,
            ask: Some(format!("Which way, {n}?")),
            options: Vec::new(),
            recommends: None,
            answer: (n > open).then_some(web::works::AnswerPage {
                option: 1,
                at: n,
                time: None,
                why: None,
                actor: None,
                wrote: None,
            }),
            remark: None,
            reservation: None,
            awaits: None,
            skipped: None,
        })
        .collect();
    WorkPage {
        reported: None,
        summary: item.work,
        title: item.title,
        level: item.level,
        project: item.project,
        tags: Vec::new(),
        record: Some(1 + changes),
        dependencies: web::works::Dependencies {
            on: Vec::new(),
            by: Vec::new(),
        },
        outline: web::view::OutlineView {
            kept: true,
            cells: Vec::new(),
            lines: Vec::new(),
            groups: Vec::new(),
            card: Vec::new(),
            page: Default::default(),
        },
        flow: Some(web::view::Flow {
            name: "trial".to_string(),
            limits: web::view::Limits {
                runs: 3,
                returns: 3,
                calls: 3,
                leaves: 3,
            },
            lines: Vec::new(),
            tests: Vec::new(),
            tools: Vec::new(),
            groups: Vec::new(),
            card: Vec::new(),
            every_agent: web::view::EveryAgent::default(),
            cells: Vec::new(),
            blocks: Vec::new(),
        }),
        cells: Vec::new(),
        blocks: Vec::new(),
        steps,
        history_failed: None,
        earlier: None,
        questions,
        speaking: Vec::new(),
    }
}

/// A row of the list of talks: item 7, in the project `trial`, with this many messages, the last said by this side
/// at this time, and what each side said that is unanswered.
pub(super) fn row(
    item: u64,
    messages: u64,
    last: Side,
    last_at: u64,
    owner: Option<(u64, u64)>,
    architect: Option<(u64, u64)>,
) -> web::talks::TalkRow {
    let pending = |(count, first): (u64, u64)| web::talks::Pending {
        count,
        first,
        last: first,
    };
    web::talks::TalkRow {
        item,
        title: format!("item {item}"),
        project: Some("trial".to_string()),
        messages,
        last: last.clone(),
        last_actor: Some(match last {
            Side::Owner => service::Actor::Owner,
            Side::Line(_) => unreachable!("this fixture covers the two original parties"),
            Side::Architect => service::Actor::Session("architect".into()),
        }),
        last_at,
        owner: owner.map(pending),
        architect: architect.map(pending),
    }
}

/// A text of an agent, a person or the engine as long as a failed check: a first line over a paragraph, then more.
pub(super) fn long_text() -> String {
    format!("{}\n{}", "a".repeat(300), "b".repeat(4_700))
}

/// A place a free text enters a line of `list`, by what it is, and the state that holds the text.
pub(super) type Texted = (&'static str, fn(&str) -> Now);

/// Each place a free text enters a line of `list`.
pub(super) fn texted() -> Vec<Texted> {
    vec![
        ("the engine's pause reason", |text| Now::Paused {
            at: "plan".to_string(),
            by: Pauser::Engine,
            ran: true,
            why: Some(text.to_string()),
            actor: None,
            hold: None,
            goes_despite_hold: false,
        }),
        ("the owner's pause reason", |text| Now::Paused {
            at: "plan".to_string(),
            by: Pauser::Owner,
            ran: true,
            why: Some(text.to_string()),
            actor: Some(service::Actor::Owner),
            hold: None,
            goes_despite_hold: false,
        }),
        ("a wait on the outside", |text| Now::Waits {
            at: "merge".to_string(),
            on: vec![Waited::Outside {
                source: "main".to_string(),
                cell: "merge".to_string(),
                why: text.to_string(),
            }],
        }),
        ("a precondition", |text| Now::Waits {
            at: "merge".to_string(),
            on: vec![Waited::Precondition {
                test: "checked".to_string(),
                words: text.to_string(),
                by: vec![Maker::Owner],
            }],
        }),
        ("a question for a person", |text| Now::Waits {
            at: "plan".to_string(),
            on: vec![Waited::Halt {
                halt: 3,
                who: Some(Person::Owner),
                what: Halt::Question {
                    who: Person::Owner,
                    question: text.to_string(),
                },
                made: 0,
                at: None,
                queued_for: None,
                waiting_for_resume: false,
                machine: None,
                held: None,
            }],
        }),
        ("a fault", |text| Now::Fault {
            words: text.to_string(),
        }),
        ("a state that cannot be worked out", |text| Now::Broken {
            words: text.to_string(),
        }),
        ("a stall", |text| Now::Stalled {
            at: "merge".to_string(),
            on: Vec::new(),
            by: Vec::new(),
            why: text.to_string(),
        }),
    ]
}

/// The list of one item whose work does this now.
pub(super) fn listed_doing(now: Now) -> String {
    let mut one = item(1, false, &[], &[]);
    one.work.now = now;
    list(&items(vec![one]), &Listing::default(), 0)
}

/// The changes made to the item of a work [`work`] makes: `changes` of them, the n-th tagging it `tn` at the time
/// n * 10, every second by the session architect, the others by someone not kept.
fn changes_made(changes: u64) -> Vec<ItemChange> {
    (1..=changes)
        .map(|n| ItemChange {
            time: n * 10,
            why: None,
            by: (n % 2 == 0).then(|| service::Actor::Session("architect".to_string())),
            what: ItemChanged::Tagged { tag: format!("t{n}") },
        })
        .collect()
}

/// A page of the record of the item of a work [`work`] makes with `changes` changes, with these steps a person did to
/// the work, as the engine gives it: its latest `most` entries, its adding at the time 0 among them, and how many come
/// before them.
pub(super) fn record(changes: u64, steps: &[Step], most: usize) -> RecordPart {
    let changes = changes_made(changes);
    // Each entry by its time, then by what it is: the adding, a change or a step, by its place among those.
    let mut entries: Vec<(u64, u8, usize)> = vec![(0, 0, 0)];
    entries.extend((changes.iter().enumerate()).map(|(i, change)| (change.time, 1, i)));
    entries.extend((steps.iter().enumerate()).map(|(i, step)| (step.time(), 2, i)));
    entries.sort_unstable();
    let from = entries.len().saturating_sub(most);
    let mut part = RecordPart {
        first: first_of(1, &[]),
        added: None,
        changes: Vec::new(),
        steps: Vec::new(),
        entries: entries.len() as u64,
        earlier: (from > 0).then(|| RecordEarlier {
            before: entries[from].0,
            entries: from as u64,
        }),
    };
    for (time, kind, i) in &entries[from..] {
        match kind {
            0 => part.added = Some(*time),
            1 => part.changes.push(RecordChange {
                number: *i as u64 + 1,
                change: changes[*i].clone(),
            }),
            _ => part.steps.push(steps[*i].clone()),
        }
    }
    part
}
