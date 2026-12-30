//! The views of the tool `look` that list what stands in a project: what happened in it (`recent`), its items in the
//! order its free slots go to them (`order`), what an item depends on in its order (`layer`), where a text is
//! mentioned (`search`), the observations no item has taken in (`observations`) and what waits on the owner (`owner`).
//! Each is worked out from a driver over a store of items added here, in the words of the repository's file of the
//! tool, as the views of `routes::look` are.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

use driver::batch::{BatchAct, Named};
use serde_json::Value;
use service::Views;
use store::{ItemNumber, NewObservation, ObservationChange, Observations, Storage, Store, WorkNumber};
use work::{Acted, Actor, Time, remark::Reservation};

use crate::routes::look::{add, asked_in, first_view, happened, home, in_memory_dir, look, looking, opened, opus};
use crate::routes::{START, project_slots, trial_dir, trial_has_with_messages};

const S: u64 = 1000;
const HOUR: u64 = 3_600_000;
const DAY: u64 = 86_400_000;

#[test]
fn the_current_look_recognizes_a_queue_request() {
    let (_dir, mut driver) = opened();
    home(&mut driver, "trial");
    let result = look(&driver, &looking(|_| {}), START, "trial", r#"[{"queue": 0}]"#);
    assert!(first_view(&result).contains("GitHub queue"), "{result}");
}

#[test]
fn an_invalid_pulls_request_does_not_request_a_host_read() {
    let (_dir, driver) = opened();
    let input = r#"[{"pulls":4}]"#;
    let prepared = Arc::new(looking(|_| {})).prepare(&driver, Some("trial"), input);
    assert!(!prepared.reads.pulls, "the refused view must not read the host");
}

fn look_call(
    looking: &web::look::Looking,
    driver: &driver::Driver,
    now: Time,
    asking: (WorkNumber, Option<&str>),
    halt: decide::HaltId,
    input: &str,
    host: Option<&service::HostRead>,
) -> (String, Vec<decide::records::WaitDisposition>) {
    let prepared = Arc::new(looking.clone()).prepare(driver, asking.1, input);
    (prepared.render)(driver, now, asking, halt, host)
}

#[test]
fn only_valid_admitted_views_request_host_reads() {
    let (_dir, driver) = opened();
    let looking = Arc::new(looking(|bounds| bounds.views = 2));
    let requests = [
        (
            r#"[{"pulls":4},{"queue":0,"project":"other"},{"queue":0}]"#,
            false,
            false,
        ),
        (r#"[{"queue":0},{"queue":0}]"#, false, true),
        (r#"[{"queue":0},{"pulls":0}]"#, true, true),
        (r#"[{"pulls":0},{"queue":1}]"#, true, false),
    ];
    for (input, pulls, queue) in requests {
        let read = looking.clone().prepare(&driver, Some("trial"), input).reads;
        assert_eq!((read.pulls, read.queue), (pulls, queue), "{input}");
    }
}

#[test]
fn a_look_definition_without_queue_cannot_read_it() {
    let (_dir, driver) = opened();
    let mut tool = crate::routes::look::tool();
    tool.request["items"]["properties"]
        .as_table_mut()
        .unwrap()
        .remove("queue");
    tool.bounds.as_mut().unwrap().queue = None;
    tool.texts.retain(|key, _| !key.starts_with("queue_"));
    let looking = Arc::new(crate::routes::look::looking_with(tool));
    let prepared = looking.prepare(&driver, Some("trial"), r#"[{"queue":0},{"pulls":0}]"#);
    assert!(prepared.reads.pulls);
    assert!(!prepared.reads.queue);
    let (result, _) = (prepared.render)(
        &driver,
        Time(START),
        (WorkNumber(1), Some("trial")),
        decide::HaltId(1),
        None,
    );
    assert!(first_view(&result).contains("it names no view"), "{result}");
}

#[test]
fn an_outstanding_look_uses_its_rounds_definition_after_a_flow_move() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow");
    let current = architect_flow(&path, false, None);
    let mut old = current.clone();
    let (_, text) = old
        .files
        .iter_mut()
        .find(|(path, _)| path == "../agents/tools/look.toml")
        .expect("the flow keeps the tool file");
    let mut tool: toml::Value = toml::from_str(text).unwrap();
    tool["request"]["items"]["properties"]
        .as_table_mut()
        .unwrap()
        .remove("queue");
    tool["bounds"].as_table_mut().unwrap().remove("queue");
    tool["texts"]
        .as_table_mut()
        .unwrap()
        .retain(|key, _| !key.starts_with("queue_"));
    tool["texts"]["no_view"] = toml::Value::String("Use a view from this list: {views}".to_string());
    *text = toml::to_string(&tool).unwrap();
    let input = r#"[{"queue":0},{"pulls":0}]"#;
    let trial = asking_trial(&[]);
    let looking = Arc::new(looking(|_| {}));
    for (first, allows_queue) in [(old, false), (current.clone(), true)] {
        let dir = in_memory_dir();
        let open = |flow, now| {
            driver::Driver::open(
                Box::new(Store::open(dir.path().join("store.sqlite")).unwrap()),
                vec![trial.clone(), flow],
                project_slots(10),
                None,
                Time(now),
                driver::Launch::new("test", &["claude"]),
            )
            .unwrap()
            .0
        };
        let mut driver = open(first, START);
        let (_, architect, _, _) = driver
            .add(
                Time(START),
                driver::NewItem {
                    title: "The architect".to_string(),
                    project: "trial".to_string(),
                    default_level: "2".to_string(),
                    flow: "architect".to_string(),
                    root: true,
                    ..Default::default()
                },
                &Actor::Owner,
            )
            .unwrap();
        let_on(&mut driver, START, architect, "Start the architect.");
        finish_round(&mut driver, START, architect, hand_in("place"));
        finish_round(
            &mut driver,
            START,
            architect,
            engine::Came::asks(vec![engine::Ask::Tool {
                name: "look".to_string(),
                input: input.to_string(),
            }]),
        );
        let call = driver.work(architect).unwrap().work.records.halted.last().unwrap().halt;
        if !allows_queue {
            drop(driver);
            driver = open(current.clone(), START + 1);
        }
        let asking = (architect, Some("trial"));
        let prepared = looking.clone().prepare_call(&driver, asking, call, input);
        assert!(prepared.reads.pulls);
        assert_eq!(prepared.reads.queue, allows_queue);
        let host = service::HostRead {
            project: "trial".to_string(),
            pulls: Ok(Some(Vec::new())),
            branches: Ok(None),
            queue: None,
        };
        let (result, _) = (prepared.render)(&driver, Time(START + 1), asking, call, Some(&host));
        assert!(result.contains("Open pull requests of trial"), "{result}");
        if allows_queue {
            assert!(first_view(&result).contains("GitHub queue unavailable"), "{result}");
        } else {
            assert!(first_view(&result).contains("Use a view from this list"), "{result}");
            assert!(!first_view(&result).contains("`queue`"), "{result}");
        }
    }
}

#[test]
fn look_uses_the_tools_words_for_queue_and_definition_failures() {
    use service::{QueueCounts, QueueGap, QueueIssue, QueueList, QueueReading};

    let (_dir, driver) = opened();
    let mut tool = crate::routes::look::tool();
    tool.texts
        .insert("queue_http".into(), "Service replied {status}".into());
    tool.texts
        .insert("queue_run_list".into(), "{status} list failed. {why}".into());
    tool.texts
        .insert("queue_definition_missing".into(), "Missing saved tool".into());
    let looking = Arc::new(crate::routes::look::looking_with(tool));
    let asking = (WorkNumber(1), Some("trial"));
    let call = decide::HaltId(1);
    let now = Time(START);
    let input = r#"[{"queue":0}]"#;
    let host = service::HostRead {
        project: "trial".to_string(),
        pulls: Ok(None),
        branches: Ok(None),
        queue: Some(Ok(QueueReading {
            began: now,
            ended: now,
            repositories: vec![(
                "owner/repo".into(),
                QueueCounts {
                    gaps: vec![QueueGap {
                        list: Some(QueueList::Runs("in_progress")),
                        issue: QueueIssue::Http(500),
                    }],
                    ..QueueCounts::default()
                },
            )],
        })),
    };
    let result = looking.look(&driver, now, asking, input, Some(&host));
    assert!(
        result.contains("in_progress list failed. Service replied 500"),
        "{result}"
    );

    let unavailable = looking.prepare_call(&driver, asking, call, input);
    assert!(!unavailable.reads.queue);
    let (result, _) = (unavailable.render)(&driver, now, asking, call, None);
    assert_eq!(result, "Missing saved tool");
}

#[test]
fn the_queue_view_reports_observed_counts_and_keeps_gaps_visible() {
    let (_dir, driver) = opened();
    let input = r#"[{"queue":0}]"#;
    let asking = (WorkNumber(1), Some("trial"));
    let mut reading = service::QueueReading {
        began: Time(START),
        ended: Time(START + 1000),
        repositories: vec![
            (
                "owner/one".to_string(),
                service::QueueCounts {
                    observed: true,
                    self_hosted: 1,
                    other: 2,
                    no_labels: 3,
                    gaps: Vec::new(),
                },
            ),
            (
                "owner/two".to_string(),
                service::QueueCounts {
                    observed: true,
                    ..service::QueueCounts::default()
                },
            ),
        ],
    };
    let render = |reading: &service::QueueReading, bound| {
        let host = service::HostRead {
            project: "trial".to_string(),
            pulls: Ok(None),
            branches: Ok(None),
            queue: Some(Ok(reading.clone())),
        };
        looking(|bounds| bounds.queue = Some(bound)).look(&driver, Time(START + 1000), asking, input, Some(&host))
    };
    let complete = render(&reading, 16_384);
    assert!(
        complete.contains("Total observed across the listed scope"),
        "{complete}"
    );
    assert!(
        complete.contains("2026-11-10T00:00:00Z to 2026-11-10T00:00:01Z"),
        "{complete}"
    );
    assert!(
        complete.contains("6 queued jobs (1 with self-hosted, 2 with other labels, 3 with no labels)"),
        "{complete}"
    );
    reading.repositories[1].1 = service::QueueCounts {
        gaps: vec![service::QueueGap::repository(service::QueueIssue::Access)],
        ..service::QueueCounts::default()
    };
    let partial = render(&reading, 16_384);
    assert!(
        partial.contains("owner/two") && partial.contains("GitHub refused access"),
        "{partial}"
    );
    assert!(
        partial.contains("Observed subtotal for incomplete coverage"),
        "{partial}"
    );
    assert!(!partial.contains("Total observed across the listed scope"), "{partial}");
    assert!(!partial.contains("0 queued jobs"), "{partial}");
    let cut = render(&reading, 400);
    assert!(
        cut.contains("incomplete because its repository scope and gaps do not fit"),
        "{cut}"
    );
    assert!(!cut.contains("6 queued jobs"), "{cut}");

    reading.repositories.remove(0);
    let unread = render(&reading, 16_384);
    assert!(
        unread.contains("owner/two") && unread.contains("GitHub refused access"),
        "{unread}"
    );
    assert!(
        !unread.contains("queued jobs (") && !unread.contains("subtotal"),
        "{unread}"
    );
}

/// An item of the trial flow, added by the owner at this time under these items, depending on those.
fn add_at(
    driver: &mut driver::Driver,
    at: u64,
    (title, project): (&str, &str),
    (under, depends_on): (&[ItemNumber], &[ItemNumber]),
) -> (ItemNumber, WorkNumber) {
    let new = driver::NewItem {
        title: title.to_string(),
        level: Some("2".to_string()),
        default_level: "2".to_string(),
        project: project.to_string(),
        depends_on: depends_on.to_vec(),
        flow: "trial".to_string(),
        writes: vec![driver::FirstWrite {
            block: decide::BlockId("request".to_string()),
            content: format!("Do this: {title}."),
            value: None,
        }],
        under: under.to_vec(),
        ..driver::NewItem::default()
    };
    let (item, work, _, _) = driver.add(Time(at), new, &Actor::Owner).unwrap();
    (item, work)
}

/// The owner changes these items at this time, for this reason.
fn change(driver: &mut driver::Driver, at: u64, why: &str, asked: Vec<(ItemNumber, driver::Asked)>) {
    driver.change(Time(at), Some(why), &Actor::Owner, asked).unwrap();
}

/// The owner lets the work on at this time: opens its item in the running scope where it is outside it, and
/// lifts the engine's pause of it, for this reason, where the engine paused it. A work in the running scope that no
/// pause holds runs already.
fn let_on(driver: &mut driver::Driver, at: u64, work: WorkNumber, why: &str) {
    let kept = driver.work(work).unwrap();
    if decide::stop_value(&kept.flow.flow, &kept.work.records).is_some() {
        crate::routes::open_work(driver, Time(at), work);
    }
    if !decide::paused(&driver.work(work).unwrap().work.records) {
        return;
    }
    let acted = Acted {
        by: Actor::Owner,
        why: Some(why.to_string()),
    };
    driver
        .happened_by(Time(at), work, Some(&acted), engine::Event::Resumed)
        .unwrap();
}

/// The engine pauses the work at this time, for this reason.
fn engine_paused(driver: &mut driver::Driver, at: u64, work: WorkNumber, why: &str) {
    let paused = engine::Event::Paused {
        by: decide::Pauser::Engine,
        why: Some(why.to_string()),
        waits_for: Vec::new(),
        batch: None,
    };
    happened(driver, at, work, paused);
}

/// A work the engine paused before it ever ran: its item added under the project's root while the project has no slot
/// free, and paused before a slot frees, so that it waits on the owner with no round under way. The root's opening runs
/// at once every item added under it that a slot is free for.
fn paused_before_it_ran(
    driver: &mut driver::Driver,
    (title, request): (&str, &str),
    root: ItemNumber,
) -> (ItemNumber, WorkNumber) {
    driver.set_slots(Time(START), "trial", 0).unwrap();
    let added = add(driver, (title, "trial", request), &[root], &[]);
    engine_paused(driver, START + S, added.1, "The round failed.");
    driver.set_slots(Time(START + S), "trial", 10).unwrap();
    added
}

/// An observation of this project, reported by it, added at this time to the store's file.
fn observe(dir: &tempfile::TempDir, at: u64, (title, tags, project, text): (&str, &[&str], &str, &str)) -> u64 {
    let new = NewObservation {
        text: text.to_string(),
        title: Some(title.to_string()),
        tags: tags.iter().map(|tag| tag.to_string()).collect(),
        project: project.to_string(),
        reported_by: project.to_string(),
        engine_work: None,
    };
    let observations = Observations::open(dir.path().join("store.sqlite")).unwrap();
    observations.add(&new, Time(at)).unwrap()
}

/// The lines of a view that are entries of its list, each beginning with `- `.
fn entries(view: &str) -> Vec<String> {
    (view.lines())
        .filter(|line| line.starts_with("- "))
        .map(str::to_string)
        .collect()
}

/// Asks the view, then each view its notes ask for the rest by, until a piece asks for none; gives every piece, each
/// within the bound.
fn pieces(driver: &driver::Driver, looking: &web::look::Looking, now: u64, first: &str, bound: usize) -> Vec<String> {
    let mut input = first.to_string();
    let mut pieces = Vec::new();
    for asked in 1.. {
        assert!(asked < 50, "the pieces end");
        let result = look(driver, looking, now, "trial", &input);
        let view = first_view(&result).to_string();
        assert!(view.len() <= bound, "{} bytes: {view}", view.len());
        let next = (view.lines().last()).and_then(asked_in);
        pieces.push(view);
        match next {
            Some(next) => {
                assert_ne!(input, next, "the continuation must advance");
                input = next;
            }
            None => break,
        }
    }
    pieces
}

/// The place of each of these texts in the view, each after the one before it.
fn in_order(view: &str, texts: &[String]) {
    let mut from = 0;
    for text in texts {
        let at = view[from..]
            .find(text.as_str())
            .unwrap_or_else(|| panic!("{text:?} is not after byte {from}: {view}"));
        from += at + text.len();
    }
}

// What happened in the project in the last days is given newest first, one line each, with who did it and the reason
// given: a cancel, an adding under the project's root, a hold, a change of a title and an adding; the change of the root
// that its adding made is said by the adding alone; another project's items are not
// given, and a day back leaves out what happened before it. Fails where a line is missing, out of order, of another
// project, or given twice.
#[test]
fn what_happened_is_given_newest_first_with_who_and_why_and_only_of_the_project() {
    let (_dir, mut driver) = opened();
    let trial = home(&mut driver, "trial");
    let other = home(&mut driver, "other");
    let day = START + 2 * DAY;
    let (old, _) = add_at(&mut driver, START, ("Keep the old list", "trial"), (&[trial], &[]));
    let (a, _) = add_at(
        &mut driver,
        day + HOUR,
        ("Write the greeting", "trial"),
        (&[trial], &[]),
    );
    let title = driver::Asked::Item(store::ItemChange::Title("Write the greeting plainly".to_string()));
    change(&mut driver, day + 2 * HOUR, "A plainer title.", vec![(a, title)]);
    let hold = driver::Asked::Item(store::ItemChange::Hold(Some("Wait for the farewell".to_string())));
    change(&mut driver, day + 3 * HOUR, "Its turn has not come.", vec![(a, hold)]);
    let (b, _) = add_at(
        &mut driver,
        day + 4 * HOUR,
        ("Write the farewell", "trial"),
        (&[trial], &[]),
    );
    let (hidden, _) = add_at(&mut driver, day + 4 * HOUR, ("Hidden work", "other"), (&[other], &[]));
    change(
        &mut driver,
        day + 5 * HOUR,
        "The farewell is not needed.",
        vec![(b, driver::Asked::Cancel)],
    );
    let looking = looking(|_| {});
    let now = START + 3 * DAY;
    let result = look(&driver, &looking, now, "trial", r#"[{"recent": 0}]"#);
    let view = first_view(&result);
    assert!(view.starts_with("What happened to the items of trial from "), "{view}");
    let a_named = format!("{a} \"Write the greeting plainly\"");
    let b_named = format!("{b} \"Write the farewell\"");
    in_order(
        view,
        &[
            format!("{b_named} cancelled, by the owner: The farewell is not needed."),
            format!("{b_named} added under {trial}, by the owner\n"),
            format!("{a_named} changed: put on hold: Wait for the farewell, by the owner: Its turn has not come."),
            format!("{a_named} changed: titled \"Write the greeting plainly\", by the owner: A plainer title."),
            format!("{a_named} added under {trial}, by the owner\n"),
            // The root and the item under it were added at one moment, so they say who once; neither gives a reason, as
            // an add takes none.
            ", by the owner\n".to_string(),
            format!("  - {old} \"Keep the old list\" added under {trial}\n"),
            format!("  - {trial} \"Deliver trial\" added at the top of its project's tree"),
        ],
    );
    let root = format!("  - {trial} \"Deliver trial\" added at the top of its project's tree");
    assert!(view.lines().any(|line| line.ends_with(&root)), "{view}");
    assert!(!view.contains("made to depend on"), "{view}");
    assert!(
        !view.contains(&hidden.to_string()) && !view.contains(&other.to_string()),
        "{view}"
    );
    let lines = happenings(view);
    assert_eq!(lines.iter().collect::<BTreeSet<_>>().len(), lines.len(), "{view}");
    let result = look(&driver, &looking, now, "trial", r#"[{"recent": 1}]"#);
    let view = first_view(&result);
    assert!(view.contains(&a_named) && !view.contains(&old.to_string()), "{view}");
}

// What happened past the view's bound is cut where a moment ends, and the note asks for the rest from the moment it
// begins at: asked by the notes in turn, the pieces give every line of the whole view once and in its order, though
// changes made together share a moment. Fails where a piece passes the bound, or a line is lost or given twice between
// pieces.
#[test]
fn what_happened_past_its_bound_goes_on_from_a_moment_and_gives_each_line_once() {
    let (_dir, mut driver) = opened();
    let trial = home(&mut driver, "trial");
    let day = START + DAY;
    let mut items = Vec::new();
    for n in 0..12 {
        let title = format!("Write part {n}");
        let (item, _) = add_at(&mut driver, day + n * S, (&title, "trial"), (&[trial], &[]));
        items.push(item);
    }
    for (n, pair) in items.chunks(2).enumerate() {
        let tagged = |item: &ItemNumber| {
            (
                *item,
                driver::Asked::Item(store::ItemChange::Tagged("words".to_string())),
            )
        };
        let at = day + HOUR + n as u64 * S;
        change(
            &mut driver,
            at,
            "Both are about words.",
            pair.iter().map(tagged).collect(),
        );
    }
    let now = START + 2 * DAY;
    let whole = look(&driver, &looking(|_| {}), now, "trial", r#"[{"recent": 0}]"#);
    let whole = happenings(first_view(&whole));
    assert!(whole.len() > 20, "{whole:?}");
    let bound = 1200;
    let looking = looking(|bounds| bounds.recent = bound);
    let pieces = pieces(&driver, &looking, now, r#"[{"recent": 0}]"#, bound);
    assert!(pieces.len() > 2, "{pieces:?}");
    let given: Vec<String> = pieces.iter().flat_map(|piece| happenings(piece)).collect();
    assert_eq!(given, whole);
}

/// The things a view of what happened says happened, each with who and why where its line or the line over it says so.
fn happenings(view: &str) -> Vec<String> {
    let lines: Vec<&str> = view.lines().collect();
    let mut over = "";
    let mut happenings = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        let heads = lines.get(at + 1).is_some_and(|next| next.starts_with("  - "));
        match line.strip_prefix("  - ") {
            Some(member) => happenings.push(format!("{over} {member}")),
            None if line.starts_with("- ") && heads => over = line,
            None if line.starts_with("- ") => happenings.push(line.to_string()),
            None => {}
        }
    }
    happenings
}

// What was made together, at one moment by one maker for one reason, says who and why once, over each thing done;
// what was made for another reason at that moment says its own. Fails where the reason stands on each line, or a thing
// done is left out.
#[test]
fn what_was_made_together_says_who_and_why_once() {
    let (_dir, mut driver) = opened();
    let trial = home(&mut driver, "trial");
    let day = START + DAY;
    let items: Vec<ItemNumber> = (0..3)
        .map(|n| add_at(&mut driver, day, (&format!("Write part {n}"), "trial"), (&[trial], &[])).0)
        .collect();
    let tagged = |item: &ItemNumber| {
        (
            *item,
            driver::Asked::Item(store::ItemChange::Tagged("words".to_string())),
        )
    };
    change(
        &mut driver,
        day + HOUR,
        "All are about words.",
        items.iter().map(tagged).collect(),
    );
    let looking = looking(|_| {});
    let result = look(&driver, &looking, START + 2 * DAY, "trial", r#"[{"recent": 0}]"#);
    let view = first_view(&result);
    assert_eq!(view.matches("All are about words.").count(), 1, "{view}");
    let [a, b, c] = [items[0], items[1], items[2]];
    in_order(
        view,
        &[
            ", by the owner: All are about words.\n".to_string(),
            format!("  - {c} \"Write part 2\" changed: tagged words\n"),
            format!("  - {b} \"Write part 1\" changed: tagged words\n"),
            format!("  - {a} \"Write part 0\" changed: tagged words\n"),
        ],
    );
}

// More made together than one piece holds is given under its one reason as far as it fits, with how many more of that
// moment are left out, and the view goes on from before it. Fails where the piece passes the bound, loses who and why,
// counts what is left out wrongly, or does not reach what happened before.
#[test]
fn more_made_together_than_a_piece_holds_says_how_many_are_left_out_and_goes_on() {
    let (_dir, mut driver) = opened();
    let trial = home(&mut driver, "trial");
    let day = START + DAY;
    let items: Vec<ItemNumber> = (0..8)
        .map(|n| {
            let title = format!("Write part {n}");
            add_at(&mut driver, day + n * S, (&title, "trial"), (&[trial], &[])).0
        })
        .collect();
    let tagged = |item: &ItemNumber| {
        (
            *item,
            driver::Asked::Item(store::ItemChange::Tagged("words".to_string())),
        )
    };
    change(
        &mut driver,
        day + HOUR,
        "All are about words.",
        items.iter().map(tagged).collect(),
    );
    let bound = 600;
    let looking = looking(|bounds| bounds.recent = bound);
    let pieces = pieces(&driver, &looking, START + 2 * DAY, r#"[{"recent": 0}]"#, bound);
    let first = &pieces[0];
    assert!(first.contains(", by the owner: All are about words.\n  - "), "{first}");
    let given = first.lines().filter(|line| line.starts_with("  - ")).count();
    assert!(given > 0 && given < items.len(), "{first}");
    let left = items.len() - given;
    assert!(
        first.contains(&format!("than one view holds: {left}.)")),
        "{given} given of {}: {first}",
        items.len()
    );
    let earlier: Vec<String> = pieces[1..].iter().flat_map(|piece| happenings(piece)).collect();
    // The eight adds and the root's.
    assert_eq!(earlier.len(), items.len() + 1, "{pieces:?}");
    assert!(earlier.iter().all(|line| line.contains(" added ")), "{earlier:?}");
}

// What fits its bound is given whole (oracle: the bound is the most bytes of the view, so a view of no more than it
// loses nothing). The lines of what was made together are short, shorter than the note a cut adds. Fails where a view
// that fits is cut, or a line of it is said to be left out.
#[test]
fn what_happened_that_fits_its_bound_is_given_whole() {
    let (_dir, mut driver) = opened();
    let trial = home(&mut driver, "trial");
    let items: Vec<ItemNumber> = (0..8)
        .map(|n| add_at(&mut driver, START, (&format!("p{n}"), "trial"), (&[trial], &[])).0)
        .collect();
    let tagged = |item: &ItemNumber| (*item, driver::Asked::Item(store::ItemChange::Tagged("w".to_string())));
    let at = START + 2 * DAY;
    change(&mut driver, at, "Words.", items.iter().map(tagged).collect());
    let now = at + HOUR;
    // A day back leaves only the changes made together.
    let input = r#"[{"recent": 1}]"#;
    let result = look(&driver, &looking(|_| {}), now, "trial", input);
    let whole = first_view(&result).to_string();
    assert_eq!(whole.matches("tagged w").count(), items.len(), "{whole}");
    // The view's last line ends the view, so one byte more than what is shown holds it.
    for spare in 1..=40 {
        let bound = whole.len() + spare;
        let result = look(&driver, &looking(|bounds| bounds.recent = bound), now, "trial", input);
        assert_eq!(first_view(&result), whole, "bound {bound}");
    }
}

// What was made at one moment for two reasons says each reason once, over its own things; the same reason at another
// moment is said again (oracle: made together is the same moment, maker and reason). Fails where two reasons or two
// moments are merged, or a reason stands on each line.
#[test]
fn what_was_made_for_two_reasons_or_at_two_moments_says_each_apart() {
    let (_dir, mut driver) = opened();
    let trial = home(&mut driver, "trial");
    let items: Vec<ItemNumber> = (0..6)
        .map(|n| add_at(&mut driver, START, (&format!("Part {n}"), "trial"), (&[trial], &[])).0)
        .collect();
    let tagged =
        |item: &ItemNumber, tag: &str| (*item, driver::Asked::Item(store::ItemChange::Tagged(tag.to_string())));
    let first = START + DAY;
    let second = first + HOUR;
    let two = |from: usize, tag: &str| vec![tagged(&items[from], tag), tagged(&items[from + 1], tag)];
    change(&mut driver, first, "Reason one.", two(0, "one"));
    change(&mut driver, first, "Reason two.", two(2, "two"));
    change(&mut driver, second, "Reason one.", two(4, "three"));
    let result = look(&driver, &looking(|_| {}), second + HOUR, "trial", r#"[{"recent": 1}]"#);
    let view = first_view(&result);
    assert_eq!(view.matches("Reason one.").count(), 2, "{view}");
    assert_eq!(view.matches("Reason two.").count(), 1, "{view}");
    let happened = happenings(view);
    assert_eq!(happened.len(), 6, "{view}");
    for (at, reason, tag) in [(0, "one", "one"), (2, "two", "two"), (4, "one", "three")] {
        for item in &items[at..at + 2] {
            let under = (happened.iter())
                .find(|line| line.contains(&format!(" {item} \"")))
                .unwrap_or_else(|| panic!("{item} is given: {view}"));
            assert!(under.contains(&format!("Reason {reason}.")), "{under}: {view}");
            assert!(under.ends_with(&format!("tagged {tag}")), "{under}: {view}");
        }
    }
}

// A long observation in Chinese, past the list's bound, is read whole by following the views its notes ask for, under
// any bound: every piece within the bound, and the pieces together the text as it was added (oracle: the text given to
// the store). Fails where a piece passes the bound, a character is lost or given twice, or a note asks past the end.
#[test]
fn a_long_observation_in_chinese_is_read_whole_by_its_notes_under_any_bound() {
    let (dir, driver) = opened();
    let text: String = (0..60)
        .map(|n| {
            format!(
                "第{n}行：观察的内容很长，需要分页读取。\n{}",
                if n % 7 == 0 { "\n" } else { "" }
            )
        })
        .collect();
    let text = text.trim_end();
    let number = observe(&dir, START, ("长观察", &[], "trial", text));
    let now = START + HOUR;
    for bound in (600..1500).step_by(37) {
        let looking = looking(|bounds| bounds.observations = bound);
        let result = look(&driver, &looking, now, "trial", r#"[{"observations": 0}]"#);
        let view = first_view(&result);
        assert!(view.len() <= bound, "bound {bound}: {} bytes: {view}", view.len());
        let note = (view.lines().last()).expect("a note");
        let ask = asked_in(note).expect("the rest of the text is asked");
        let value: Value = serde_json::from_str(&ask).expect("a request");
        let mut from = usize::try_from(value[0]["from"].as_u64().expect("a byte")).expect("a byte");
        let shown: Vec<&str> = (view.lines()).filter_map(|line| line.strip_prefix("  ")).collect();
        assert_eq!(shown.join("\n"), text[..from].trim_end(), "bound {bound}");
        let mut read = text[..from].to_string();
        let mut next = Some(ask);
        for asked in 1.. {
            assert!(asked < 100, "bound {bound}: the pieces end");
            let Some(input) = next else { break };
            let result = look(&driver, &looking, now, "trial", &input);
            let view = first_view(&result);
            assert!(view.len() <= bound, "bound {bound}: {} bytes: {view}", view.len());
            assert!(view.starts_with(&format!("O{number} ")), "{view}");
            let (_, body) = view.split_once('\n').expect("a body");
            let last = body.rfind('\n');
            next = body.lines().last().and_then(asked_in);
            let body = match (&next, last) {
                (Some(_), Some(at)) => &body[..at],
                _ => body,
            };
            read.push_str(body);
            if let Some(input) = &next {
                let value: Value = serde_json::from_str(input).expect("a request");
                let after = usize::try_from(value[0]["from"].as_u64().expect("a byte")).expect("a byte");
                assert!(after > from, "bound {bound}: the pieces advance");
                from = after;
            }
        }
        assert_eq!(read, text, "bound {bound}");
    }
}

// Under any bound, following the list's notes gives every observation of the tag once, in the order asked, each piece
// within the bound, with a count or without (oracle: the observations added to the store). Fails where a piece passes
// the bound, one is lost or given twice, or the list stops short.
#[test]
fn the_observations_are_each_given_once_under_any_bound() {
    let (dir, driver) = opened();
    let added: Vec<u64> = (0..9)
        .map(|n| {
            let text = "观察内容。\n".repeat(1 + usize::try_from(n * 7 % 11).expect("small"));
            observe(
                &dir,
                START + n * S,
                (&format!("观察{n}"), &["perf"], "trial", text.trim_end()),
            )
        })
        .collect();
    observe(&dir, START + HOUR / 2, ("Other", &["docs"], "trial", "Another tag."));
    let now = START + HOUR;
    for bound in (700..2000).step_by(211) {
        let looking = looking(|bounds| bounds.observations = bound);
        for (first, oldest) in [
            (r#"[{"observations": 0, "tag": "perf"}]"#, false),
            (r#"[{"observations": 0, "tag": "perf", "oldest": true}]"#, true),
            (r#"[{"observations": 0, "tag": "perf", "count": 4}]"#, false),
            (
                r#"[{"observations": 0, "tag": "perf", "oldest": true, "count": 4}]"#,
                true,
            ),
        ] {
            let pieces = pieces(&driver, &looking, now, first, bound);
            let given: Vec<u64> = pieces.iter().flat_map(|piece| numbers(piece)).collect();
            let mut expected = added.clone();
            if !oldest {
                expected.reverse();
            }
            assert_eq!(given, expected, "bound {bound}, {first}: {pieces:?}");
        }
    }
}

// A note that says a text is cut asks for bytes the text has: a title too long for a line of a list is shortened, but
// where the text then fits, nothing is said to be left (oracle: a cut note names what is not yet given). Fails where a
// note says 0 bytes are left and asks from past the end.
#[test]
fn a_shortened_title_does_not_ask_for_a_rest_the_text_has_not() {
    let (dir, driver) = opened();
    let title = "长".repeat(200);
    let text = "Short enough to fit once the title is shortened.";
    observe(&dir, START, (&title, &[], "trial", text));
    let now = START + HOUR;
    for bound in (500..1200).step_by(5) {
        let result = look(
            &driver,
            &looking(|bounds| bounds.observations = bound),
            now,
            "trial",
            r#"[{"observations": 0}]"#,
        );
        let view = first_view(&result);
        assert!(!view.contains("Cut here, 0 more bytes"), "bound {bound}: {view}");
    }
}

// The view of the project's order gives its items that have not ended, but its root, in the order its free slots go to
// them, each with how it stands, then the project's slots: the walk from the root, each item before what it depends on,
// gives the item that uses the greeting, which waits for the greeting it depends on, the greeting, which runs, the
// farewell, on hold, the words it depends on, on hold by its hold, and an item outside the running scope; another
// project's item is left out. Fails where an item stands in another place than the walk gives it, says another
// standing, or another project's item is given.
#[test]
fn the_order_gives_the_projects_items_in_the_order_slots_go_to_them_each_with_how_it_stands() {
    let (_dir, mut driver) = opened();
    let root = home(&mut driver, "trial");
    let other = home(&mut driver, "other");
    let (x, _) = add(&mut driver, ("Use the greeting", "trial", "Use it."), &[root], &[]);
    let (a, _) = add(&mut driver, ("Write the greeting", "trial", "Greet."), &[x], &[]);
    let (b, _) = add(&mut driver, ("Write the farewell", "trial", "Part."), &[root], &[]);
    let (d, _) = add(
        &mut driver,
        ("Choose the farewell's words", "trial", "Words."),
        &[b],
        &[],
    );
    let (e, _) = add(&mut driver, ("Say thanks", "trial", "Thanks."), &[root], &[]);
    let (o, _) = add(&mut driver, ("Other work", "other", "Elsewhere."), &[other], &[]);
    driver.open_item(Time(START + S), x, &Actor::Owner).unwrap();
    driver.open_item(Time(START + S), b, &Actor::Owner).unwrap();
    let hold = driver::Asked::Item(store::ItemChange::Hold(Some("The words are not chosen".to_string())));
    change(&mut driver, START + 2 * S, "Wait for the words.", vec![(b, hold)]);
    let looking = looking(|_| {});
    let result = look(&driver, &looking, START + HOUR, "trial", r#"[{"order": 0}]"#);
    let view = first_view(&result);
    assert!(
        view.starts_with("The items of trial not ended, 5, in the order free slots go to them:"),
        "{view}"
    );
    in_order(
        view,
        &[
            format!("\n- {x} \"Use the greeting\": level 2; waits for items it depends on"),
            format!("\n- {a} \"Write the greeting\": level 2; holds a slot; "),
            format!("\n- {b} \"Write the farewell\": level 2; on hold: The words are not chosen"),
            format!(
                "\n- {d} \"Choose the farewell's words\": level 2; on hold by the hold of {b}: The words are not chosen"
            ),
            format!("\n- {e} \"Say thanks\": level 2; outside the running scope"),
            "\nSlots of trial: 10, ".to_string(),
        ],
    );
    for not in [o, root] {
        assert!(!view.contains(&format!("- {not} ")), "{not}: {view}");
    }
}

// The view of a layer gives what an item depends on in its order: each that has not ended with its place, flow, level and
// how it stands, as the project's order says it, one of another project among them with its project named; then each
// that has ended, with none. `layer` of 0 is the root's. Of an item that waits for items, one on hold by its own hold or
// by another's, and one outside the running scope, then a cancelled one and a merged one, in that order. Put in another
// order, the view follows it. Fails where an item stands in another place or says another standing, the cancelled or
// merged one has a place or is counted among those not ended, the item of another project is left out, the root is not
// found by 0, or the view does not follow an order made.
#[test]
fn the_layer_gives_what_an_item_depends_on_in_its_order_each_with_its_place_and_how_it_stands() {
    let (_dir, mut driver) = opened();
    let root = home(&mut driver, "trial");
    let other = home(&mut driver, "other");
    let (x, _) = add(&mut driver, ("Use the greeting", "trial", "Use it."), &[root], &[]);
    add(&mut driver, ("Write the greeting", "trial", "Greet."), &[x], &[]);
    let (b, _) = add(&mut driver, ("Write the farewell", "trial", "Part."), &[root], &[]);
    let (d, _) = add(
        &mut driver,
        ("Choose the farewell's words", "trial", "Words."),
        &[b],
        &[],
    );
    let (e, _) = add(&mut driver, ("Say thanks", "trial", "Thanks."), &[root], &[]);
    let (c, _) = add(&mut driver, ("Drop this", "trial", "Never."), &[root], &[]);
    let (m, _) = add(&mut driver, ("Ship it", "trial", "Shipped."), &[root], &[]);
    let (o, _) = add(&mut driver, ("Other work", "other", "Elsewhere."), &[other], &[]);
    let depends = driver::Asked::Item(store::ItemChange::DependsOn(o));
    change(
        &mut driver,
        START + S,
        "The root needs the other work.",
        vec![(root, depends)],
    );
    driver.open_item(Time(START + S), x, &Actor::Owner).unwrap();
    driver.open_item(Time(START + S), b, &Actor::Owner).unwrap();
    let hold = driver::Asked::Item(store::ItemChange::Hold(Some("The words are not chosen".to_string())));
    change(&mut driver, START + 2 * S, "Wait for the words.", vec![(b, hold)]);
    change(
        &mut driver,
        START + 3 * S,
        "Not wanted.",
        vec![(c, driver::Asked::Cancel), (m, driver::Asked::MergedOutside(559))],
    );
    let looking = looking(|_| {});
    for asked in [format!(r#"[{{"layer": {}}}]"#, root.0), r#"[{"layer": 0}]"#.to_string()] {
        let result = look(&driver, &looking, START + HOUR, "trial", &asked);
        let view = first_view(&result);
        let head = format!(
            "The items {root} \"Deliver trial\" depends on, in their order, 4 not ended; an item that has ended has no \
             place in it:"
        );
        assert!(view.starts_with(&head), "{view}");
        in_order(
            view,
            &[
                format!("\n1. {x} \"Use the greeting\": flow trial, level 2; waits for items it depends on"),
                format!("\n2. {b} \"Write the farewell\": flow trial, level 2; on hold: The words are not chosen"),
                format!("\n3. {e} \"Say thanks\": flow trial, level 2; outside the running scope"),
                format!("\n4. {o} \"Other work\", of other: flow trial, level 2; outside the running scope"),
                format!("\n- {c} \"Drop this\": flow trial, level 2; cancelled"),
                format!("\n- {m} \"Ship it\": flow trial, level 2; merged"),
            ],
        );
        assert!(
            !view.contains(&format!("{d} ")),
            "an item of the layer below is given: {view}"
        );
    }
    // The layer of an item: what is on hold with it says whose hold it is.
    let result = look(
        &driver,
        &looking,
        START + HOUR,
        "trial",
        &format!(r#"[{{"layer": {}}}]"#, b.0),
    );
    let view = first_view(&result);
    let held = format!(
        "\n1. {d} \"Choose the farewell's words\": flow trial, level 2; on hold by the hold of {b}: The words are not \
         chosen"
    );
    assert!(view.contains(&held), "{view}");
    // Put in another order, the layer follows: the order asked is the order given, the cancelled item still after.
    let (changed, _, _) = driver
        .order_layer(
            Time(START + 4 * S),
            Some("Others first."),
            &Actor::Owner,
            root,
            &[o, e, b, x],
        )
        .unwrap();
    assert!(!changed.is_empty());
    let result = look(&driver, &looking, START + HOUR, "trial", r#"[{"layer": 0}]"#);
    in_order(
        first_view(&result),
        &[
            format!("\n1. {o} "),
            format!("\n2. {e} "),
            format!("\n3. {b} "),
            format!("\n4. {x} "),
            format!("\n- {c} "),
            format!("\n- {m} "),
        ],
    );
}

// A layer of an item that is not one of the project's, or of an item that is not there, is not given, and says whose
// layer it was asked of; past the view's bound it is cut at a line, and says how many lines are left out. Fails where
// another project's layer is read, or where the view passes its bound or leaves lines out unsaid.
#[test]
fn a_layer_of_an_item_not_of_the_project_is_not_given_and_one_past_the_bound_says_what_is_left_out() {
    let (_dir, mut driver) = opened();
    let root = home(&mut driver, "trial");
    let other = home(&mut driver, "other");
    for n in 0..4 {
        add(
            &mut driver,
            (&format!("Write part {n}"), "trial", "A part."),
            &[root],
            &[],
        );
    }
    let all = looking(|_| {});
    let unknown = "is no item of trial: the layer of an item is read of your project's items.";
    let result = look(
        &driver,
        &all,
        START + HOUR,
        "trial",
        &format!(r#"[{{"layer": {}}}]"#, other.0),
    );
    assert_eq!(
        first_view(&result),
        format!("{other} \"Deliver other\", of other {unknown}")
    );
    let result = look(&driver, &all, START + HOUR, "trial", r#"[{"layer": 9999}]"#);
    assert_eq!(
        first_view(&result),
        format!("{} \"not known\" {unknown}", ItemNumber(9999))
    );
    let bound = 330;
    let looking = looking(|bounds| bounds.layer = bound);
    let result = look(
        &driver,
        &looking,
        START + HOUR,
        "trial",
        &format!(r#"[{{"layer": {}}}]"#, root.0),
    );
    let view = first_view(&result);
    assert!(view.len() <= bound, "{} bytes: {view}", view.len());
    assert!(view.contains(" 4 not ended"), "{view}");
    let left = (view.lines().last())
        .and_then(|line| line.strip_prefix("(Lines left out past the view's bound: "))
        .and_then(|rest| rest.strip_suffix(".)"))
        .and_then(|count| count.parse::<usize>().ok())
        .expect("the last line says how many are left out");
    let given = view.lines().filter(|line| line.contains(". #")).count();
    assert!(given > 0 && left > 0, "{view}");
    assert_eq!(given + left, 4, "{view}");
}

// An order changed moves the item among what its parent depends on, first, last or before another, and the view gives
// the items in the order the change left. Fails where a move leaves the item where it was, or puts it elsewhere.
#[test]
fn an_order_changed_moves_the_item_among_its_siblings_and_the_view_follows_it() {
    let (_dir, mut driver) = opened();
    let root = home(&mut driver, "trial");
    let items: Vec<ItemNumber> = (0..3)
        .map(|n| {
            add(
                &mut driver,
                (&format!("Write part {n}"), "trial", "A part."),
                &[root],
                &[],
            )
            .0
        })
        .collect();
    let looking = looking(|_| {});
    let order = |driver: &driver::Driver| -> Vec<String> {
        let result = look(driver, &looking, START + HOUR, "trial", r#"[{"order": 0}]"#);
        (entries(first_view(&result)).into_iter())
            .filter_map(|line| {
                line.strip_prefix("- ")
                    .and_then(|rest| rest.split(' ').next())
                    .map(str::to_string)
            })
            .collect()
    };
    let named = |items: &[ItemNumber]| -> Vec<String> { items.iter().map(ToString::to_string).collect() };
    assert_eq!(order(&driver), named(&items), "a new item goes last");
    let moved = |to: store::Place| driver::Asked::Item(store::ItemChange::Order { item: items[2], to });
    change(
        &mut driver,
        START + S,
        "The last part first.",
        vec![(root, moved(store::Place::First))],
    );
    assert_eq!(order(&driver), named(&[items[2], items[0], items[1]]));
    let before = store::Place::Before(items[1]);
    change(
        &mut driver,
        START + 2 * S,
        "Between the others.",
        vec![(root, moved(before))],
    );
    assert_eq!(order(&driver), named(&[items[0], items[2], items[1]]));
    change(
        &mut driver,
        START + 3 * S,
        "Last again.",
        vec![(root, moved(store::Place::Last))],
    );
    assert_eq!(order(&driver), named(&items));
}

// The order past the view's bound is cut at a line, and says how many lines are left out. Fails where the view passes
// its bound or leaves lines out unsaid.
#[test]
fn the_order_past_its_bound_says_how_many_lines_are_left_out() {
    let (_dir, mut driver) = opened();
    let root = home(&mut driver, "trial");
    // Four items past a bound that holds about two of their lines: each add reads every item again, so a few items and
    // a bound of the view's own make the cut as many would.
    for n in 0..4 {
        add(
            &mut driver,
            (&format!("Write part {n}"), "trial", "A part."),
            &[root],
            &[],
        );
    }
    let bound = 250;
    let looking = looking(|bounds| bounds.order = bound);
    let result = look(&driver, &looking, START + HOUR, "trial", r#"[{"order": 0}]"#);
    let view = first_view(&result);
    assert!(view.len() <= bound, "{} bytes: {view}", view.len());
    assert!(view.starts_with("The items of trial not ended, 4, "), "{view}");
    let left = (view.lines().last())
        .and_then(|line| line.strip_prefix("(Lines left out past the view's bound: "))
        .and_then(|rest| rest.strip_suffix(".)"))
        .and_then(|count| count.parse::<usize>().ok())
        .expect("the last line says how many are left out");
    let given = entries(view).len();
    assert!(given > 0, "the view is cut after a line of an item: {view}");
    // Every item's line, of which some were given, and the line of the slots.
    assert_eq!(given + left, 4 + 1, "{view}");
}

// A work the driver stopped for a fault stays in the project's order and in its parent's layer, shown as stuck with
// why, and no longer as running. Fails where it is left out, or said to run.
#[test]
fn a_work_at_fault_is_shown_stuck_in_the_order_and_in_its_layer() {
    let (dir, mut driver) = opened();
    let root = home(&mut driver, "trial");
    let (item, work) = add(&mut driver, ("Write the greeting", "trial", "Greet."), &[root], &[]);
    // Another save adds a pull while the driver still holds the earlier records, so that the driver's pause of the work
    // fails against the store and it stops the work.
    let mut store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let mut saved = store.load(work).unwrap();
    let pulled = engine::Event::Pulled {
        number: 42,
        url: "https://example.test/pull/42".to_string(),
    };
    engine::handle(
        driver.work(work).unwrap().flow,
        &mut saved,
        Time(START + S).into(),
        pulled,
    )
    .unwrap();
    store.save(work, &saved).unwrap();
    let refused = store::Fault::Diverged {
        table: "pulls",
        entry: store::Entry::At(saved.pulls.last().unwrap().at),
        how: store::Divergence::Missing,
    };
    driver.pause_unsaved(Time(START + S), work, &refused, "trial").unwrap();
    assert!(driver.fault_hold(work).is_some(), "the driver stopped the work");

    let looking = looking(|_| {});
    let result = look(&driver, &looking, START + HOUR, "trial", r#"[{"order": 0}]"#);
    let view = first_view(&result);
    let line = view
        .lines()
        .find(|line| line.contains("Write the greeting"))
        .expect("the work is in the order");
    assert!(
        line.contains("cannot go on") && !line.contains("runs, holding"),
        "{view}"
    );
    let layer = web::plan::Layer::of(&driver, root.0, 1).expect("the root has a layer");
    let standing = &layer
        .items
        .iter()
        .find(|row| row.item == item.0)
        .expect("the item")
        .standing;
    assert!(
        matches!(standing, web::plan::LayerStanding::Stuck { .. }),
        "{standing:?}"
    );
}

// A search finds a text, whatever its case, in the titles of the project's items not ended, the blocks people write,
// the reasons given, the talks and the project's observations waiting to be taken in, whether never taken in or
// previously taken in by a cancelled item. Each match gives one line with the text around it. It searches
// ended items when asked for every item. For another project, it searches only titles and backgrounds.
// Fails where a place is missed, an ended item or another project's talk is searched unasked, or the total is wrong.
#[test]
fn a_search_finds_a_text_in_the_projects_items_talks_reasons_and_observations_and_another_projects_titles() {
    let (dir, mut driver) = opened();
    let root = home(&mut driver, "trial");
    let other = home(&mut driver, "other");
    let request = "Greet the user with a greeting, a short greeting.";
    let (a, a_work) = add(&mut driver, ("Write the greeting", "trial", request), &[root], &[]);
    let tag = driver::Asked::Item(store::ItemChange::Tagged("words".to_string()));
    change(&mut driver, START + S, "The greeting must be plain.", vec![(a, tag)]);
    let talked = |text: &str| engine::Event::Talked {
        to: work::talk::Who::Architect,
        who: work::talk::Who::Owner,
        after: 0,
        text: text.to_string(),
    };
    happened(&mut driver, START + 2 * S, a_work, talked("Is the greeting too long?"));
    let (c, _) = add(&mut driver, ("Drop the old greeting", "trial", "Old."), &[root], &[]);
    let o = observe(
        &dir,
        START,
        ("Greeting cut", &[], "trial", "The greeting is cut at 80 characters."),
    );
    let previous = observe(
        &dir,
        START + S,
        ("Greeting again", &[], "trial", "A greeting needs a second look."),
    );
    let observations = Observations::open(dir.path().join("store.sqlite")).unwrap();
    assert_eq!(
        observations.change(
            "The old item takes it in.",
            &[(previous, ObservationChange::TakenIn(c))],
            Time(START + 2 * S),
        ),
        Ok(Ok(vec![true]))
    );
    change(
        &mut driver,
        START + 3 * S,
        "Not needed.",
        vec![(c, driver::Asked::Cancel)],
    );
    let (b, b_work) = add(&mut driver, ("Show the greeting", "other", "Show it."), &[other], &[]);
    happened(&mut driver, START + 4 * S, b_work, talked("A greeting kept secret."));
    let looking = looking(|_| {});
    let now = START + HOUR;
    let result = look(&driver, &looking, now, "trial", r#"[{"search": "GREETING"}]"#);
    let view = first_view(&result);
    let scope = "the items of trial not ended, their talks and the observations of trial no item has taken in";
    assert!(
        view.starts_with(&format!("Matches of \"GREETING\" in {scope}, 8 in all:")),
        "{view}"
    );
    let named = format!("{a} \"Write the greeting\"");
    in_order(
        view,
        &[
            format!("\n- {named}, title: Write the «greeting»"),
            format!(
                "\n- {named}, `request`: Greet the user with a «greeting», a short greeting. (more mentions in it: 1)"
            ),
            format!("\n- {named}, reason of "),
            ": The «greeting» must be plain.".to_string(),
            format!("\n- {named}, talk message 1: Is the «greeting» too long?"),
            format!("\n- O{previous} \"Greeting again\", title: «Greeting» again"),
            format!("\n- O{previous} \"Greeting again\", text: A «greeting» needs a second look"),
            format!("\n- O{o} \"Greeting cut\", title: «Greeting» cut"),
            format!("\n- O{o} \"Greeting cut\", text: The «greeting» is cut"),
        ],
    );
    assert!(!view.contains(&c.to_string()) && !view.contains("secret"), "{view}");
    let result = look(
        &driver,
        &looking,
        now,
        "trial",
        r#"[{"search": "greeting", "ended": true}]"#,
    );
    let view = first_view(&result);
    assert!(
        view.contains(", 9 in all:") && view.contains(&format!("- {c} \"Drop the old greeting\", title")),
        "{view}"
    );
    let result = look(
        &driver,
        &looking,
        now,
        "trial",
        r#"[{"search": "greeting", "project": "other"}]"#,
    );
    let view = first_view(&result);
    let scope = "the titles and backgrounds of the items of other not ended";
    assert!(
        view.starts_with(&format!("Matches of \"greeting\" in {scope}, 1 in all:")),
        "{view}"
    );
    assert!(
        view.contains(&format!("- {b} \"Show the greeting\", of other, title: ")),
        "{view}"
    );
    assert!(!view.contains("secret"), "{view}");
    let result = look(
        &driver,
        &looking,
        now,
        "trial",
        r#"[{"search": "greeting", "project": "nowhere"}]"#,
    );
    assert!(
        result.ends_with("Not given: no item is of the project nowhere."),
        "{result}"
    );
}

// A search past its bound is cut at a line, says how many matches it found in all and how many are left out. Fails
// where the view passes its bound, or the total or the count left out is wrong.
#[test]
fn a_search_past_its_bound_says_its_total_and_how_many_matches_are_left_out() {
    let (_dir, mut driver) = opened();
    let root = home(&mut driver, "trial");
    // Six matches past a bound that holds about four of their lines: each add reads every item again, so a few items
    // and a bound of the view's own make the cut as many would.
    for n in 0..6 {
        add(
            &mut driver,
            (&format!("Write greeting {n}"), "trial", "Plain."),
            &[root],
            &[],
        );
    }
    let bound = 400;
    let looking = looking(|bounds| bounds.search = bound);
    let result = look(&driver, &looking, START + HOUR, "trial", r#"[{"search": "greeting"}]"#);
    let view = first_view(&result);
    assert!(view.len() <= bound, "{} bytes: {view}", view.len());
    assert!(
        view.lines().next().is_some_and(|head| head.ends_with(", 6 in all:")),
        "{view}"
    );
    let given = entries(view).len();
    assert!(given > 0, "the view is cut after a line of a match: {view}");
    let left = format!("(Matches left out: {}; narrow the search.)", 6 - given);
    assert!(view.trim_end().ends_with(&left), "{view}");
}

// The observations of the project no item has taken in are given newest first, each with its tags, who reported it,
// when, and its first three lines, saying how many more it has and how to read it whole; one taken in, one of another
// project and one of another tag are not given; one asked by its number is given whole, with the item that took it in;
// and keys one view does not take with its value are refused. Fails where a taken-in or another project's observation
// is listed, a long text is given whole in the list, or an observation asked by number is cut or missing.
#[test]
fn the_observations_no_item_took_in_are_listed_newest_first_and_one_asked_by_number_is_given_whole() {
    let (dir, mut driver) = opened();
    let root = home(&mut driver, "trial");
    let (a, _) = add(&mut driver, ("Write the greeting", "trial", "Greet."), &[root], &[]);
    let text = "Line one.\nLine two.\nLine three.\nLine four.\nLine five.";
    let slow = observe(&dir, START, ("Slow step", &["perf"], "trial", text));
    let taken = observe(&dir, START + S, ("Docs gap", &["docs"], "trial", "A gap."));
    let elsewhere = observe(&dir, START + 2 * S, ("Other", &["perf"], "other", "Not ours."));
    let later = observe(
        &dir,
        START + 3 * S,
        ("Second slow step", &["perf"], "trial", "Slow again."),
    );
    let observations = Observations::open(dir.path().join("store.sqlite")).unwrap();
    let took = [(taken, ObservationChange::TakenIn(a))];
    observations
        .change("The item holds it.", &took, Time(START + 4 * S))
        .unwrap()
        .unwrap();
    let looking = looking(|_| {});
    let now = START + HOUR;
    let result = look(&driver, &looking, now, "trial", r#"[{"observations": 0}]"#);
    let view = first_view(&result);
    assert!(
        view.starts_with("Observations of trial no item has taken in, newest first, 2:\n"),
        "{view}"
    );
    in_order(
        view,
        &[
            format!("\n- O{later} \"Second slow step\": tags perf; reported by the project trial at "),
            "\n  Slow again.".to_string(),
            format!("\n- O{slow} \"Slow step\": tags perf; reported by the project trial at "),
            "\n  Line one.\n  Line two.\n  Line three.\n  Line four.\n  Line five.".to_string(),
        ],
    );
    assert!(!view.contains(&format!("O{taken} ")), "{view}");
    assert!(!view.contains(&format!("O{elsewhere} ")), "{view}");
    let result = look(
        &driver,
        &looking,
        now,
        "trial",
        r#"[{"observations": 0, "tag": "docs"}]"#,
    );
    let view = first_view(&result);
    assert_eq!(
        view,
        "No observation of trial, tagged docs stands that no item has taken in."
    );
    let result = look(
        &driver,
        &looking,
        now,
        "trial",
        &format!(r#"[{{"observations": {slow}}}]"#),
    );
    let view = first_view(&result);
    let head = format!("O{slow} \"Slow step\": of trial, tags perf; reported by the project trial at ");
    assert!(view.starts_with(&head), "{view}");
    assert!(
        view.ends_with(&format!("; taken in by no item; {} bytes:\n{text}", text.len())),
        "{view}"
    );
    let result = look(
        &driver,
        &looking,
        now,
        "trial",
        &format!(r#"[{{"observations": {taken}}}]"#),
    );
    assert!(
        first_view(&result).contains(&format!("; taken in by {a} \"Write the greeting\";")),
        "{result}"
    );
    let result = look(&driver, &looking, now, "trial", r#"[{"observations": 99}]"#);
    assert!(result.ends_with("Not given: there is no observation O99."), "{result}");
    let input = format!(r#"[{{"observations": {slow}, "tag": "perf"}}]"#);
    let result = look(&driver, &looking, now, "trial", &input);
    let refused = format!("Not given: `tag` is not taken with `observations` of {slow}.");
    assert!(result.ends_with(&refused), "{result}");
}

// The list and detail agree after cancellation, reopening and taking in by another item. The detail names the
// cancelled item so the architect can see who took the observation in before it became available again.
#[test]
fn a_look_distinguishes_a_cancelled_taking_item_from_current_ownership() {
    let (dir, mut driver) = opened();
    let root = home(&mut driver, "trial");
    let (original, original_work) = add(&mut driver, ("Original fix", "trial", "Fix it."), &[root], &[]);
    let (replacement, _) = add(&mut driver, ("New fix", "trial", "Fix it."), &[root], &[]);
    let number = observe(&dir, START + S, ("Docs gap", &[], "trial", "A gap."));
    let observations = Observations::open(dir.path().join("store.sqlite")).unwrap();
    assert_eq!(
        observations.change(
            "The original item takes it in.",
            &[(number, ObservationChange::TakenIn(original))],
            Time(START + 2 * S),
        ),
        Ok(Ok(vec![true]))
    );
    let looking = looking(|_| {});
    let now = START + HOUR;
    let list = r#"[{"observations": 0}]"#;
    let detail = format!(r#"[{{"observations": {number}}}]"#);
    let listed = |driver: &driver::Driver| {
        look(driver, &looking, now, "trial", list).contains(&format!("O{number} \"Docs gap\""))
    };

    change(
        &mut driver,
        START + 3 * S,
        "The original fix is dropped.",
        vec![(original, driver::Asked::Cancel)],
    );
    assert!(listed(&driver), "O{number} is available to take in again");
    let result = look(&driver, &looking, now, "trial", &detail);
    assert!(
        first_view(&result).contains(&format!(
            "; taken in by no item (taken in by {original} \"Original fix\", cancelled);"
        )),
        "{result}"
    );

    happened(&mut driver, START + 3 * S, original_work, engine::Event::Released);
    change(
        &mut driver,
        START + 4 * S,
        "The original fix is back.",
        vec![(original, driver::Asked::Reopen)],
    );
    assert!(!listed(&driver), "O{number} belongs to the reopened item");
    let result = look(&driver, &looking, now, "trial", &detail);
    assert!(
        first_view(&result).contains(&format!("; taken in by {original} \"Original fix\";")),
        "{result}"
    );

    change(
        &mut driver,
        START + 5 * S,
        "A different item will fix it.",
        vec![(original, driver::Asked::Cancel)],
    );
    assert_eq!(
        observations.change(
            "The new item takes it in.",
            &[(number, ObservationChange::TakenIn(replacement))],
            Time(START + 6 * S),
        ),
        Ok(Ok(vec![true]))
    );
    assert!(!listed(&driver), "O{number} belongs to the new item");
    let result = look(&driver, &looking, now, "trial", &detail);
    assert!(
        first_view(&result).contains(&format!("; taken in by {replacement} \"New fix\";")),
        "{result}"
    );
}

// The observations past the view's bound are cut at an entry, and the note asks for the rest from the number of the
// first left out: asked by the notes in turn, the pieces give every observation once, newest first. Fails where a piece
// passes the bound, or an observation is lost or given twice between pieces.
#[test]
fn the_observations_past_their_bound_go_on_from_the_first_left_out_and_give_each_once() {
    let (dir, driver) = opened();
    let added: Vec<u64> = (0..40)
        .map(|n| {
            observe(
                &dir,
                START + n * S,
                (&format!("Finding {n}"), &[], "trial", "One line."),
            )
        })
        .collect();
    let bound = 1500;
    let looking = looking(|bounds| bounds.observations = bound);
    let pieces = pieces(&driver, &looking, START + HOUR, r#"[{"observations": 0}]"#, bound);
    assert!(pieces.len() > 2, "{pieces:?}");
    let given: Vec<u64> = (pieces.iter())
        .flat_map(|piece| entries(piece))
        .map(|line| {
            let number = line.strip_prefix("- O").and_then(|rest| rest.split(' ').next());
            number
                .and_then(|number| number.parse().ok())
                .expect("an observation's number")
        })
        .collect();
    let newest_first: Vec<u64> = added.into_iter().rev().collect();
    assert_eq!(given, newest_first);
}

// The observations no item has taken in are given oldest first where `oldest` is asked, of one tag where one is named,
// and `after` leaves out those numbered at most that number, so that a second ask passes over what the first left: one
// taken in or of another project is not given, and `after` without `oldest` and `to` with `oldest` are refused saying
// what they lack. Fails where the list runs newest first, `after` gives a number it was told to pass, a taken-in or
// another project's observation is given, or a refusal does not name `oldest`.
#[test]
fn the_observations_are_listed_oldest_first_from_after_a_number_and_a_refusal_names_what_is_lacking() {
    let (dir, mut driver) = opened();
    let root = home(&mut driver, "trial");
    let (a, _) = add(&mut driver, ("Write the greeting", "trial", "Greet."), &[root], &[]);
    let first = observe(&dir, START, ("First step", &["perf"], "trial", "One."));
    let taken = observe(&dir, START + S, ("Docs gap", &["docs"], "trial", "A gap."));
    let elsewhere = observe(&dir, START + 2 * S, ("Other", &["perf"], "other", "Not ours."));
    let second = observe(&dir, START + 3 * S, ("Second step", &["perf"], "trial", "Two."));
    let third = observe(&dir, START + 4 * S, ("Third step", &["docs"], "trial", "Three."));
    let observations = Observations::open(dir.path().join("store.sqlite")).unwrap();
    let took = [(taken, ObservationChange::TakenIn(a))];
    observations
        .change("The item holds it.", &took, Time(START + 5 * S))
        .unwrap()
        .unwrap();
    let looking = looking(|_| {});
    let now = START + HOUR;
    let result = look(
        &driver,
        &looking,
        now,
        "trial",
        r#"[{"observations": 0, "oldest": true}]"#,
    );
    let view = first_view(&result);
    assert!(
        view.starts_with("Observations of trial no item has taken in, oldest first, 3:\n"),
        "{view}"
    );
    in_order(
        view,
        &[
            format!("\n- O{first} \"First step\""),
            format!("\n- O{second} \"Second step\""),
            format!("\n- O{third} \"Third step\""),
        ],
    );
    assert!(
        !view.contains(&format!("O{taken} ")) && !view.contains(&format!("O{elsewhere} ")),
        "{view}"
    );
    // A second ask from the first's number passes it over.
    let input = format!(r#"[{{"observations": 0, "oldest": true, "after": {first}}}]"#);
    let result = look(&driver, &looking, now, "trial", &input);
    let view = first_view(&result);
    assert!(!view.contains(&format!("O{first} ")), "{view}");
    in_order(view, &[format!("\n- O{second} "), format!("\n- O{third} ")]);
    let input = r#"[{"observations": 0, "oldest": true, "tag": "docs"}]"#;
    let result = look(&driver, &looking, now, "trial", input);
    let view = first_view(&result);
    assert!(view.contains(&format!("O{third} ")), "{view}");
    assert!(
        !view.contains(&format!("O{first} ")) && !view.contains(&format!("O{second} ")),
        "{view}"
    );
    // Past the last number, none stands.
    let input = format!(r#"[{{"observations": 0, "oldest": true, "after": {third}}}]"#);
    let result = look(&driver, &looking, now, "trial", &input);
    assert_eq!(
        first_view(&result),
        "No observation of trial stands that no item has taken in."
    );
    let result = look(&driver, &looking, now, "trial", r#"[{"observations": 0, "after": 3}]"#);
    assert!(
        result.ends_with("Not given: `observations` takes no `after` without `oldest`."),
        "{result}"
    );
    let input = r#"[{"observations": 0, "oldest": true, "to": 3}]"#;
    let result = look(&driver, &looking, now, "trial", input);
    assert!(
        result.ends_with("Not given: `observations` takes no `to` with `oldest`."),
        "{result}"
    );
    let input = format!(r#"[{{"observations": {first}, "oldest": true}}]"#);
    let result = look(&driver, &looking, now, "trial", &input);
    let refused = format!("Not given: `oldest` is not taken with `observations` of {first}.");
    assert!(result.ends_with(&refused), "{result}");
    let result = look(&driver, &looking, now, "trial", r#"[{"observations": 0, "oldest": 1}]"#);
    assert!(
        result.ends_with("Not given: `oldest` holds 1, which it does not take."),
        "{result}"
    );
}

// The oldest observations past the view's bound are cut at an entry, and the note asks for the rest after the last
// given: asked by the notes in turn, the pieces give every observation once, oldest first. Fails where a piece passes
// the bound, or an observation is lost or given twice between pieces.
#[test]
fn the_oldest_observations_past_their_bound_go_on_after_the_last_given_and_give_each_once() {
    let (dir, driver) = opened();
    let added: Vec<u64> = (0..40)
        .map(|n| {
            observe(
                &dir,
                START + n * S,
                (&format!("Finding {n}"), &[], "trial", "One line."),
            )
        })
        .collect();
    let bound = 1500;
    let looking = looking(|bounds| bounds.observations = bound);
    let input = r#"[{"observations": 0, "oldest": true}]"#;
    let pieces = pieces(&driver, &looking, START + HOUR, input, bound);
    assert!(pieces.len() > 2, "{pieces:?}");
    let given: Vec<u64> = (pieces.iter())
        .flat_map(|piece| entries(piece))
        .map(|line| {
            let number = line.strip_prefix("- O").and_then(|rest| rest.split(' ').next());
            number
                .and_then(|number| number.parse().ok())
                .expect("an observation's number")
        })
        .collect();
    assert_eq!(given, added);
}

/// The numbers of the observations a view of the list gives, in its order.
fn numbers(view: &str) -> Vec<u64> {
    (entries(view).iter())
        .filter_map(|line| line.strip_prefix("- O")?.split(' ').next()?.parse().ok())
        .collect()
}

// A list of observations asked with `count` gives at most that many, each with its whole text however long its line,
// and asks for the ones after them; a count that does not fit one piece is asked on for what is left of it. Fails
// where a text is cut, more than the count is given, or one is lost or given twice.
#[test]
fn the_observations_are_given_whole_and_at_most_as_many_as_asked() {
    let (dir, driver) = opened();
    let text = format!("A finding told in one long line, {}that ends here.", "word ".repeat(60));
    let added: Vec<u64> = (0..12)
        .map(|n| observe(&dir, START + n * S, (&format!("Finding {n}"), &[], "trial", &text)))
        .collect();
    let now = START + HOUR;
    let input = r#"[{"observations": 0, "oldest": true, "count": 2}]"#;
    let result = look(&driver, &looking(|_| {}), now, "trial", input);
    let view = first_view(&result);
    assert_eq!(numbers(view), added[..2], "{view}");
    assert_eq!(view.matches(&text).count(), 2, "{view}");
    let next = (view.lines().last()).and_then(asked_in).expect("the rest is asked");
    let result = look(&driver, &looking(|_| {}), now, "trial", &next);
    assert_eq!(numbers(first_view(&result)), added[2..4], "{result}");

    // Room for two entries or so: a count of five takes several pieces, and the list goes on past it.
    let bound = 1200;
    let looking = looking(|bounds| bounds.observations = bound);
    for first in [
        r#"[{"observations": 0, "oldest": true, "count": 5}]"#,
        r#"[{"observations": 0, "count": 5}]"#,
    ] {
        let pieces = pieces(&driver, &looking, now, first, bound);
        let given: Vec<u64> = pieces.iter().flat_map(|piece| numbers(piece)).collect();
        // Until the five are given, each continuation asks for what is left of them.
        let mut so_far = 0;
        for piece in &pieces {
            so_far += numbers(piece).len();
            if so_far >= 5 {
                assert_eq!(so_far, 5, "{pieces:?}");
                break;
            }
            let next = (piece.lines().last()).and_then(asked_in).expect("the rest is asked");
            let next: Value = serde_json::from_str(&next).expect("a request");
            assert_eq!(next[0]["count"], 5 - so_far, "{pieces:?}");
        }
        let mut expected = added.clone();
        if !first.contains("oldest") {
            expected.reverse();
        }
        assert_eq!(given, expected, "{pieces:?}");
        assert!(pieces.iter().all(|piece| piece.contains(&text)), "{pieces:?}");
    }
    let result = look(&driver, &looking, now, "trial", r#"[{"observations": 0, "count": 0}]"#);
    assert!(
        result.ends_with("Not given: `count` holds 0, which it does not take."),
        "{result}"
    );
    let input = format!(r#"[{{"observations": {}, "count": 1}}]"#, added[0]);
    let result = look(&driver, &looking, now, "trial", &input);
    let refused = format!("Not given: `count` is not taken with `observations` of {}.", added[0]);
    assert!(result.ends_with(&refused), "{result}");
}

// An observation that alone does not fit the list is cut there, says the view that gives the rest of its text, and
// the list goes on after it. Fails where the piece passes the bound, the text is not made whole by the two, or the list
// does not advance.
#[test]
fn an_observation_past_the_lists_bound_says_how_to_read_the_rest_and_the_list_goes_on() {
    let (dir, driver) = opened();
    let short = observe(&dir, START, ("Short", &[], "trial", "Short."));
    let text: String = (0..100).map(|n| format!("Line {n:03} of a long finding.\n")).collect();
    let long = observe(&dir, START + S, ("Long", &[], "trial", text.trim_end()));
    let now = START + HOUR;
    let bound = 1200;
    let looking = looking(|bounds| bounds.observations = bound);
    let result = look(&driver, &looking, now, "trial", r#"[{"observations": 0}]"#);
    let view = first_view(&result);
    assert!(view.len() <= bound, "{} bytes: {view}", view.len());
    assert_eq!(numbers(view), [long], "{view}");
    let asks: Vec<String> = view.lines().filter_map(asked_in).collect();
    let [rest, list] = asks.as_slice() else {
        panic!("the rest of the text and of the list are asked: {view}");
    };
    let rest: Value = serde_json::from_str(rest).expect("a request");
    let from = usize::try_from(rest[0]["from"].as_u64().expect("a byte")).expect("a byte");
    assert!(from > 0, "{rest}");
    let given: String = (view.lines())
        .filter_map(|line| line.strip_prefix("  "))
        .collect::<Vec<_>>()
        .join("\n");
    assert_eq!(given, text[..from].trim_end(), "{view}");
    let result = look(&driver, &looking, now, "trial", list);
    assert_eq!(numbers(first_view(&result)), [short], "{result}");
}

// An observation an item of another project took in is given with that item and its project. Fails where the take-in is
// refused, or the view names no item or not whose it is.
#[test]
fn an_observation_taken_in_by_another_projects_item_names_the_item_and_its_project() {
    let (dir, mut driver) = opened();
    home(&mut driver, "trial");
    let other = home(&mut driver, "other");
    let (theirs, _) = add(&mut driver, ("Their fix", "other", "Fix it."), &[other], &[]);
    let number = observe(&dir, START + S, ("Docs gap", &[], "trial", "A gap."));
    let observations = Observations::open(dir.path().join("store.sqlite")).unwrap();
    assert_eq!(
        observations.change(
            "Their item takes it up.",
            &[(number, ObservationChange::TakenIn(theirs))],
            Time(START + 2 * S),
        ),
        Ok(Ok(vec![true]))
    );
    let input = format!(r#"[{{"observations": {number}}}]"#);
    let result = look(&driver, &looking(|_| {}), START + HOUR, "trial", &input);
    assert!(
        first_view(&result).contains(&format!("; taken in by {theirs} \"Their fix\", of other")),
        "{result}"
    );
}

// Each piece of a long observation names the cancelled item, even when its title would fill the view. The pieces
// stay within the bound and each continuation gives more of the text.
#[test]
fn one_observation_past_its_bound_is_given_in_pieces_that_make_its_text_whole() {
    let (dir, mut driver) = opened();
    let root = home(&mut driver, "trial");
    let title = format!("Original{}", "é".repeat(8111));
    assert!(service::title_fits(&title, 1).is_ok());
    let (item, _) = add(&mut driver, (&title, "trial", "Fix it."), &[root], &[]);
    let text: String = (1..=800)
        .map(|n| format!("Line {n:02} of a long finding, which is cut into pieces.\n"))
        .collect();
    let text = format!("界{}", text.trim_end());
    let number = observe(&dir, START + S, ("Long finding", &["size"], "trial", &text));
    let observations = Observations::open(dir.path().join("store.sqlite")).unwrap();
    assert_eq!(
        observations.change(
            "The item takes it in.",
            &[(number, ObservationChange::TakenIn(item))],
            Time(START + 2 * S),
        ),
        Ok(Ok(vec![true]))
    );
    change(
        &mut driver,
        START + 3 * S,
        "The original fix is dropped.",
        vec![(item, driver::Asked::Cancel)],
    );
    let now = START + HOUR;
    let bytes = text.len();
    let first = format!(r#"[{{"observations": {number}}}]"#);
    let one_body_byte = room_for_one_body_byte(&driver, now, number, &text);

    for bound in [16_384, one_body_byte] {
        let looking = looking(|bounds| bounds.observations = bound);
        let pieces = pieces(&driver, &looking, now, &first, bound);
        assert!(pieces.len() > 2);
        assert!(pieces[0].contains("…\", cancelled);"), "the first heading is shortened");
        for piece in &pieces {
            let head = piece.lines().next().expect("a head");
            assert!(
                head.contains(&format!("; taken in by no item (taken in by {item} \"Original")),
                "{head}"
            );
            assert!(
                head.starts_with(&format!(
                    "O{number} \"Long finding\": of trial, tags size; reported by the project trial at \
                     2026-11-10T00:00:01Z (59m 59s ago);"
                )),
                "{head}"
            );
            assert!(head.ends_with(&format!("\", cancelled); {bytes} bytes:")), "{head}");
        }
        assert_eq!(observation_body(&pieces), text);
    }

    // With no taking title to preview, the UTF-8 reservation itself must leave room for the first character.
    let text = "界".repeat(400);
    let title = "Finding".repeat(100);
    let number = observe(&dir, START + 4 * S, (&title, &[], "trial", &text));
    let bound = room_for_one_body_byte(&driver, now, number, &text);
    let first = format!(r#"[{{"observations": {number}}}]"#);
    let looking = looking(|bounds| bounds.observations = bound);
    let pieces = pieces(&driver, &looking, now, &first, bound);
    assert!(pieces.len() > 1);
    assert!(pieces[0].starts_with(&format!("O{number} \"…\"")));
    assert_eq!(observation_body(&pieces), text);
}

/// The full heading and largest cut note leave one byte after their line breaks.
fn room_for_one_body_byte(driver: &driver::Driver, now: u64, number: u64, text: &str) -> usize {
    let request = format!(r#"[{{"observations": {number}}}]"#);
    let uncut = looking(|bounds| bounds.observations = 65_536);
    let result = look(driver, &uncut, now, "trial", &request);
    let (head, body) = first_view(&result).split_once('\n').expect("the full heading and body");
    assert_eq!(body, text);
    let bytes = text.len();
    let ask = serde_json::json!({ "observations": number, "from": bytes });
    let note = format!("(Cut here, {bytes} more bytes: ask `{ask}`.)");
    head.len() + note.len() + 2 + 1
}

/// Reassemble a paginated body, checking the next byte after each piece.
fn observation_body(pieces: &[String]) -> String {
    let mut whole = String::new();
    for piece in pieces {
        let (_, body) = piece.split_once('\n').expect("a head");
        let body = if body.starts_with("(1 more lines not given,") {
            body.split_once('\n').expect("a bound notice and body").1
        } else {
            body
        };
        let body = body.rsplit_once("\n(Cut here, ").map_or(body, |(body, _)| body);
        assert!(!body.is_empty(), "every piece advances");
        whole.push_str(body);
        if let Some(next) = asked_in(piece) {
            let next: Value = serde_json::from_str(&next).expect("a continuation request");
            assert_eq!(next[0]["from"], serde_json::json!(whole.len()));
        }
    }
    whole
}

// A crowded detail keeps the cancelled taking item and marks each omitted field. The same view alone restores the
// metadata if it fits. If it still cannot fit, the detail gives the standalone bound. If even the shortened detail
// cannot fit with a body character, it gives only the bound and no continuation.
#[test]
fn an_observation_detail_says_when_asking_alone_recovers_omitted_fields() {
    let (dir, mut driver) = opened();
    let root = home(&mut driver, "trial");
    let taking_title = "Original fix";
    let (item, _) = add(&mut driver, (taking_title, "trial", "Fix it."), &[root], &[]);
    let first = observe(&dir, START, ("Earlier detail", &[], "trial", &"x".repeat(3200)));
    let title = "Finding".repeat(540);
    let body = "界 gap.";
    let number = observe(&dir, START + S, (&title, &["docs"], "trial", body));
    let observations = Observations::open(dir.path().join("store.sqlite")).unwrap();
    assert_eq!(
        observations.change(
            "The item takes it in.",
            &[(number, ObservationChange::TakenIn(item))],
            Time(START + 2 * S),
        ),
        Ok(Ok(vec![true]))
    );
    change(
        &mut driver,
        START + 3 * S,
        "The original fix is dropped.",
        vec![(item, driver::Asked::Cancel)],
    );

    let now = START + HOUR;
    let detail = format!(r#"{{"observations":{number}}}"#);
    let abbreviated_head = format!(
        "O{number} \"…\": of …, tags …; reported by … at …; \
         taken in by no item (taken in by {item} \"…\", cancelled); {} bytes:",
        body.len()
    );
    let bound_notice = |bound| format!("(1 more lines not given, past the {bound} bytes this view gives.)");
    let assert_abbreviated = |view: &str| {
        assert_eq!(view.lines().next(), Some(abbreviated_head.as_str()), "{view}");
        assert_eq!(view.lines().last(), Some(body), "{view}");
        assert!(asked_in(view).is_none(), "{view}");
    };

    let crowded = looking(|bounds| bounds.total = 6000);
    let earlier = format!(r#"{{"observations":{first}}}"#);
    let request = format!("[{earlier},{detail}]");
    let heading = format!("\n## {detail}\n");
    let full = look(&driver, &crowded, now, "trial", &detail);
    let full = first_view(&full);
    assert!(
        full.contains(&format!("taken in by {item} \"{taking_title}\", cancelled")),
        "{full}"
    );

    // Leave exactly enough room for the full detail with only the taking item's number, then for a title of `…`.
    let bare_room = full.len() - format!(" \"{taking_title}\"").len();
    for bound in [bare_room, bare_room + " \"…\"".len()] {
        let tight = looking(|bounds| bounds.observations = bound);
        let result = look(&driver, &tight, now, "trial", &detail);
        let view = first_view(&result);
        assert!(view.len() <= bound, "{view}");
        assert_abbreviated(view);
        assert_eq!(view.lines().nth(1), Some(bound_notice(bound).as_str()), "{view}");
    }

    let item_head = serde_json::json!({ "item": item.0, "part": "head" }).to_string();
    let result = look(&driver, &crowded, now, "trial", &item_head);
    let view = first_view(&result);
    assert!(view.starts_with(&format!("{item} \"{taking_title}\":")), "{view}");

    let result = look(&driver, &crowded, now, "trial", &request);
    assert!(result.len() <= 6000);
    let (_, last) = result.rsplit_once("\n## ").expect("the detail ran");
    let (asked, view) = last.split_once('\n').expect("the request and detail");
    assert_eq!(
        serde_json::from_str::<Value>(asked).unwrap(),
        serde_json::json!({"observations": number})
    );
    assert_abbreviated(view);
    assert!(view.contains(": ask it alone in a request.)"), "{view}");

    assert!(
        full.starts_with(&format!(
            "O{number} \"{title}\": of trial, tags docs; reported by the project trial at \
             2026-11-10T00:00:01Z (59m 59s ago);"
        )),
        "{full}"
    );
    assert_eq!(full.lines().last(), Some(body), "{full}");

    // The first view takes over 3200 bytes, so the second gets less than its own 3600-byte bound.
    // Asking for it alone would give it all 3600 bytes, still too little for its title.
    let bound = 3600;
    let limited = looking(|bounds| {
        bounds.total = 6000;
        bounds.observations = bound;
    });
    let result = look(&driver, &limited, now, "trial", &request);
    assert!(result.len() <= 6000);
    let (_, view) = result.rsplit_once(heading.as_str()).expect("the detail ran");
    assert_abbreviated(view);
    assert_eq!(view.lines().nth(1), Some(bound_notice(bound).as_str()), "{view}");
    assert!(!view.contains("ask it alone"), "{view}");

    let limited = looking(|bounds| bounds.total = 3200);
    let result = look(&driver, &limited, now, "trial", &detail);
    assert!(result.len() <= 3200);
    let view = first_view(&result);
    assert_abbreviated(view);
    // The result heading, view heading and reserved notice leave 3011 bytes for the view.
    assert_eq!(view.lines().nth(1), Some(bound_notice(3011).as_str()), "{view}");
    assert!(!view.contains("ask it alone"), "{view}");

    let bound = 180;
    let notice = bound_notice(bound);
    // Two bytes remain after the abbreviated heading, notice and line breaks. The first character needs three.
    assert_eq!(bound, abbreviated_head.len() + notice.len() + 2 + 2);
    let limited = looking(|bounds| bounds.observations = bound);
    let result = look(&driver, &limited, now, "trial", &detail);
    let view = first_view(&result);
    assert!(view.len() <= bound, "{view}");
    assert!(asked_in(view).is_none(), "{view}");
    assert_eq!(view, notice);
}

// What waits on the owner in the project is read from the one list the page counts: a work the engine paused waits on
// the owner, and its line says why; another project's does not stand in this one's list; and with nothing waiting, the
// view says so. Fails where a wait of another project is given, or a work's wait is missed.
#[test]
fn what_waits_on_the_owner_is_given_of_the_project_alone_from_the_list_the_page_counts() {
    let (_dir, mut driver) = opened();
    let root = home(&mut driver, "trial");
    let other = home(&mut driver, "other");
    let (a, a_work) = add(&mut driver, ("Write the greeting", "trial", "Greet."), &[root], &[]);
    let (b, _) = add(&mut driver, ("Write the farewell", "trial", "Part."), &[root], &[]);
    let (o, o_work) = add(&mut driver, ("Other work", "other", "Elsewhere."), &[other], &[]);
    let looking = looking(|_| {});
    let now = START + HOUR;
    let result = look(&driver, &looking, now, "trial", r#"[{"owner": 0}]"#);
    assert_eq!(first_view(&result), "Nothing of trial waits on the owner.");
    engine_paused(&mut driver, START + S, a_work, "The round failed twice.");
    engine_paused(&mut driver, START + S, o_work, "The round failed in the other project.");
    let result = look(&driver, &looking, now, "trial", r#"[{"owner": 0}]"#);
    let view = first_view(&result);
    assert!(view.starts_with("What in trial waits on the owner, 1:\n"), "{view}");
    let line = format!("\n- {a} \"Write the greeting\": ");
    assert!(
        view.contains(&line) && view.contains("The round failed twice"),
        "{view}"
    );
    for not in [b, o] {
        assert!(!view.contains(&not.to_string()), "{not}: {view}");
    }
}

// What waits on the owner past the view's bound is cut at a line and says how many lines are left out. Fails where the
// view passes its bound or leaves lines out unsaid.
#[test]
fn what_waits_on_the_owner_past_its_bound_says_how_many_lines_are_left_out() {
    let (_dir, mut driver) = opened();
    let root = home(&mut driver, "trial");
    // Five works past a bound that holds about two of their lines: each add and each pause reads every item again, so a
    // few items and a bound of the view's own make the cut as many would.
    for n in 0..5 {
        let (_, work) = add(
            &mut driver,
            (&format!("Write part {n}"), "trial", "A part."),
            &[root],
            &[],
        );
        engine_paused(&mut driver, START + S, work, "The round failed.");
    }
    let bound = 250;
    let looking = looking(|bounds| bounds.owner = bound);
    let result = look(&driver, &looking, START + HOUR, "trial", r#"[{"owner": 0}]"#);
    let view = first_view(&result);
    assert!(view.len() <= bound, "{} bytes: {view}", view.len());
    assert!(view.starts_with("What in trial waits on the owner, 5:\n"), "{view}");
    let given = entries(view).len();
    assert!(given > 0, "the view is cut after a line of a work: {view}");
    let left = format!("(Lines left out past the view's bound: {}.)", 5 - given);
    assert!(view.trim_end().ends_with(&left), "{view}");
}

/// The architect's flow of the repository. Where `old`, it does not yet watch owner waits. Where `slice` is given, one
/// run of K1 is given at most that many owner waits, in place of the flow's own number, so that a few waits fill more
/// than one run.
fn architect_flow(path: &Path, old: bool, slice: Option<usize>) -> flow::Compiled {
    let mut source = flow::read(&path.join("architect")).unwrap();
    if let (false, Some(slice)) = (old, slice) {
        let cell = source.cells.get_mut("K1").unwrap();
        let own = "owner_waits = { new_entries = 20 }";
        assert!(cell.contains(own), "K1 bounds the owner waits it is given");
        *cell = cell.replace(own, &format!("owner_waits = {{ new_entries = {slice} }}"));
    }
    if old {
        source.flow = source.flow.replace(", \"owner_waits\"", "");
        source.flow.push_str("\n# Before watching owner waits.\n");
        let cell = source.cells.get_mut("K1").unwrap();
        *cell = cell.replace(", \"owner_waits\"", "");
        *cell = cell
            .lines()
            .filter(|line| !line.starts_with("owner_waits = "))
            .collect::<Vec<_>>()
            .join("\n");
    }
    let names = |list: &[&str]| list.iter().map(|name| name.to_string()).collect();
    let has = flow::Has {
        sources: names(&[
            "answer",
            "answering",
            "architects",
            "happened",
            "main",
            "owner_waits",
            "session",
            "start",
            "running",
            "talks",
            "tree",
            "conversation",
            "words",
        ]),
        acts: names(&["place", "adopt"]),
        tools: names(&["act", "item_text", "look", "query", "version", "conversation"]),
        texts: driver::texts(),
        ..Default::default()
    };
    flow::compile(&source, &has).unwrap()
}

fn pending_round(driver: &driver::Driver, work: WorkNumber) -> Option<(decide::RunId, decide::CellId)> {
    driver.pending().into_iter().find_map(|todo| match todo.effect {
        engine::Effect::Round {
            run, cell, number: 1, ..
        } if todo.work == work => Some((run, cell)),
        _ => None,
    })
}

fn finish_round(driver: &mut driver::Driver, now: u64, work: WorkNumber, came: engine::Came) {
    let (run, _) = pending_round(driver, work).expect("a round is due");
    happened(
        driver,
        now,
        work,
        engine::Event::Ran {
            run,
            attempt: 1,
            on: opus(),
        },
    );
    happened(
        driver,
        now,
        work,
        engine::Event::Returned {
            run,
            came,
            spent: engine::Spent::NOTHING,
        },
    );
}

/// The trial flow with a plan that asks `names` as questions only the owner answers.
fn asking_trial(names: &[String]) -> flow::Compiled {
    let mut source = flow::read(&trial_dir().join("flow")).unwrap();
    source.files.insert(
        "../data/of_a_cell/questions.toml".to_string(),
        include_str!("../../../../../flow/data/of_a_cell/questions.toml").to_string(),
    );
    source.files.insert(
        "../data/of_a_line/owner_messages.toml".to_string(),
        include_str!("../../../../../flow/data/of_a_line/owner_messages.toml").to_string(),
    );
    let plan = source.cells.get_mut("plan").unwrap();
    *plan = plan
        .replace(
            "watches = [\"request\"]",
            "watches = [\"request\", \"plan_questions\", \"engineer_owner_messages\"]",
        )
        .replace("outputs = [\"plan\"]", "outputs = [\"plan\", \"plan_questions\"]");
    plan.push_str("\nplan_questions = \"all\"\nengineer_owner_messages = { new_entries = 3 }\n");
    let mut trial = flow::compile(&source, &trial_has_with_messages(&source)).unwrap();
    trial.owner_only_questions = names.to_vec();
    trial
}

/// A driver over the store in this directory, on the trial flow and the architect's, started at this time.
fn open_with_architect(
    dir: &Path,
    trial: &flow::Compiled,
    old: bool,
    slice: Option<usize>,
    now: u64,
) -> driver::Driver {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow");
    driver::Driver::open(
        Box::new(Store::open(dir.join("store.sqlite")).unwrap()),
        vec![trial.clone(), architect_flow(&path, old, slice)],
        project_slots(10),
        None,
        Time(now),
        driver::Launch::new("test", &["claude"]),
    )
    .unwrap()
    .0
}

/// The round of a cell that hands in this block.
fn hand_in(name: &str) -> engine::Came {
    engine::Came::hands_in(vec![engine::Handed {
        block: name.into(),
        content: format!("The {name}."),
        matters: true,
        value: None,
    }])
}

/// The project's architect, added as the project's root, let on, and past its first two cells: the item of the root and
/// the architect's work.
fn started_architect(driver: &mut driver::Driver) -> (ItemNumber, WorkNumber) {
    started_architect_of(driver, "trial")
}

fn started_architect_of(driver: &mut driver::Driver, project: &str) -> (ItemNumber, WorkNumber) {
    let (root, architect, _, _) = driver
        .add(
            Time(START),
            driver::NewItem {
                title: "The architect".to_string(),
                project: project.to_string(),
                default_level: "2".to_string(),
                flow: "architect".to_string(),
                root: true,
                ..Default::default()
            },
            &Actor::Owner,
        )
        .unwrap();
    let_on(driver, START, architect, "Start the architect.");
    finish_round(driver, START, architect, hand_in("place"));
    finish_round(driver, START, architect, engine::Came::hands_in(vec![]));
    (root, architect)
}

/// The plan's return that asks each of these questions, which waits for the owner.
fn asks_all(names: &[String]) -> engine::Came {
    let mut came = hand_in("plan");
    came.said.questions = names
        .iter()
        .map(|name| work::Question::Asked {
            name: name.clone(),
            waits: true,
            recommends: Some(1),
            ask: format!("Review {name}. The owner decides the wording."),
            options: vec![
                work::Way {
                    does: "Keep it.".to_string(),
                    follows: "The wording stands.".to_string(),
                },
                work::Way {
                    does: "Revise it.".to_string(),
                    follows: "The wording changes.".to_string(),
                },
            ],
            about: None,
            reasons: Default::default(),
        })
        .collect();
    came
}

fn ask_ahead(
    driver: &mut driver::Driver,
    at: u64,
    (project, parent): (&str, ItemNumber),
    names: &[String],
) -> ItemNumber {
    let (item, work) = add_at(driver, at, ("Prepare the change", project), (&[parent], &[]));
    let_on(driver, at, work, "Prepare the change.");
    let mut came = asks_all(names);
    for question in &mut came.said.questions {
        let work::Question::Asked { waits, .. } = question else {
            panic!("the trial asks a question");
        };
        *waits = false;
    }
    finish_round(driver, at, work, came);
    item
}

fn record_handoffs(driver: &mut driver::Driver, at: u64, architect: WorkNumber, acts: Vec<BatchAct>) {
    finish_round(
        driver,
        at,
        architect,
        engine::Came::asks(vec![engine::Ask::Tool {
            name: "act".to_string(),
            input: "{}".to_string(),
        }]),
    );
    let call = driver.work(architect).unwrap().work.records.halted.last().unwrap().halt;
    let (batch, _) = driver
        .act_batch(
            Time(at),
            (architect, call),
            "Record who decides.",
            acts,
            &Default::default(),
            |_| "The batch was made.".to_string(),
        )
        .unwrap();
    assert!(batch.made(), "{batch:?}");
}

fn handoff(item: ItemNumber, (question, version): (&str, u64), kind: Reservation, text: &str) -> BatchAct {
    BatchAct::Remark {
        item: Named::Item(item),
        question: question.to_string(),
        version,
        text: text.to_string(),
        reservation: Some(kind),
        awaits: None,
    }
}

#[test]
fn the_owner_view_finds_a_reservation_before_the_question_blocks() {
    use work::remark::Reservation::{NoLongerReserved, OwnerDecision};

    let questions = [("reserved-ahead", 1), ("reserved-next", 2), ("reserved-last", 3)];
    let names = questions.map(|(name, _)| name.to_string());
    let trial = asking_trial(&[]);
    let dir = in_memory_dir();
    let mut driver = open_with_architect(dir.path(), &trial, false, None, START);
    let (root, architect) = started_architect(&mut driver);
    let (other_root, other_architect) = started_architect_of(&mut driver, "other");
    let at = START + S;
    driver.set_architect_answers(Time(at), true).unwrap();
    let item = ask_ahead(&mut driver, at, ("trial", root), &names);
    let other_names = ["other-reservation".to_string()];
    let other_item = ask_ahead(&mut driver, at, ("other", other_root), &other_names);
    let basis = "The owner reserves the release decision. It includes choosing the release date and approving the public wording.";
    record_handoffs(
        &mut driver,
        at,
        architect,
        questions
            .iter()
            .map(|&question| handoff(item, question, OwnerDecision, basis))
            .collect(),
    );
    let other_basis = "The owner's release decision in the other project.";
    record_handoffs(
        &mut driver,
        at,
        other_architect,
        vec![handoff(other_item, (&other_names[0], 1), OwnerDecision, other_basis)],
    );
    let looking = looking(|_| {});
    let ordinary = look(&driver, &looking, at, "trial", r#"[{"owner": 0}]"#);
    assert!(questions.iter().all(|&(name, _)| !first_view(&ordinary).contains(name)));
    let request = r#"[{"owner": 0, "reserved": true}]"#;
    let current = look(&driver, &looking, at, "trial", request);
    let other = look(&driver, &looking, at, "other", request);
    let current = first_view(&current);
    let other = first_view(&other);
    for (name, version) in questions {
        assert!(current.contains(&format!("{name} version {version}: {basis}")));
        assert!(!other.contains(name), "{other}");
    }
    assert!(other.contains(&format!("{} version 1: {other_basis}", other_names[0])));
    assert!(!other.contains(basis), "{other}");
    assert!(
        !current.contains(&other_names[0]) && !current.contains(other_basis),
        "{current}"
    );
    let small = crate::routes::look::looking(|bounds| bounds.owner = 300);
    let page = look(&driver, &small, at, "trial", request);
    let page = first_view(&page);
    let shown: Vec<_> = questions.into_iter().filter(|&(name, _)| page.contains(name)).collect();
    let [first] = shown.as_slice() else {
        panic!("the page shows exactly one question: {page}");
    };
    let continuation = page
        .split('`')
        .nth(1)
        .unwrap_or_else(|| panic!("the page gives a continuation request: {page}"));
    let from_other = look(&driver, &looking, at, "other", continuation);
    let from_other = first_view(&from_other);
    assert!(from_other.contains(other_basis), "{from_other}");
    assert!(
        questions.iter().all(|&(name, _)| !from_other.contains(name)),
        "{from_other}"
    );
    assert!(!from_other.contains(basis), "{from_other}");

    let foreign_project = r#"[{"owner": 0, "reserved": true, "project": "other"}]"#;
    let refused = look(&driver, &looking, at, "trial", foreign_project);
    let refused = first_view(&refused);
    assert!(refused.contains("`owner` takes no `project`"), "{refused}");
    assert!(!refused.contains(other_basis), "{refused}");

    let question_view = serde_json::json!([{"item": other_item.0, "part": "questions"}]).to_string();
    let own_question = look(&driver, &looking, at, "other", &question_view);
    assert!(first_view(&own_question).contains(other_basis), "{own_question}");
    let foreign_question = look(&driver, &looking, at, "trial", &question_view);
    let foreign_question = first_view(&foreign_question);
    assert!(foreign_question.contains(&other_names[0]), "{foreign_question}");
    assert!(!foreign_question.contains(other_basis), "{foreign_question}");

    record_handoffs(
        &mut driver,
        at,
        architect,
        vec![handoff(item, *first, NoLongerReserved, "The architect now decides.")],
    );
    let paged = look(&driver, &looking, at, "trial", continuation);
    let paged = first_view(&paged);
    for question in questions {
        assert_eq!(paged.contains(question.0), question != *first, "{paged}");
    }
    assert!(!paged.contains(other_basis), "{paged}");
    let cursor: Value = serde_json::from_str(continuation).unwrap();
    let work = driver.work_of_item(item).unwrap();
    assert_eq!(
        cursor[0]["after_reservation"],
        format!("{}/plan_questions/{}", work.0, first.1)
    );
}

#[test]
fn a_reservation_page_can_continue_past_a_question_name_longer_than_its_bound() {
    let trial = asking_trial(&[]);
    let dir = in_memory_dir();
    let mut driver = open_with_architect(dir.path(), &trial, false, None, START);
    let (root, architect) = started_architect(&mut driver);
    let at = START + S;
    driver.set_architect_answers(Time(at), true).unwrap();
    let mut bound = 0;
    let looking = looking(|bounds| bound = bounds.owner);
    let prefix = "版";
    let names = [prefix.repeat(bound / prefix.len() + 1), "next-release".to_string()];
    let item = ask_ahead(&mut driver, at, ("trial", root), &names);
    let basis = format!(
        "The owner sets the first release date. {}",
        "The project policy reserves release dates and wording. ".repeat(8),
    );
    let next_basis = "The owner sets the next release date. The decision also covers which supported versions ship, when the announcement goes out, and which changes wait for a later release.";
    record_handoffs(
        &mut driver,
        at,
        architect,
        vec![
            handoff(item, (&names[0], 1), Reservation::OwnerDecision, &basis),
            handoff(item, (&names[1], 2), Reservation::OwnerDecision, next_basis),
        ],
    );
    let listing = |request| look(&driver, &looking, at, "trial", request);
    let page = listing(r#"[{"owner": 0, "reserved": true}]"#);
    let view = first_view(&page);
    assert!(
        view.len() <= bound,
        "the reserved view exceeds its configured byte bound"
    );
    assert!(
        view.contains("… version 1: The owner sets the first release date."),
        "{view}"
    );
    if !view.contains(next_basis) {
        let next = view
            .split('`')
            .nth(1)
            .expect("the bounded view gives a continuation request");
        let continuation = listing(next);
        assert!(first_view(&continuation).contains(next_basis), "{continuation}");
    }

    let small = crate::routes::look::looking(|bounds| bounds.owner = 300);
    let listing = |request| look(&driver, &small, at, "trial", request);
    let page = listing(r#"[{"owner": 0, "reserved": true}]"#);
    let view = first_view(&page);
    assert!(view.len() <= 300, "{view}");
    assert!(view.contains(&format!("{item}, ")), "{view}");
    assert!(
        view.contains("… version 1: The owner sets the first release date."),
        "{view}"
    );
    let next = view.split('`').nth(1).expect("the page gives a continuation");
    let continuation = listing(next);
    let next_view = first_view(&continuation);
    assert!(next_view.len() <= 300, "{next_view}");
    assert!(
        next_view.contains(&format!("next-release version 2: {next_basis}")),
        "{next_view}"
    );

    let request = r#"[{"owner":0,"reserved":true}]"#;
    let marked_row = format!("- {item}, … version 1: …");
    let minimum = view.lines().next().unwrap().len() + marked_row.len() + view.lines().last().unwrap().len() + 3;
    for limit in [128, minimum - "……".len(), minimum - 1] {
        let tiny = crate::routes::look::looking(|bounds| bounds.owner = limit);
        let page = look(&driver, &tiny, at, "trial", request);
        let view = first_view(&page);
        assert!(view.len() <= limit, "{view}");
        assert!(
            view.contains(&format!(
                "The {limit}-byte limit is too small for this page of reserved questions."
            )),
            "{view}"
        );
        assert!(!view.contains("alone"), "{view}");
    }
    let exact = crate::routes::look::looking(|bounds| bounds.owner = minimum);
    let page = look(&driver, &exact, at, "trial", request);
    let view = first_view(&page);
    assert!(view.len() <= minimum, "{view}");
    assert_eq!(view.lines().nth(1), Some(marked_row.as_str()), "{view}");
    let next = view.split('`').nth(1).expect("the marked row can be paged past");
    let page = look(&driver, &exact, at, "trial", next);
    assert!(first_view(&page).contains("next-release version 2:"), "{page}");

    // Make the heading take enough space that the preceding view can crowd it out of a shared request.
    let mut tool = crate::routes::look::tool();
    tool.bounds.as_mut().unwrap().total = 3000;
    tool.texts.insert("reserved_head".into(), "h".repeat(2300));
    tool.texts.insert("owner_none".into(), "a".repeat(600));
    let crowded = crate::routes::look::looking_with(tool);
    let combined = r#"[{"owner":0},{"owner":0,"reserved":true}]"#;
    let page = look(&driver, &crowded, at, "trial", combined);
    assert!(
        page.contains("Ask for this page of reserved questions alone."),
        "{page}"
    );
    let alone = look(&driver, &crowded, at, "trial", request);
    assert!(
        first_view(&alone).contains("The owner sets the first release date."),
        "{alone}"
    );
}

#[tokio::test(start_paused = true)]
async fn answering_a_source_question_refreshes_the_architects_cached_limit() {
    use crate::routes::{get_json, levels, post, projects, running_compiled_flows};
    use serde_json::json;

    let trial = asking_trial(&[]);
    let dir = in_memory_dir();
    let mut driver = open_with_architect(dir.path(), &trial, false, None, START);
    let (root, architect) = started_architect(&mut driver);
    let mut sources = Vec::new();
    for name in ["first-scope", "second-scope"] {
        let (item, work) = add_at(&mut driver, START, (name, "trial"), (&[root], &[]));
        let_on(&mut driver, START, work, "Ask the owner.");
        finish_round(&mut driver, START, work, asks_all(&[name.to_string()]));
        let at = driver.work(work).unwrap().work.records.questions.last().unwrap().at;
        sources.push((item, work, format!("{item}/question/{}", at.0)));
    }
    driver.set_architect_answers(Time(START), true).unwrap();
    for _ in 0..5 {
        let Some(run) = driver.pending().into_iter().find_map(|todo| match todo.effect {
            engine::Effect::Round { run, .. } if todo.work == architect => Some(run),
            _ => None,
        }) else {
            break;
        };
        let kept = driver.work(architect).unwrap();
        let dealt_with = kept
            .work
            .records
            .started_of(run)
            .unwrap()
            .basis
            .keys()
            .cloned()
            .collect();
        happened(
            &mut driver,
            START,
            architect,
            engine::Event::Ran {
                run,
                attempt: 1,
                on: opus(),
            },
        );
        happened(
            &mut driver,
            START,
            architect,
            engine::Event::Returned {
                run,
                came: engine::Came::works(dealt_with, Vec::new()),
                spent: engine::Spent::NOTHING,
            },
        );
    }
    drop(driver);

    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow");
    let carriers = service::Scripted::new(service::Script {
        slots: Some(10),
        ..Default::default()
    })
    .carriers(&projects());
    let (running, cache, handle) = running_compiled_flows(
        Box::new(store),
        dir,
        carriers,
        vec![trial, architect_flow(&path, false, None)],
        levels(),
        web::items_cache::BOUND_MS,
    );
    let router = &running.router;
    let url = format!("/api/v1/works/{}", architect.0);
    let initial = get_json(router, "/api/v1/items").await;
    let before = get_json(router, &url).await["summary"]["waits"].to_string();
    let [(item, first, first_ref), (other, _, other_ref)] = sources.as_slice() else {
        panic!("two works ask the owner");
    };
    assert!(before.contains(first_ref) && before.contains(other_ref), "{before}");
    let revision = handle.read(move |driver| driver.revision(architect)).await.unwrap();
    let built = cache.built();

    let answer = json!({"kind": "answer", "question": "first-scope", "version": 1, "option": 1});
    let (status, body) = post(router, &format!("/api/v1/works/{}/acts", first.0), &answer).await;
    assert_eq!(status, axum::http::StatusCode::NO_CONTENT, "{body}");
    assert_eq!(
        handle.read(move |driver| driver.revision(architect)).await.unwrap(),
        revision
    );
    let cursor = initial["cursor"].as_str().unwrap();
    let changed = get_json(router, &format!("/api/v1/items?since={cursor}")).await;
    let changed = changed["items"].as_array().unwrap();
    assert!(changed.iter().any(|entry| entry["number"] == root.0), "{changed:?}");
    assert!(changed.iter().any(|entry| entry["number"] == item.0), "{changed:?}");
    assert!(changed.iter().all(|entry| entry["number"] != other.0), "{changed:?}");
    let after = get_json(router, &url).await["summary"]["waits"].to_string();
    assert!(!after.contains(first_ref) && after.contains(other_ref), "{after}");
    assert!(cache.built() > built);
    let built = cache.built();
    get_json(router, "/api/v1/items").await;
    assert_eq!(cache.built(), built);
}

// Owner waits that stood before the architect watched them, with the notices before them already dealt with, are
// handed on to the architect when the owner first switches answers on, a run of K1 at a time up to the flow's bound of
// entries, though the view of `look` for `owner` left some of them out for its own bound. Fails where a wait that view
// left out is not handed on, one is handed on twice, or the late one is not in the later run.
#[test]
fn enabling_answers_hands_on_even_the_waits_left_out_of_look_owner() {
    // Five owner waits and a late one, which one run of K1 takes four of, the late one being left for the next.
    const SLICE: usize = 4;
    let names: Vec<_> = (1..=5).map(|n| format!("owner-review-{n:02}")).collect();
    let trial = asking_trial(&names);

    let dir = in_memory_dir();
    let mut driver = open_with_architect(dir.path(), &trial, true, Some(SLICE), START);
    let (root, architect) = started_architect(&mut driver);

    let (_item, early) = add(
        &mut driver,
        ("Owner decisions", "trial", "Ask for the decisions."),
        &[root],
        &[],
    );
    let_on(&mut driver, START, early, "Ask the owner.");
    finish_round(&mut driver, START, early, asks_all(&names));
    let (late_item, _) = paused_before_it_ran(&mut driver, ("Late work ready to resume", "Do the work."), root);
    let now = START + HOUR;
    for _ in 0..2 {
        driver.tick(Time(now), None, None).unwrap();
        let Some((_, cell)) = pending_round(&driver, architect) else {
            break;
        };
        assert_eq!(cell.as_str(), "K1");
        finish_round(&mut driver, now, architect, engine::Came::hands_in(vec![]));
    }
    let kept = driver.work(architect).unwrap();
    let happened_id = decide::BlockId::from("happened");
    let k1 = kept.flow.cells.iter().find(|cell| cell.id.as_str() == "K1").unwrap();
    let latest = decide::latest_version(&kept.work.records, &happened_id, None).expect("old notices were written");
    assert!(
        kept.work.records.finished.iter().any(|finish| {
            let start = kept.work.records.started_of(finish.run).unwrap();
            start.cell == k1.id && start.basis.get(&happened_id) == Some(&Some(latest))
        }),
        "K1 consumed the old notices"
    );
    driver.ask_to_stop(Time(now), true, store::OnRestart::GoOn).unwrap();
    drop(driver);
    let mut driver = open_with_architect(dir.path(), &trial, false, Some(SLICE), now + S);
    assert!(!driver.architect_answers());
    assert!(pending_round(&driver, architect).is_none());

    // A bound that holds about two of the six lines: the waits past it are left out of the view.
    let result = look(
        &driver,
        &looking(|bounds| bounds.owner = 450),
        now + S,
        "trial",
        r#"[{"owner": 0}]"#,
    );
    let view = first_view(&result);
    assert!(view.starts_with("What in trial waits on the owner, 6:\n"), "{view}");
    assert!(view.contains("Lines left out past the view's bound"), "{view}");
    assert!(!view.contains("Late work ready to resume"), "{view}");

    driver.set_architect_answers(Time(now + S), true).unwrap();
    let words = repo_flows::beside();
    let carried = context::Carried {
        about: context::For {
            work: "W1",
            item: "#1",
            title: "The architect",
        },
        main: None,
        compared: &BTreeSet::new(),
        changes: &BTreeMap::new(),
        against: &BTreeMap::new(),
        given_as: &BTreeMap::new(),
        added: &BTreeMap::new(),
        named: &flow::system::Settings::default(),
        results: &BTreeMap::new(),
    };
    let stream = decide::BlockId::from("owner_waits");
    let switch = decide::BlockId::from("answering");
    let late_name = format!("{late_item} \"Late work ready to resume\"");
    let mut received = Vec::new();
    for count in [SLICE, names.len() + 1 - SLICE] {
        let (run, cell) = pending_round(&driver, architect).expect("K1 is due for the next slice");
        assert_eq!(cell.as_str(), "K1");
        let kept = driver.work(architect).unwrap();
        let start = kept.work.records.started_of(run).unwrap();
        assert!(start.basis.get(&switch).is_some_and(Option::is_some));
        assert!(start.basis.get(&stream).is_some_and(Option::is_some));
        let entered = context::enter(kept.flow, &words, kept.work, run, 1, &carried, true).unwrap();
        assert!(entered.text.contains("The owner has switched on"));
        assert_eq!(entered.run.data[&stream].versions.len(), count);
        received.push(entered.text);
        finish_round(&mut driver, now + S, architect, engine::Came::hands_in(vec![]));
    }
    assert!(!received[0].contains(&late_name));
    assert!(received[1].contains(&late_name));
    for name in &names {
        assert_eq!(
            received
                .iter()
                .filter(|text| text.contains(&format!("{name}:")))
                .count(),
            1,
            "{name}"
        );
    }
    assert!(driver.set_architect_answers(Time(now + S), true).unwrap().is_empty());
    assert!(pending_round(&driver, architect).is_none());
    assert_eq!(
        driver
            .work(architect)
            .unwrap()
            .work
            .contents
            .keys()
            .filter(|(name, _)| name == &stream)
            .count(),
        names.len() + 1
    );
}

// A call of `look` for `owner` that names a delivered wait by its reference says whether the wait still waits on the
// owner, and gives proof of the one that no longer waits and of no other; a reference that names no delivered wait is
// said so. Where a status does not fit the owner bound of the view it says that and gives no proof, and where the bound
// of the whole view leaves the statuses out it gives none. Of two questions the work asked one is answered, and a late
// work stands paused, queued. Fails where a status is told wrong, or proof is given of a wait that still waits, of a
// reference that names none or of a status that did not fit.
#[test]
fn look_owner_given_the_reference_of_a_delivered_wait_says_whether_it_still_waits() {
    let names: Vec<_> = (1..=2).map(|n| format!("owner-review-{n:02}")).collect();
    let trial = asking_trial(&names);
    let dir = in_memory_dir();
    // A run of K1 is given the two questions: the late work's wait is queued, told to no run yet.
    let mut driver = open_with_architect(dir.path(), &trial, false, Some(2), START);
    let (root, architect) = started_architect(&mut driver);
    let (_item, early) = add(
        &mut driver,
        ("Owner decisions", "trial", "Ask for the decisions."),
        &[root],
        &[],
    );
    let_on(&mut driver, START, early, "Ask the owner.");
    finish_round(&mut driver, START, early, asks_all(&names));
    paused_before_it_ran(&mut driver, ("Late work ready to resume", "Do the work."), root);
    let at = START + HOUR;
    driver.set_architect_answers(Time(at), true).unwrap();
    let reference = |driver: &driver::Driver, text: &str| {
        driver
            .work(architect)
            .unwrap()
            .work
            .contents
            .iter()
            .find(|((block, _), entry)| {
                block.as_str() == "owner_waits" && entry.read().expect("the text is held").contains(text)
            })
            .unwrap()
            .1
            .read()
            .expect("the text is held")
            .lines()
            .next()
            .unwrap()
            .to_string()
    };
    let cleared = reference(&driver, "owner-review-01:");
    let still_waiting = reference(&driver, "owner-review-02:");
    let queued = reference(&driver, "Late work ready to resume");

    happened(
        &mut driver,
        at,
        early,
        engine::Event::Answer {
            question: names[0].clone(),
            version: 1,
            option: 1,
            why: None,
        },
    );
    // The answer runs the cell that asked, temporarily hiding the other question from the live wait list.
    let (_, asked) = pending_round(&driver, early).expect("the answer runs the cell that asked");
    assert_eq!(asked.as_str(), "plan");
    let request = serde_json::json!([
        {"owner": 0, "wait": cleared},
        {"owner": 0, "wait": still_waiting},
        {"owner": 0, "wait": queued},
        {"owner": 0, "wait": "#2/question/not-a-place"},
        {"owner": 0}
    ]);
    let input = request.to_string();
    let (_, cell) = pending_round(&driver, architect).expect("K1 is due");
    assert_eq!(cell.as_str(), "K1");
    finish_round(
        &mut driver,
        at,
        architect,
        engine::Came::asks(vec![engine::Ask::Tool {
            name: "look".to_string(),
            input: input.clone(),
        }]),
    );
    let kept = driver.work(architect).unwrap();
    let halt = kept.work.records.halted.last().unwrap().halt;
    let asking = (architect, Some("trial"));
    let view = |driver: &driver::Driver, bound: &web::look::Looking, input: &str| {
        look_call(bound, driver, Time(at), asking, halt, input, None)
    };
    let (during, proof) = view(&driver, &looking(|_| {}), &input);
    assert!(
        during.contains(&format!("{cleared} no longer waits on the owner.")),
        "{during}"
    );
    assert!(
        during.contains(&format!("{still_waiting} cannot be checked yet.")),
        "{during}"
    );
    assert!(
        during.contains("A round due or under way can hide a wait that still stands."),
        "{during}"
    );
    assert!(during.contains("Now: a round of plan is under way"), "{during}");
    assert_eq!(proof.len(), 1);
    assert_eq!(proof[0].reference, cleared);

    finish_round(&mut driver, at, early, engine::Came::hands_in(vec![]));
    let (cut, proof) = view(&driver, &looking(|bounds| bounds.owner = 20), &input);
    assert!(cut.contains("The wait's status did not fit."), "{cut}");
    assert!(proof.is_empty());
    let (omitted, proof) = view(&driver, &looking(|bounds| bounds.total = 150), &input);
    assert!(!omitted.contains("no longer waits on the owner."), "{omitted}");
    assert!(omitted.contains("Ask for them in another request."), "{omitted}");
    assert!(proof.is_empty());
    let (cleared_result, cleared_proof) = view(&driver, &looking(|_| {}), &input);
    assert!(
        cleared_result.contains(&format!("{cleared} no longer waits on the owner.")),
        "{cleared_result}"
    );
    let standing = format!(
        "{still_waiting} still waits. Review {}. The owner decides the wording.",
        names[1]
    );
    assert!(cleared_result.lines().any(|line| line == standing), "{cleared_result}");
    assert_eq!(
        cleared_result
            .matches("That wait reference was not delivered to this run.")
            .count(),
        2,
        "{cleared_result}"
    );
    assert_eq!(cleared_proof.len(), 1);
    assert_eq!(cleared_proof[0].reference, cleared);
    assert_eq!(cleared_proof[0].work, early.0);

    // Another save adds a pull while the driver still holds the earlier records. The driver's attempt to pause the
    // work then fails against the store, which still holds the open question.
    let now = Time(at + S);
    let mut store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let mut saved = store.load(early).unwrap();
    let source = driver.work(early).unwrap();
    engine::handle(
        source.flow,
        &mut saved,
        now.into(),
        engine::Event::Pulled {
            number: 42,
            url: "https://example.test/pull/42".to_string(),
        },
    )
    .unwrap();
    store.save(early, &saved).unwrap();
    let refused = store::Fault::Diverged {
        table: "pulls",
        entry: store::Entry::At(saved.pulls.last().unwrap().at),
        how: store::Divergence::Missing,
    };
    driver.pause_unsaved(now, early, &refused, "trial").unwrap();
    let hold = driver.fault_hold(early).expect("the driver stopped the source work");
    let Some(driver::FaultCause::Unsaved(cause)) = &hold.cause else {
        panic!("the stop carries the store refusal: {hold:?}");
    };
    let cause = cause.to_string();
    let input = serde_json::json!([{"owner": 0, "wait": still_waiting}]).to_string();
    let bound = looking(|bounds| bounds.reason = 256);
    let (result, proof) = look_call(&bound, &driver, now, asking, halt, &input, None);
    assert!(
        result.contains(&format!("{still_waiting} cannot be checked yet.")),
        "{result}"
    );
    assert_eq!(result.matches("Now: it cannot go on:").count(), 1, "{result}");
    assert_eq!(result.matches(&cause).count(), 1, "{result}");
    assert!(proof.is_empty(), "{proof:?}");
    happened(
        &mut driver,
        now.0,
        architect,
        engine::Event::tool_result(halt, cleared_result, cleared_proof, false),
    );
}

// Letting a work on clears its delivered pause even while the work's next round is under way.
#[test]
fn look_owner_confirms_a_delivered_pause_was_lifted_while_the_work_runs() {
    let trial = asking_trial(&[]);
    let dir = in_memory_dir();
    let mut driver = open_with_architect(dir.path(), &trial, false, None, START);
    let (root, architect) = started_architect(&mut driver);
    let (item, work) = paused_before_it_ran(&mut driver, ("Resume work", "Plan the work."), root);
    let at = START + HOUR;
    driver.set_architect_answers(Time(at), true).unwrap();
    let pause = driver.work(work).unwrap().work.records.pauses.last().unwrap().at;
    let reference = format!("{item}/pause/{}", pause.0);
    let input = serde_json::json!([
        { "owner": 0, "wait": &reference },
        { "item": item.0, "part": "now" },
        { "items": item.0 }
    ])
    .to_string();
    finish_round(
        &mut driver,
        at,
        architect,
        engine::Came::asks(vec![engine::Ask::Tool {
            name: "look".to_string(),
            input: input.clone(),
        }]),
    );
    let halt = driver.work(architect).unwrap().work.records.halted.last().unwrap().halt;
    let looking = looking(|_| {});
    let view = |driver: &driver::Driver, now: u64| {
        look_call(
            &looking,
            driver,
            Time(now),
            (architect, Some("trial")),
            halt,
            &input,
            None,
        )
    };
    let (before, proof) = view(&driver, at);
    assert!(before.contains(&format!("{reference} still waits.")), "{before}");
    assert!(proof.is_empty());

    driver.set_slots(Time(at), "trial", 0).unwrap();
    let_on(&mut driver, at, work, "Continue the work.");
    let (waiting, proof) = view(&driver, at);
    let due = "waits at plan for a free slot of its project";
    assert_eq!(waiting.matches(due).count(), 3, "{waiting}");
    assert_eq!(proof.len(), 1);
    assert_eq!(proof[0].reference, reference);

    driver.set_slots(Time(at), "trial", 10).unwrap();
    let (run, _) = pending_round(&driver, work).expect("the resumed work has a round due");
    happened(
        &mut driver,
        at,
        work,
        engine::Event::Ran {
            run,
            attempt: 1,
            on: opus(),
        },
    );
    let (after, proof) = view(&driver, at);
    assert!(
        after.contains(&format!("{reference} no longer waits on the owner.")),
        "{after}"
    );
    assert!(after.contains("Now: a round of plan is under way"), "{after}");
    assert_eq!(proof.len(), 1);
    assert_eq!(proof[0].reference, reference);
    assert_eq!(proof[0].work, work.0);

    // An invalid return is sent back, and the same run begins its next round at once, though the project's slots are
    // taken away: a work begun keeps its slot until it ends.
    let returned_at = at + S;
    driver.set_slots(Time(returned_at), "trial", 0).unwrap();
    happened(
        &mut driver,
        returned_at,
        work,
        engine::Event::Returned {
            run,
            came: hand_in("unknown_output"),
            spent: engine::Spent::NOTHING,
        },
    );
    assert_eq!(driver.held(work), None);
    let started_at = returned_at;
    assert!(driver.pending().iter().any(|todo| todo.work == work
        && matches!(&todo.effect, engine::Effect::Round { run: pending, number: 2, .. } if *pending == run)));
    happened(
        &mut driver,
        started_at,
        work,
        engine::Event::Ran {
            run,
            attempt: 1,
            on: opus(),
        },
    );
    let page = web::works::WorkPage::of(&driver, &crate::routes::levels(), work, Time(started_at))
        .unwrap()
        .unwrap();
    assert!(matches!(page.summary.now, web::works::Now::Round { round: 2, since, .. } if since == started_at));
    let (current, _) = view(&driver, started_at);
    let since = engine_log::utc(started_at);
    assert!(
        current.contains(&format!(
            "{reference} no longer waits on the owner.\nNow: a round of plan is under way since {since}"
        )),
        "{current}"
    );

    // The plan can finish after a stop is requested, but the next cell must wait for the engine to start again.
    let stopped_at = started_at + S;
    driver
        .ask_to_stop(Time(stopped_at), false, store::OnRestart::GoOn)
        .unwrap();
    happened(
        &mut driver,
        stopped_at,
        work,
        engine::Event::Returned {
            run,
            came: hand_in("plan"),
            spent: engine::Spent::NOTHING,
        },
    );
    assert!(pending_round(&driver, work).is_none());
    let (stopped, proof) = view(&driver, stopped_at);
    let state = "waits at build for the engine to start again";
    assert!(
        stopped.contains(&format!("{reference} no longer waits on the owner.\nNow: {state}")),
        "{stopped}"
    );
    assert_eq!(stopped.matches(state).count(), 3, "{stopped}");
    assert_eq!(proof.len(), 1);
    assert_eq!(proof[0].reference, reference);
    assert_eq!(proof[0].work, work.0);
}

// A cell let on past its limit has cleared that occurrence, even before its next round begins.
#[test]
fn look_owner_confirms_the_cell_limit_was_cleared_as_its_cell_runs_again() {
    let trial = asking_trial(&[]);
    let dir = in_memory_dir();
    let mut driver = open_with_architect(dir.path(), &trial, false, None, START);
    let (root, architect) = started_architect(&mut driver);
    let (item, work) = add(
        &mut driver,
        ("Let the plan go on", "trial", "Plan the work."),
        &[root],
        &[],
    );
    let_on(&mut driver, START, work, "Start the work.");
    for _ in 0..3 {
        finish_round(&mut driver, START, work, engine::Came::works(vec![], vec![]));
    }
    let at = START + HOUR;
    driver.set_architect_answers(Time(at), true).unwrap();
    let reference = format!("{item}/cell-limit/plan/0");
    let input = serde_json::json!([{ "owner": 0, "wait": &reference }]).to_string();
    finish_round(
        &mut driver,
        at,
        architect,
        engine::Came::asks(vec![engine::Ask::Tool {
            name: "look".to_string(),
            input: input.clone(),
        }]),
    );
    let halt = driver.work(architect).unwrap().work.records.halted.last().unwrap().halt;
    let looking = looking(|_| {});
    let view = |driver: &driver::Driver| {
        look_call(
            &looking,
            driver,
            Time(at),
            (architect, Some("trial")),
            halt,
            &input,
            None,
        )
    };
    let (before, proof) = view(&driver);
    assert!(before.contains(&format!("{reference} still waits.")), "{before}");
    assert!(proof.is_empty());

    happened(&mut driver, at, work, engine::Event::LetGo { cell: "plan".into() });
    let (after, proof) = view(&driver);
    assert!(
        after.contains(&format!("{reference} no longer waits on the owner.")),
        "{after}"
    );
    assert!(after.contains("Now: a round of plan is under way"), "{after}");
    assert_eq!(proof.len(), 1);
    assert_eq!(proof[0].reference, reference);
    assert_eq!(proof[0].work, work.0);
}

// A view's own key holding what the view does not take, a search of no words, a key another view takes, and a key one
// view takes only with another value of its own are each refused, saying why. Fails where such a request is run.
#[test]
fn a_list_view_asked_with_what_it_does_not_take_is_refused_saying_why() {
    let (_dir, driver) = opened();
    let looking = looking(|_| {});
    for (input, why) in [
        (r#"{"order": 3}"#, "`order` holds 3, which it does not take"),
        (r#"{"layer": "x"}"#, "`layer` holds \"x\", which it does not take"),
        (r#"{"owner": 1}"#, "`owner` holds 1, which it does not take"),
        (r#"{"accounts": 3}"#, "`accounts` holds 3, which it does not take"),
        (r#"{"search": "  "}"#, "`search` holds no words"),
        (r#"{"search": 5}"#, "`search` holds 5, which it does not take"),
        (
            r#"{"search": "a", "ended": "yes"}"#,
            "`ended` holds \"yes\", which it does not take",
        ),
        (r#"{"recent": 0, "tag": "perf"}"#, "`recent` takes no `tag`"),
        (
            r#"{"observations": 0, "from": 3}"#,
            "`from` is not taken with `observations` of 0",
        ),
        (
            r#"{"nothing": 1}"#,
            "it names no view: the views are `item`, `items`, `text`, `recent`, `order`, `layer`, `search`, \
             `observations`, `owner`, `pulls`, `main`, `accounts`, `messages`",
        ),
    ] {
        let result = look(&driver, &looking, START, "trial", &format!("[{input}]"));
        let view: Value = serde_json::from_str(input).unwrap();
        assert!(result.contains(&format!("## {view}\nNot given: {why}.")), "{result}");
    }
}

// A stalled work that also has a question waiting in its item's talk, which its summary's state says before the stall,
// is shown as stuck in both views all the same. Fails where the order says it by its state, and the layer as stuck.
#[test]
fn a_stalled_work_that_also_waits_for_the_owner_is_shown_stuck_in_both_views() {
    let (dir, mut driver) = opened();
    let root = home(&mut driver, "trial");
    let (item, work) = add(&mut driver, ("Write the greeting", "trial", "Greet."), &[root], &[]);
    crate::routes::open_work(&mut driver, Time(START + S), work);
    // The review says no, and the build run again for its opinion changes nothing that matters, so nothing new runs the
    // review, which alone writes what the merge requires: the work is stalled at the merge.
    let mut built = false;
    while let Some((run, cell)) = (driver.pending().into_iter()).find_map(|todo| match todo.effect {
        engine::Effect::Round { run, cell, .. } if todo.work == work => Some((run, cell.to_string())),
        _ => None,
    }) {
        let handed = |block: &str, matters: bool, value: Option<&str>| engine::Handed {
            block: decide::BlockId(block.to_string()),
            content: format!("The {block}."),
            matters,
            value: value.map(str::to_string),
        };
        let writes = match cell.as_str() {
            "plan" => vec![handed("plan", true, None)],
            "build" => vec![handed("code", !std::mem::replace(&mut built, true), None)],
            "review" => vec![handed("opinions", true, None), handed("verdict", true, Some("no"))],
            other => panic!("no round of {other} is expected"),
        };
        let on = opus();
        happened(&mut driver, START + S, work, engine::Event::Ran { run, attempt: 1, on });
        let came = engine::Came::hands_in(writes);
        let spent = engine::Spent::NOTHING;
        happened(
            &mut driver,
            START + S,
            work,
            engine::Event::Returned { run, came, spent },
        );
    }
    drop(driver);

    let mut store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let mut saved = store.load(work).unwrap();
    let way = |does: &str| {
        work::talk::ItemOption::from(work::Way {
            does: does.to_string(),
            follows: "It follows.".to_string(),
        })
    };
    let question = work::talk::ItemQuestion {
        version: 1,
        ask: "Which case?".to_string(),
        options: vec![way("One"), way("Both")],
        recommends: 1,
        why: "Still open.".to_string(),
        pause: None,
    };
    let at = saved.tick();
    let n = work::talk::latest(&saved) + 1;
    work::talk::keep_message(
        &mut saved,
        work::talk::Talked {
            at,
            n,
            who: work::talk::Who::Architect,
            to: work::talk::Who::Owner,
            after: 0,
            text: String::new(),
            question: Some(question),
        },
    );
    store.save(work, &saved).unwrap();
    // A start of the engine closes the running scope, which the owner opens.
    let mut driver = crate::routes::look::driver_over(store);
    crate::routes::open_work(&mut driver, Time(START + 2 * S), work);

    let looking = looking(|_| {});
    let waiting = look(&driver, &looking, START + HOUR, "trial", r#"[{"owner": 0}]"#);
    assert!(waiting.contains("Which case?"), "{waiting}");
    let result = look(&driver, &looking, START + HOUR, "trial", r#"[{"order": 0}]"#);
    let view = first_view(&result);
    let line = view
        .lines()
        .find(|line| line.contains("Write the greeting"))
        .expect("the work is in the order");
    assert!(line.contains("level 2; stalled at"), "{view}");
    let layer = web::plan::Layer::of(&driver, root.0, 1).expect("the root has a layer");
    let row = layer.items.iter().find(|row| row.item == item.0).expect("the item");
    assert!(
        matches!(row.standing, web::plan::LayerStanding::Stuck { .. }),
        "{:?}",
        row.standing
    );
}

/// Agents that answer no round unless a test does, keeping each with the work it is of.
#[derive(Clone, Default)]
struct Unanswered(std::sync::Arc<std::sync::Mutex<Vec<(WorkNumber, service::RoundReply)>>>);

impl Unanswered {
    /// Takes the way to answer a round of this work.
    fn take(&self, work: WorkNumber) -> service::RoundReply {
        let mut rounds = self.0.lock().unwrap();
        let at = rounds
            .iter()
            .position(|(of, _)| *of == work)
            .expect("a round of the work is out");
        rounds.remove(at).1
    }
}

impl service::Rounds for Unanswered {
    fn give(&self, round: service::Round, reply: service::RoundReply) {
        self.0.lock().unwrap().push((round.work, reply));
    }

    fn stop(&self, _: service::Round, reply: service::RoundReply) {
        reply.ended(engine::Came::default(), engine::Spent::NOTHING);
    }
}

/// The engine over the store in this directory, with these agents, and the trial flow beside the architect's.
fn serving(dir: tempfile::TempDir, trial: &flow::Compiled, agents: &Unanswered) -> crate::routes::Running {
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    serving_over(Box::new(store), dir, trial, agents)
}

/// [`serving`], through this reading of the store.
fn serving_over(
    store: Box<dyn Storage + Send>,
    dir: tempfile::TempDir,
    trial: &flow::Compiled,
    agents: &Unanswered,
) -> crate::routes::Running {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow");
    let mut carriers = crate::routes::acts::replying(crate::routes::trial_script());
    carriers.agents = std::sync::Arc::new(agents.clone());
    carriers.acting = Some(std::sync::Arc::new(service::Acting {
        tool: toml::from_str(include_str!("../../../../../flow/agents/tools/act.toml")).expect("the file of act reads"),
        levels: crate::routes::levels(),
    }));
    let (running, _, _) = crate::routes::running_compiled_flows(
        store,
        dir,
        carriers,
        vec![trial.clone(), architect_flow(&path, false, None)],
        crate::routes::levels(),
        web::items_cache::BOUND_MS,
    );
    running
}

/// The engine over a copy of the store in this directory as it stands, which leaves the store as it was.
fn served(dir: &Path, trial: &flow::Compiled) -> crate::routes::Running {
    serving(copied(dir), trial, &Unanswered::default())
}

/// A copy of the store in this directory.
fn copied(dir: &Path) -> tempfile::TempDir {
    let copy = in_memory_dir();
    for file in std::fs::read_dir(dir).unwrap() {
        let file = file.unwrap();
        std::fs::copy(file.path(), copy.path().join(file.file_name())).unwrap();
    }
    copy
}

/// What `wait` answers from this mark, or with none.
async fn waited(dir: &Path, trial: &flow::Compiled, mark: Option<&str>) -> Value {
    let since = mark.map_or_else(String::new, |mark| format!("?since={mark}"));
    crate::routes::get_json(&served(dir, trial).router, &format!("/api/v1/attention{since}")).await
}

fn marked(answer: &Value) -> String {
    answer["mark"].as_str().unwrap().to_string()
}

/// The lines of an answer of this kind that name the question.
fn naming(answer: &Value, kind: &str, name: &str) -> Vec<Value> {
    (answer["lines"].as_array().unwrap().iter())
        .filter(|line| line["kind"] == kind && line.to_string().contains(name))
        .cloned()
        .collect()
}

/// The round of this cell of the work returns this.
fn returns_of(driver: &mut driver::Driver, work: WorkNumber, cell: &str, came: engine::Came) {
    let run = (driver.pending().into_iter())
        .find_map(|todo| match todo.effect {
            engine::Effect::Round {
                run,
                cell: of,
                number: 1,
                ..
            } if todo.work == work && of.as_str() == cell => Some(run),
            _ => None,
        })
        .unwrap_or_else(|| panic!("a round of {cell} is due"));
    let ran = engine::Event::Ran {
        run,
        attempt: 1,
        on: opus(),
    };
    happened(driver, START, work, ran);
    let returned = engine::Event::Returned {
        run,
        came,
        spent: engine::Spent::NOTHING,
    };
    happened(driver, START, work, returned);
}

/// The architect's round, whichever of its run's it is, asks for the act tool, and the batch of these acts is made. Its
/// run goes on, so that the architect can be given more acts to make.
fn architect_does(driver: &mut driver::Driver, architect: WorkNumber, acts: Vec<BatchAct>) {
    let (run, number) = (driver.pending().into_iter())
        .find_map(|todo| match todo.effect {
            engine::Effect::Round { run, number, .. } if todo.work == architect => Some((run, number)),
            _ => None,
        })
        .expect("a round of the architect is due");
    if number == 1 {
        let ran = engine::Event::Ran {
            run,
            attempt: 1,
            on: opus(),
        };
        happened(driver, START, architect, ran);
    }
    let asks = engine::Came::asks(vec![engine::Ask::Tool {
        name: "act".to_string(),
        input: "{}".to_string(),
    }]);
    let returned = engine::Event::Returned {
        run,
        came: asks,
        spent: engine::Spent::NOTHING,
    };
    happened(driver, START, architect, returned);
    let call = driver.work(architect).unwrap().work.records.halted.last().unwrap().halt;
    let (batch, _) = driver
        .act_batch(
            Time(START),
            (architect, call),
            "Record who decides.",
            acts,
            &Default::default(),
            |_| "The batch was made.".to_string(),
        )
        .unwrap();
    assert!(batch.made(), "{batch:?}");
}

/// The answer of the owner to the first option of this version of the question.
fn owner_answers(driver: &mut driver::Driver, work: WorkNumber, question: &str, version: u64) {
    let acted = Acted {
        by: Actor::Owner,
        why: None,
    };
    let answer = engine::Event::Answer {
        question: question.to_string(),
        version,
        option: 1,
        why: None,
    };
    driver.happened_by(Time(START), work, Some(&acted), answer).unwrap();
}

/// A store with the architect answering, and an item of `trial` whose plan asked these questions, ahead unless the work
/// waits for them; the architect's work with it. The versions of the questions count from one in the order named.
struct Asked {
    dir: tempfile::TempDir,
    trial: flow::Compiled,
    driver: driver::Driver,
    architect: WorkNumber,
    item: ItemNumber,
    work: WorkNumber,
}

/// The plan's return that asks these questions, waiting for them only where `waits`.
fn asks(names: &[String], waits: bool) -> engine::Came {
    let mut came = asks_all(names);
    for question in &mut came.said.questions {
        let work::Question::Asked { waits: each, .. } = question else {
            panic!("the trial asks a question");
        };
        *each = waits;
    }
    came
}

fn asked_of_the_architect(names: &[String], waits: bool) -> Asked {
    let trial = asking_trial(&[]);
    let dir = in_memory_dir();
    let mut driver = open_with_architect(dir.path(), &trial, false, None, START);
    let (root, architect) = started_architect(&mut driver);
    driver.set_architect_answers(Time(START), true).unwrap();
    let (item, work) = add_at(&mut driver, START, ("Prepare the change", "trial"), (&[root], &[]));
    let_on(&mut driver, START, work, "Prepare the change.");
    finish_round(&mut driver, START, work, asks(names, waits));
    Asked {
        dir,
        trial,
        driver,
        architect,
        item,
        work,
    }
}

/// The owner's request written anew, which the plan runs on.
fn asked_anew() -> engine::Event {
    engine::Event::Wrote {
        block: decide::BlockId("request".to_string()),
        by: decide::Outsider::Person,
        content: "Ask again.".to_string(),
        matters: true,
        value: None,
    }
}

fn left_to_owner(item: ItemNumber, name: &str, version: u64) -> BatchAct {
    handoff(item, (name, version), Reservation::OwnerDecision, "The owner decides.")
}

// A request held open across the architect's handoff is answered with the question's line, long before its time.
#[tokio::test(start_paused = true)]
async fn a_held_wait_is_answered_as_the_architect_leaves_a_question_to_the_owner() {
    let name = "release-wording";
    let Asked {
        dir,
        trial,
        driver,
        architect,
        item,
        ..
    } = asked_of_the_architect(&[name.to_string()], false);
    drop(driver);
    let agents = Unanswered::default();
    let running = serving(dir, &trial, &agents);
    let router = running.router.clone();
    crate::routes::pass(1000).await;
    let first = crate::routes::get_json(&router, "/api/v1/attention").await;
    assert!(naming(&first, "left", name).is_empty(), "{first}");
    let path = format!("/api/v1/attention?since={}&wait=600", marked(&first));
    let began = tokio::time::Instant::now();
    let held = tokio::spawn(async move { crate::routes::get_json(&router, &path).await });
    crate::routes::pass(1000).await;
    assert!(!held.is_finished(), "answered with nothing new");
    let batch = serde_json::json!({
        "why": "Record who decides.",
        "acts": [{
            "remark": item.to_string(),
            "question": name,
            "version": 1,
            "reserved_for_owner": "owner_decision",
            "text": "The owner decides the wording.",
        }],
    });
    let act = engine::Ask::Tool {
        name: "act".to_string(),
        input: batch.to_string(),
    };
    agents
        .take(architect)
        .ended(engine::Came::asks(vec![act]), engine::Spent::NOTHING);
    let answer = held.await.unwrap();
    assert!(began.elapsed() < std::time::Duration::from_secs(600), "{answer}");
    assert_eq!(naming(&answer, "left", name).len(), 1, "{answer}");
}

// Of one version: once, not again as the remark is written over; a new version is not listed until it is left too, and
// is then given once, to a mark that read in between and to one that did not.
#[tokio::test(start_paused = true)]
async fn a_left_question_is_given_once_for_each_version() {
    let name = "release-wording";
    let names = [name.to_string()];
    let Asked {
        dir,
        trial,
        mut driver,
        architect,
        item,
        work,
    } = asked_of_the_architect(&names, false);
    architect_does(&mut driver, architect, vec![left_to_owner(item, name, 1)]);
    let first = waited(dir.path(), &trial, None).await;
    let left = naming(&first, "left", name);
    assert_eq!(left.len(), 1, "{first}");
    assert_eq!(
        (&left[0]["version"], &left[0]["holds"]),
        (&Value::from(1), &Value::from(false))
    );
    assert!(naming(&first, "ahead", name).is_empty(), "{first}");
    let seen = marked(&first);

    // The architect writes over its remark, in other words.
    let over = handoff(
        item,
        (name, 1),
        Reservation::OwnerDecision,
        "The release is the owner's to word.",
    );
    architect_does(&mut driver, architect, vec![over]);
    let written_over = waited(dir.path(), &trial, Some(&seen)).await;
    assert!(naming(&written_over, "left", name).is_empty(), "{written_over}");

    happened(&mut driver, START, work, asked_anew());
    // The build's round is under way: the plan's next run begins once it returns.
    returns_of(&mut driver, work, "build", hand_in("code"));
    returns_of(&mut driver, work, "plan", asks(&names, false));
    let between = waited(dir.path(), &trial, Some(&seen)).await;
    assert!(naming(&between, "left", name).is_empty(), "{between}");
    let listed = crate::routes::get_json(&served(dir.path(), &trial).router, "/api/v1/reserved").await;
    assert!(!listed.to_string().contains(name), "{listed}");

    architect_does(&mut driver, architect, vec![left_to_owner(item, name, 2)]);
    for mark in [seen, marked(&between)] {
        let answer = waited(dir.path(), &trial, Some(&mark)).await;
        let left = naming(&answer, "left", name);
        assert_eq!(left.len(), 1, "{answer}");
        assert_eq!(left[0]["version"], 2);
        let after = waited(dir.path(), &trial, Some(&marked(&answer))).await;
        assert!(naming(&after, "left", name).is_empty(), "{after}");
    }
}

// A left question already given that comes to hold its work is said by the wait on the owner, once, and not by its own
// line again.
#[tokio::test(start_paused = true)]
async fn a_left_question_that_comes_to_hold_its_work_is_given_as_a_wait_once() {
    let name = "release-wording";
    let Asked {
        dir,
        trial,
        mut driver,
        architect,
        item,
        work,
        ..
    } = asked_of_the_architect(&[name.to_string()], false);
    architect_does(&mut driver, architect, vec![left_to_owner(item, name, 1)]);
    let first = waited(dir.path(), &trial, None).await;
    assert_eq!(naming(&first, "left", name).len(), 1, "{first}");
    // A return that deals with nothing and names the question leaves the work waiting for the answer.
    let mut built = engine::Came::hands_in(vec![]);
    built.dealt_with = Some(Vec::new());
    built.said.waits_for_questions = Some(vec![name.into()]);
    returns_of(&mut driver, work, "build", built);
    let holds = waited(dir.path(), &trial, Some(&marked(&first))).await;
    assert!(naming(&holds, "left", name).is_empty(), "{holds}");
    let wait = naming(&holds, "forAPerson", name);
    assert_eq!(wait.len(), 1, "{holds}");
    assert_eq!(wait[0]["waits"][0]["architect"], Value::Null);
    let after = waited(dir.path(), &trial, Some(&marked(&holds))).await;
    assert!(naming(&after, "forAPerson", name).is_empty(), "{after}");

    // The plan is asked again, and the build's next return ends its wait: the question holds nothing, and is not given.
    happened(&mut driver, START, work, asked_anew());
    returns_of(&mut driver, work, "plan", hand_in("plan"));
    let mut built = hand_in("code");
    built.said.waits_for_questions = Some(Vec::new());
    returns_of(&mut driver, work, "build", built);
    let stands = waited(dir.path(), &trial, None).await;
    assert_eq!(naming(&stands, "left", name)[0]["holds"], false, "{stands}");
    let stopped = waited(dir.path(), &trial, Some(&marked(&after))).await;
    assert!(naming(&stopped, "left", name).is_empty(), "{stopped}");
}

// A question that holds its work as it is left has its own line, and the wait on the owner is given again as the
// owner's.
#[tokio::test(start_paused = true)]
async fn a_holding_question_left_to_the_owner_is_given_as_left_and_as_a_wait_on_the_owner() {
    let name = "release-wording";
    let Asked {
        dir,
        trial,
        mut driver,
        architect,
        item,
        ..
    } = asked_of_the_architect(&[name.to_string()], true);
    let first = waited(dir.path(), &trial, None).await;
    architect_does(&mut driver, architect, vec![left_to_owner(item, name, 1)]);
    let answer = waited(dir.path(), &trial, Some(&marked(&first))).await;
    let left = naming(&answer, "left", name);
    assert_eq!(left.len(), 1, "{answer}");
    assert_eq!(left[0]["holds"], true);
    let wait = naming(&answer, "forAPerson", name);
    assert_eq!(wait.len(), 1, "{answer}");
    assert_eq!(wait[0]["waits"][0]["architect"], Value::Null);
}

#[tokio::test(start_paused = true)]
async fn each_left_question_of_a_work_has_a_line_of_its_own() {
    let names = ["first-wording".to_string(), "second-wording".to_string()];
    let Asked {
        dir,
        trial,
        mut driver,
        architect,
        item,
        work,
        ..
    } = asked_of_the_architect(&names, false);
    let acts = (names.iter().zip(1..))
        .map(|(name, version)| left_to_owner(item, name, version))
        .collect();
    architect_does(&mut driver, architect, acts);
    let first = waited(dir.path(), &trial, None).await;
    for name in &names {
        assert_eq!(naming(&first, "left", name).len(), 1, "{first}");
    }
    owner_answers(&mut driver, work, &names[0], 1);
    let answer = waited(dir.path(), &trial, Some(&marked(&first))).await;
    assert!(naming(&answer, "left", &names[1]).is_empty(), "{answer}");
}

// `reserved` lists those of every project that wait for an answer, with whether each holds its work, and goes on after
// the last it gave, though one of the first page was answered between the two reads.
#[tokio::test(start_paused = true)]
async fn reserved_lists_the_left_questions_of_every_project_and_passes_over_none_between_pages() {
    let many: Vec<String> = (1..=21).map(|n| format!("choice-{n:02}")).collect();
    let Asked {
        dir,
        trial,
        mut driver,
        architect,
        item,
        work,
    } = asked_of_the_architect(&many, false);
    let (other_root, other_architect) = started_architect_of(&mut driver, "other");
    let (held, held_work) = add_at(&mut driver, START, ("Choose", "other"), (&[other_root], &[]));
    let_on(&mut driver, START, held_work, "Choose.");
    let kept = ["held-choice".to_string(), "revoked-choice".to_string()];
    finish_round(&mut driver, START, held_work, asks_all(&kept));
    let acts = (many.iter().zip(1..))
        .map(|(name, version)| left_to_owner(item, name, version))
        .collect();
    architect_does(&mut driver, architect, acts);
    let acts = (kept.iter().zip(1..))
        .map(|(name, version)| left_to_owner(held, name, version))
        .collect();
    architect_does(&mut driver, other_architect, acts);

    let first = crate::routes::get_json(&served(dir.path(), &trial).router, "/api/v1/reserved").await;
    let questions = first["questions"].as_array().unwrap();
    assert_eq!((questions.len(), &first["more"]), (20, &Value::from(3)), "{first}");
    assert_eq!(
        (&questions[0]["question"], &questions[0]["holds"]),
        (&Value::from("choice-01"), &false.into())
    );
    let last = &questions[19];
    let after = format!(
        "{}/{}/{}",
        last["since"],
        last["of"]["work"],
        last["question"].as_str().unwrap()
    );
    // One of the first page, and the one the next page goes on after.
    owner_answers(&mut driver, work, "choice-01", 1);
    owner_answers(&mut driver, work, "choice-20", 20);
    let path = format!("/api/v1/reserved?after={after}");
    let next = crate::routes::get_json(&served(dir.path(), &trial).router, &path).await;
    let rest: Vec<(&str, &str, bool)> = (next["questions"].as_array().unwrap().iter())
        .map(|q| {
            let text = |key: &str| q[key].as_str().unwrap();
            (text("project"), text("question"), q["holds"].as_bool().unwrap())
        })
        .collect();
    assert_eq!(
        rest,
        [
            ("trial", "choice-21", false),
            ("other", "held-choice", true),
            ("other", "revoked-choice", true),
        ],
        "{next}"
    );

    let revoked = handoff(
        held,
        ("revoked-choice", 2),
        Reservation::NoLongerReserved,
        "The architect's.",
    );
    architect_does(&mut driver, other_architect, vec![revoked]);
    let whole = crate::routes::get_json(&served(dir.path(), &trial).router, "/api/v1/reserved").await;
    let names: Vec<&str> = (whole["questions"].as_array().unwrap().iter())
        .map(|q| q["question"].as_str().unwrap())
        .collect();
    assert_eq!(names.first(), Some(&"choice-02"), "{whole}");
    assert!(!names.contains(&"choice-20"), "{whole}");
    let rest = crate::routes::get_json(&served(dir.path(), &trial).router, &path)
        .await
        .to_string();
    assert!(
        rest.contains("held-choice") && !rest.contains("revoked-choice"),
        "{rest}"
    );
    driver
        .happened_by(Time(START), held_work, None, engine::Event::Cancelled { why: None })
        .unwrap();
    let last = crate::routes::get_json(&served(dir.path(), &trial).router, &path).await;
    let listed = last.to_string();
    assert!(
        listed.contains("choice-21") && !listed.contains("held-choice"),
        "{last}"
    );
}

// The question first asked longest ago comes first, though its work and its name come after the other's.
#[tokio::test(start_paused = true)]
async fn reserved_lists_the_question_asked_longest_ago_first() {
    let trial = asking_trial(&[]);
    let dir = in_memory_dir();
    let mut driver = open_with_architect(dir.path(), &trial, false, None, START);
    let (root, architect) = started_architect(&mut driver);
    driver.set_architect_answers(Time(START), true).unwrap();
    let (later, later_work) = add_at(&mut driver, START, ("Choose later", "trial"), (&[root], &[]));
    let (earlier, earlier_work) = add_at(&mut driver, START, ("Choose earlier", "trial"), (&[root], &[]));
    let_on(&mut driver, START, later_work, "Choose.");
    let_on(&mut driver, START, earlier_work, "Choose.");
    let (first, second) = (["b-first".to_string()], ["a-second".to_string()]);
    finish_round(&mut driver, START, earlier_work, asks(&first, false));
    finish_round(&mut driver, START + 1000, later_work, asks(&second, false));
    let acts = vec![
        left_to_owner(earlier, &first[0], 1),
        left_to_owner(later, &second[0], 1),
    ];
    architect_does(&mut driver, architect, acts);
    let listed = crate::routes::get_json(&served(dir.path(), &trial).router, "/api/v1/reserved").await;
    let names: Vec<&str> = (listed["questions"].as_array().unwrap().iter())
        .map(|q| q["question"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["b-first", "a-second"], "{listed}");
}

// A work whose state cannot be worked out has not ended: its left question is still given and listed, with no word on
// whether it holds the work, and is not given again, neither then nor once the work can be read.
#[tokio::test(start_paused = true)]
async fn a_left_question_of_a_work_that_cannot_be_read_is_listed_and_given_once() {
    use crate::routes::broken::{MissingWorkData, Unreadable};

    let name = "release-wording";
    let Asked {
        dir,
        trial,
        mut driver,
        architect,
        item,
        work,
    } = asked_of_the_architect(&[name.to_string()], false);
    architect_does(&mut driver, architect, vec![left_to_owner(item, name, 1)]);
    // The work is paused with no round under way, so that the engine saves nothing of it as it starts.
    returns_of(&mut driver, work, "build", hand_in("code"));
    engine_paused(&mut driver, START, work, "Stop here.");
    let readable = waited(dir.path(), &trial, None).await;
    let copy = copied(dir.path());
    let store = Unreadable {
        store: Store::open(copy.path().join("store.sqlite")).unwrap(),
        missing: MissingWorkData::Given,
    };
    let running = serving_over(Box::new(store), copy, &trial, &Unanswered::default());
    let get = |path: String| {
        let router = running.router.clone();
        async move { crate::routes::get_json(&router, &path).await }
    };
    let items = get("/api/v1/items".to_string()).await.to_string();
    assert!(items.contains(r#""kind":"broken""#), "{items}");
    let since = get(format!("/api/v1/attention?since={}", marked(&readable))).await;
    assert!(naming(&since, "left", name).is_empty(), "{since}");
    let whole = get("/api/v1/attention".to_string()).await;
    let left = naming(&whole, "left", name);
    assert_eq!(left.len(), 1, "{whole}");
    assert_eq!(left[0]["holds"], Value::Null);
    let listed = get("/api/v1/reserved".to_string()).await;
    assert_eq!(listed["questions"][0]["question"], name, "{listed}");
    assert_eq!(listed["questions"][0]["holds"], Value::Null, "{listed}");
    let after = waited(dir.path(), &trial, Some(&marked(&whole))).await;
    assert!(naming(&after, "left", name).is_empty(), "{after}");
}
