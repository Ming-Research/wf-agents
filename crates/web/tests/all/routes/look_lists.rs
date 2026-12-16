//! The views of the tool `look` that list what stands in a project: what happened in it (`recent`), the items that
//! could be let on now (`startable`), where a text is mentioned (`search`), the observations no item has taken in
//! (`observations`) and what waits on the owner (`owner`). Each is worked out from a driver over a store of items added
//! here, in the words of the repository's file of the tool, as the views of `routes::look` are.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::Value;
use store::{ItemNumber, NewObservation, ObservationChange, Observations, Storage, Store, WorkNumber};
use work::{Acted, Actor, Time};

use crate::routes::look::{
    add, asked_in, first_view, happened, home, in_memory_dir, look, looking, opened, opened_in_memory, opus,
};
use crate::routes::{START, project_slots, trial_dir, trial_has_with_words};

const S: u64 = 1000;
const HOUR: u64 = 3_600_000;
const DAY: u64 = 86_400_000;

/// An item of the trial flow, added by the owner at this time under these items, depending on those, with the reason
/// given, and its pause waiting for these items.
fn add_at(
    driver: &mut driver::Driver,
    at: u64,
    (title, project): (&str, &str),
    (under, depends_on): (&[ItemNumber], &[ItemNumber]),
    (why, waits_for): (Option<&str>, &[ItemNumber]),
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
        why: why.map(str::to_string),
        waits_for: waits_for.to_vec(),
        ..driver::NewItem::default()
    };
    let (item, work, _, _) = driver.add(Time(at), new, &Actor::Owner).unwrap();
    (item, work)
}

/// The owner changes these items at this time, for this reason.
fn change(driver: &mut driver::Driver, at: u64, why: &str, asked: Vec<(ItemNumber, driver::Asked)>) {
    driver.change(Time(at), Some(why), &Actor::Owner, asked).unwrap();
}

/// The owner lets the work on at this time, for this reason.
fn let_on(driver: &mut driver::Driver, at: u64, work: WorkNumber, why: &str) {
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
        waits_on_owner: false,
    };
    happened(driver, at, work, paused);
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
// given: a cancel, an adding under the project's root, a letting on, a change of a title and the adding with its own
// reason; the change of the root that its adding made is said by the adding alone; another project's items are not
// given, and a day back leaves out what happened before it. Fails where a line is missing, out of order, of another
// project, or given twice.
#[test]
fn what_happened_is_given_newest_first_with_who_and_why_and_only_of_the_project() {
    let (_dir, mut driver) = opened();
    let trial = home(&mut driver, "trial");
    let other = home(&mut driver, "other");
    let day = START + 2 * DAY;
    let (old, _) = add_at(
        &mut driver,
        START,
        ("Keep the old list", "trial"),
        (&[trial], &[]),
        (None, &[]),
    );
    let first = (Some("The first part of the root."), &[][..]);
    let (a, a_work) = add_at(
        &mut driver,
        day + HOUR,
        ("Write the greeting", "trial"),
        (&[trial], &[]),
        first,
    );
    let title = driver::Asked::Item(store::ItemChange::Title("Write the greeting plainly".to_string()));
    change(&mut driver, day + 2 * HOUR, "A plainer title.", vec![(a, title)]);
    let_on(&mut driver, day + 3 * HOUR, a_work, "Its turn has come.");
    let (b, _) = add_at(
        &mut driver,
        day + 4 * HOUR,
        ("Write the farewell", "trial"),
        (&[trial], &[]),
        (None, &[]),
    );
    let (hidden, _) = add_at(
        &mut driver,
        day + 4 * HOUR,
        ("Hidden work", "other"),
        (&[other], &[]),
        (None, &[]),
    );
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
            format!("{a_named} let on, by the owner: Its turn has come."),
            format!("{a_named} changed: titled \"Write the greeting plainly\", by the owner: A plainer title."),
            format!("{a_named} added under {trial}, by the owner: The first part of the root."),
            format!("{old} \"Keep the old list\" added under {trial}, by the owner\n"),
            format!("{trial} \"Deliver trial\" added at the top of its project's tree, by the owner: The root"),
        ],
    );
    assert!(!view.contains("made to depend on"), "{view}");
    assert!(
        !view.contains(&hidden.to_string()) && !view.contains(&other.to_string()),
        "{view}"
    );
    let lines = entries(view);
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
        let (item, _) = add_at(
            &mut driver,
            day + n * S,
            (&title, "trial"),
            (&[trial], &[]),
            (None, &[]),
        );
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
    let whole = entries(first_view(&whole));
    assert!(whole.len() > 20, "{whole:?}");
    let bound = 1200;
    let looking = looking(|bounds| bounds.recent = bound);
    let pieces = pieces(&driver, &looking, now, r#"[{"recent": 0}]"#, bound);
    assert!(pieces.len() > 2, "{pieces:?}");
    let given: Vec<String> = pieces.iter().flat_map(|piece| entries(piece)).collect();
    assert_eq!(given, whole);
}

// The items that could be let on now are those paused whose dependencies all ended, of the asking project only, the one
// more items not paused wait for first; a paused item whose pause waits for an item not ended is counted apart; then
// the project's slots, and the works going on with what each does, but the root, which only delivers, and that the
// files they changed are not known to the view. Fails where an item that cannot start is listed, where the order is not
// by the items not paused that wait, or where another project's item is listed.
#[test]
fn the_items_that_could_start_come_in_the_order_of_what_waits_for_them_then_the_slots_and_the_works_going_on() {
    let (_dir, mut driver) = opened();
    let root = home(&mut driver, "trial");
    let other = home(&mut driver, "other");
    // The greeting stands under the item that uses it, so that the root reaches it by one way only.
    let (x, x_work) = add(&mut driver, ("Use the greeting", "trial", "Use it."), &[root], &[]);
    let (a, _) = add(&mut driver, ("Write the greeting", "trial", "Greet."), &[x], &[]);
    let (b, _) = add(&mut driver, ("Write the farewell", "trial", "Part."), &[root], &[]);
    let (d, _) = add(
        &mut driver,
        ("Choose the farewell's words", "trial", "Words."),
        &[b],
        &[],
    );
    let waits = (Some("It waits for the greeting."), &[a][..]);
    let (p, _) = add_at(
        &mut driver,
        START,
        ("Wait for the greeting", "trial"),
        (&[root], &[]),
        waits,
    );
    let (o, _) = add(&mut driver, ("Other work", "other", "Elsewhere."), &[other], &[]);
    let root_work = driver
        .works()
        .find(|kept| kept.item.number == root)
        .unwrap()
        .head
        .number;
    happened(&mut driver, START + S, root_work, engine::Event::Resumed);
    happened(&mut driver, START + S, x_work, engine::Event::Resumed);
    let looking = looking(|_| {});
    let result = look(&driver, &looking, START + HOUR, "trial", r#"[{"startable": 0}]"#);
    let view = first_view(&result);
    assert!(
        view.starts_with("Could be let on now in trial, 2, by how many items not paused"),
        "{view}"
    );
    in_order(
        view,
        &[
            format!("\n- {a} \"Write the greeting\": level 2; items not paused that wait for it: 2; added 1h 00m ago"),
            format!("\n- {d} \"Choose the farewell's words\": level 2; items not paused that wait for it: 1;"),
            "\nPaused items whose pause waits for items to merge or be cancelled: 1.".to_string(),
            "\nSlots of trial: 10, ".to_string(),
            "\nWorks going on, 1:".to_string(),
            format!("\n- {x} \"Use the greeting\", {x_work}: "),
            "\nThe files each work changed are not known to this view".to_string(),
        ],
    );
    for not in [b, p, o, root] {
        assert!(!view.contains(&format!("- {not} ")), "{not}: {view}");
    }
}

// A pause for the owner excludes the work from the architect's list even under a later ordinary pause. An ordinary
// pause can mention the owner in its reason, and the owner can still see all three works as candidates.
#[test]
fn startable_excludes_works_paused_for_the_owner_even_under_an_ordinary_pause() {
    let mut driver = opened_in_memory();
    let root = home(&mut driver, "trial");
    let (direct, direct_work) = add(&mut driver, ("Pick an account", "trial", "Pick one."), &[root], &[]);
    let (layered, layered_work) = add(&mut driver, ("Pick a model", "trial", "Pick one."), &[root], &[]);
    let reason = "Wait for the owner to schedule it.";
    let (ordinary, _) = add_at(
        &mut driver,
        START,
        ("Write the greeting", "trial"),
        (&[root], &[]),
        (Some(reason), &[]),
    );
    for work in [direct_work, layered_work] {
        happened(
            &mut driver,
            START + S,
            work,
            engine::Event::Paused {
                by: decide::Pauser::Person,
                why: Some("The owner chooses which one to use.".to_string()),
                waits_for: Vec::new(),
                batch: None,
                waits_on_owner: true,
            },
        );
    }
    happened(
        &mut driver,
        START + 2 * S,
        layered_work,
        engine::Event::Paused {
            by: decide::Pauser::Person,
            why: Some("Leave this paused for now.".to_string()),
            waits_for: Vec::new(),
            batch: None,
            waits_on_owner: false,
        },
    );

    let candidates = web::plan::Candidates::of(&driver);
    assert_eq!(candidates.total, 3);
    let items: BTreeSet<_> = candidates.rows.iter().map(|candidate| candidate.row.item).collect();
    assert_eq!(items, BTreeSet::from([direct.0, layered.0, ordinary.0]));
    let looking = looking(|_| {});
    let result = look(&driver, &looking, START + HOUR, "trial", r#"[{"startable": 0}]"#);
    let view = first_view(&result);
    let lines = entries(view);
    assert!(
        lines
            .iter()
            .all(|line| !line.starts_with(&format!("- {direct} ")) && !line.starts_with(&format!("- {layered} "))),
        "{view}"
    );
    assert!(view.starts_with("Could be let on now in trial, 1, "), "{view}");
    let [line] = lines.as_slice() else {
        panic!("expected one candidate: {view}");
    };
    assert!(
        line.starts_with(&format!("- {ordinary} ")) && line.contains(reason),
        "{view}"
    );
}

// Read the same project at each step. The engine-held draft also supplies the unfinished item both later pauses wait for.
#[test]
fn startable_excludes_root_and_engine_holds_and_counts_only_ordinary_waits() {
    let mut driver = opened_in_memory();
    let root = home(&mut driver, "trial");
    let looking = looking(|_| {});
    let read = |driver: &driver::Driver| look(driver, &looking, START + HOUR, "trial", r#"[{"startable": 0}]"#);

    let root_alone = read(&driver);
    let (draft, work) = add(&mut driver, ("Write the draft", "trial", "Write it."), &[root], &[]);
    let_on(&mut driver, START + S, work, "It is ready.");
    engine_paused(&mut driver, START + 2 * S, work, "The round failed.");
    let engine_hold = read(&driver);
    happened(
        &mut driver,
        START + 3 * S,
        work,
        engine::Event::Paused {
            by: decide::Pauser::Person,
            why: Some("Leave it paused for now.".to_string()),
            waits_for: Vec::new(),
            batch: None,
            waits_on_owner: false,
        },
    );
    let layered_hold = read(&driver);

    let wait_for_draft = |driver: &mut driver::Driver, title, waits_on_owner, at| {
        let (_, work) = add(driver, (title, "trial", "Read it."), &[root], &[]);
        happened(
            driver,
            at,
            work,
            engine::Event::Paused {
                by: decide::Pauser::Person,
                why: Some("Wait for the draft.".to_string()),
                waits_for: vec![draft.0],
                batch: None,
                waits_on_owner,
            },
        );
    };
    wait_for_draft(&mut driver, "Choose a draft", true, START + 4 * S);
    let owner_wait = read(&driver);
    wait_for_draft(&mut driver, "Check the draft", false, START + 5 * S);
    let ordinary_wait = read(&driver);

    let none_ready = "No item of trial could be let on now.";
    let waiting_line = "Paused items whose pause waits for items to merge or be cancelled:";
    let one_waiting = format!("{waiting_line} 1.");
    let mut wrong = Vec::new();
    for (case, result) in [
        ("root alone", root_alone),
        ("engine hold", engine_hold),
        ("layered hold", layered_hold),
    ] {
        let view = first_view(&result);
        if !view.starts_with(none_ready) {
            wrong.push(format!("{case}: expected no ready work\n{view}"));
        }
    }
    for (case, result, expected) in [
        ("only the owner pause waits", owner_wait, None),
        (
            "an ordinary pause also waits",
            ordinary_wait,
            Some(one_waiting.as_str()),
        ),
    ] {
        let view = first_view(&result);
        if view.lines().find(|line| line.starts_with(waiting_line)) != expected {
            wrong.push(format!("{case}: expected {expected:?}\n{view}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

// The items that could be let on now past the view's bound are cut at a line, and say how many lines are left out.
// Fails where the view passes its bound or leaves lines out unsaid.
#[test]
fn the_items_that_could_start_past_their_bound_say_how_many_lines_are_left_out() {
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
    let bound = 450;
    let looking = looking(|bounds| bounds.startable = bound);
    let result = look(&driver, &looking, START + HOUR, "trial", r#"[{"startable": 0}]"#);
    let view = first_view(&result);
    assert!(view.len() <= bound, "{} bytes: {view}", view.len());
    assert!(view.starts_with("Could be let on now in trial, 4, "), "{view}");
    let left = (view.lines().last())
        .and_then(|line| line.strip_prefix("(Lines left out past the view's bound: "))
        .and_then(|rest| rest.strip_suffix(".)"))
        .and_then(|count| count.parse::<usize>().ok())
        .expect("the last line says how many are left out");
    let given = entries(view).len();
    assert!(given > 0, "the view is cut after a line of an item: {view}");
    // Every candidate's line, of which some were given, and the lines of the slots, of the works going on, none here,
    // and of the files they changed.
    assert_eq!(given + left, 4 + 3, "{view}");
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
            "\n  Line one.\n  Line two.\n  Line three.\n".to_string(),
            format!("  (Lines left out: 2; ask `{{\"observations\":{slow}}}`.)"),
        ],
    );
    assert!(
        !view.contains("Line four.") && !view.contains(&format!("O{taken} ")),
        "{view}"
    );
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
            "talks",
            "tree",
            "words",
        ]),
        acts: names(&["place", "adopt"]),
        tools: names(&["act", "look", "query", "version"]),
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
        "../data/of_a_cell/words.toml".to_string(),
        include_str!("../../../../../flow/data/of_a_cell/words.toml").to_string(),
    );
    let plan = source.cells.get_mut("plan").unwrap();
    *plan = plan
        .replace(
            "watches = [\"request\"]",
            "watches = [\"request\", \"plan_questions\", \"plan_words\"]",
        )
        .replace(
            "outputs = [\"plan\"]",
            "outputs = [\"plan\", \"plan_questions\", \"plan_words\"]",
        );
    plan.push_str("\nplan_questions = \"all\"\nplan_words = \"all\"\n");
    let mut trial = flow::compile(&source, &trial_has_with_words(&source)).unwrap();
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
        driver::ToolWords {
            withdraw_owner_wait: true,
            ..Default::default()
        },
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
    let (root, architect, _, _) = driver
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
    let (late_item, late) = add(
        &mut driver,
        ("Late work ready to resume", "trial", "Do the work."),
        &[root],
        &[],
    );
    engine_paused(&mut driver, START + S, late, "The round failed.");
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

#[test]
fn look_finds_and_rechecks_the_architects_own_marks_with_answering_off() {
    let questions = ["owner-review".to_string()];
    let trial = asking_trial(&questions);
    let dir = in_memory_dir();
    let mut driver = open_with_architect(dir.path(), &trial, false, None, START);
    let (root, architect) = started_architect(&mut driver);
    assert!(!driver.architect_answers());
    let (item, work) = add(&mut driver, ("Choose a part", "trial", "Build a part."), &[root], &[]);
    let_on(&mut driver, START, work, "Ask the separate question.");
    finish_round(&mut driver, START, work, asks_all(&questions));
    engine_paused(&mut driver, START, work, "The engine needs a separate release.");
    let maker = Actor::Architect {
        project: "trial".to_string(),
        work: architect.0,
        run: decide::RunId(1),
        call: decide::HaltId(1),
    };
    let at = START + S;
    let pause = |driver: &mut driver::Driver, (item, work), by: &Actor, why: &str, mark: bool| {
        driver
            .happened_by(
                Time(at),
                work,
                Some(&Acted::by(by.clone())),
                engine::Event::Paused {
                    by: decide::Pauser::Person,
                    why: Some(why.to_string()),
                    waits_for: Vec::new(),
                    batch: None,
                    waits_on_owner: mark,
                },
            )
            .unwrap();
        let pause = decide::owner_hold(&driver.work(work).unwrap().work.records).unwrap().at;
        driver::owner::OwnerPauseRef { item, pause }
    };
    let first = pause(&mut driver, (item, work), &maker, "Choose a part.", true);
    let told_work = add(
        &mut driver,
        ("Decide the format", "trial", "Draft the note."),
        &[root],
        &[],
    );
    let told = pause(&mut driver, told_work, &maker, "Choose the format.", true);
    driver.set_architect_answers(Time(at), true).unwrap();
    let query = serde_json::json!([{"owner": 0, "wait": first.to_string()}]).to_string();
    finish_round(
        &mut driver,
        at,
        architect,
        engine::Came::asks(vec![engine::Ask::Tool {
            name: "look".to_string(),
            input: query.clone(),
        }]),
    );
    let halt = driver.work(architect).unwrap().work.records.halted.last().unwrap().halt;
    assert!(
        driver
            .check_owner_wait(architect, Some(halt), &first.to_string(), &Default::default())
            .delivered
    );
    driver.set_architect_answers(Time(at), false).unwrap();
    let second = pause(&mut driver, (item, work), &maker, "Choose a revised part.", true);
    pause(
        &mut driver,
        (item, work),
        &maker,
        "Keep it paused for follow-up work.",
        false,
    );
    let other_work = add(
        &mut driver,
        ("Choose a priority", "trial", "Plan the order."),
        &[root],
        &[],
    );
    let foreign = pause(&mut driver, other_work, &Actor::Owner, "Choose a priority.", true);
    let views = looking(|bounds| bounds.owner = 125);
    let general = look(&driver, &views, at, "trial", r#"[{"owner":0}]"#);
    assert!(general.contains("Lines left out"), "{general}");
    let item_view = look(
        &driver,
        &views,
        at,
        "trial",
        &serde_json::json!([{"item": item.0, "part": "now"}]).to_string(),
    );
    assert!(item_view.contains(&second.to_string()), "{item_view}");
    assert!(!item_view.contains(&first.to_string()), "{item_view}");

    let check = |driver: &driver::Driver, reference: driver::owner::OwnerPauseRef| {
        driver.check_owner_wait(architect, None, &reference.to_string(), &Default::default())
    };
    let delivered = driver.check_owner_wait(architect, Some(halt), &first.to_string(), &Default::default());
    assert!(matches!(delivered.status, driver::OwnerWaitStatus::Gone(_)));
    assert!(delivered.delivered);
    assert!(matches!(
        check(&driver, second).status,
        driver::OwnerWaitStatus::Waiting(_)
    ));
    let unchecked = driver.check_owner_wait(architect, Some(halt), &foreign.to_string(), &Default::default());
    assert!(matches!(unchecked.status, driver::OwnerWaitStatus::Unrecognized));
    assert!(!unchecked.delivered && unchecked.current.is_none());
    for (work, reference) in [(work, second), (told_work.1, told)] {
        driver
            .happened_by(
                Time(at),
                work,
                Some(&Acted::by(maker.clone())),
                engine::Event::WithdrewOwnerWait {
                    pause: reference.pause,
                    by: maker.clone(),
                },
            )
            .unwrap();
    }
    drop(driver);

    let reopened = open_with_architect(dir.path(), &trial, false, None, at + S);
    for reference in [first, second] {
        let checked = check(&reopened, reference);
        assert!(matches!(
            (reference == second, checked.status),
            (true, driver::OwnerWaitStatus::Withdrawn(_)) | (false, driver::OwnerWaitStatus::Gone(_))
        ));
        assert!(!checked.delivered);
        assert_eq!(checked.current.unwrap().0, work);
    }
    let kept = reopened.work(work).unwrap();
    assert!(decide::paused(&kept.work.records));
    assert!(decide::owner_wait_before(&kept.work.records, None).is_none());
    assert!(decide::engine_hold(&kept.work.records).is_some());
    let query = serde_json::json!([
        {"owner": 0, "wait": first.to_string()},
        {"owner": 0, "wait": second.to_string()},
        {"owner": 0, "wait": told.to_string()},
        {"owner": 0}
    ])
    .to_string();
    let (spoken, proof) = service::Views::look_call(
        &looking(|_| {}),
        &reopened,
        Time(at + S),
        (architect, Some("trial")),
        halt,
        &query,
        None,
    );
    assert!(
        spoken.contains(&format!("{first} no longer waits on the owner.")),
        "{spoken}"
    );
    assert!(spoken.contains(&format!("{second} was withdrawn.")), "{spoken}");
    assert!(spoken.contains(&format!("{told} was withdrawn.")), "{spoken}");
    assert_eq!(
        spoken.matches("Keep it paused for follow-up work.").count(),
        2,
        "{spoken}"
    );
    assert!(spoken.contains("owner-review"), "{spoken}");
    assert!(spoken.contains("The engine needs a separate release."), "{spoken}");
    assert_eq!(
        proof,
        [(work, first), (told_work.1, told)].map(|(work, reference)| decide::records::WaitDisposition {
            work: work.0,
            reference: reference.to_string(),
        })
    );

    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow");
    let mut legacy = flow::read(&root.join("architect")).unwrap();
    for (tool, keys) in [
        ("act", ["withdraw_owner_wait", "owner_wait_reference"]),
        ("look", ["exact_wait_withdrawn", "course_owner_wait_withdrawn"]),
    ] {
        let text = legacy.files.get_mut(&format!("../agents/tools/{tool}.toml")).unwrap();
        *text = text
            .lines()
            .filter(|line| !keys.iter().any(|key| line.starts_with(&format!("{key} = "))))
            .map(|line| format!("{line}\n"))
            .collect();
    }
    flow::agents::keep_owner_wait_compatibility(&mut legacy).unwrap();
    let held = flow::agents::held_of(&legacy.files());
    assert!(held.contains_key("agents/compat/owner-wait.toml"));
    let mut stored = flow::agents::from_files(&root, &held).unwrap();
    let tool = stored.tools.remove("look").unwrap();
    let wording = tool.texts["course_owner_wait_withdrawn"].clone();
    let old = web::look::Looking::new(tool, crate::routes::levels(), Vec::new()).unwrap();
    let older_view = |input: &str| {
        service::Views::look_call(
            &old,
            &reopened,
            Time(at + S),
            (architect, Some("trial")),
            halt,
            input,
            None,
        )
    };
    assert_eq!(older_view(&query), (spoken, proof));
    let course = serde_json::json!([{"item": item.0, "part": "course"}]).to_string();
    let (older_course, _) = older_view(&course);
    assert!(older_course.contains(&wording), "{older_course}");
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
    let (_late_item, late) = add(
        &mut driver,
        ("Late work ready to resume", "trial", "Do the work."),
        &[root],
        &[],
    );
    engine_paused(&mut driver, START + S, late, "The round failed.");
    let at = START + HOUR;
    driver.set_architect_answers(Time(at), true).unwrap();
    let reference = |driver: &driver::Driver, text: &str| {
        driver
            .work(architect)
            .unwrap()
            .work
            .contents
            .iter()
            .find(|((block, _), entry)| block.as_str() == "owner_waits" && entry.contains(text))
            .unwrap()
            .1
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
        service::Views::look_call(bound, driver, Time(at), asking, halt, input, None)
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
    let (result, proof) = service::Views::look_call(&bound, &driver, now, asking, halt, &input, None);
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
    let (item, work) = add(&mut driver, ("Resume work", "trial", "Plan the work."), &[root], &[]);
    engine_paused(&mut driver, START + S, work, "The round failed.");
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
        service::Views::look_call(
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

    // An invalid return is sent back. Only after a slot frees up does the same run begin its next round.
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
    assert_eq!(driver.held(work), Some(decide::Holder::Slot));
    assert!(pending_round(&driver, work).is_none());

    let started_at = returned_at + S;
    driver.set_slots(Time(started_at), "trial", 10).unwrap();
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
        service::Views::look_call(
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
        (r#"{"startable": 3}"#, "`startable` holds 3, which it does not take"),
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
            "it names no view: the views are `item`, `items`, `text`, `recent`, `startable`, `search`, \
             `observations`, `owner`, `pulls`, `main`, `accounts`",
        ),
    ] {
        let result = look(&driver, &looking, START, "trial", &format!("[{input}]"));
        let view: Value = serde_json::from_str(input).unwrap();
        assert!(result.contains(&format!("## {view}\nNot given: {why}.")), "{result}");
    }
}
