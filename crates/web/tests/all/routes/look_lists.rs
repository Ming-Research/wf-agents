//! The views of the tool `look` that list what stands in a project: what happened in it (`recent`), the items that
//! could be let on now (`startable`), where a text is mentioned (`search`), the observations no item has taken in
//! (`observations`) and what waits on the owner (`owner`). Each is worked out from a driver over a store of items added
//! here, in the words of the repository's file of the tool, as the views of `routes::look` are.

use std::collections::BTreeSet;

use serde_json::Value;
use store::{ItemNumber, NewObservation, ObservationChange, Observations, WorkNumber};
use work::{Acted, Actor, Time};

use crate::routes::START;
use crate::routes::look::{add, asked_in, first_view, happened, home, look, looking, opened};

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
            Some(next) => input = next,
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
// the reasons given, the talks and the project's observations not taken in, one line each with the text around it;
// ended items only where every one is asked; and of another project only titles and backgrounds, never its talk.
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
    change(
        &mut driver,
        START + 3 * S,
        "Not needed.",
        vec![(c, driver::Asked::Cancel)],
    );
    let (b, b_work) = add(&mut driver, ("Show the greeting", "other", "Show it."), &[other], &[]);
    happened(&mut driver, START + 4 * S, b_work, talked("A greeting kept secret."));
    let o = observe(
        &dir,
        START,
        ("Greeting cut", &[], "trial", "The greeting is cut at 80 characters."),
    );
    let looking = looking(|_| {});
    let now = START + HOUR;
    let result = look(&driver, &looking, now, "trial", r#"[{"search": "GREETING"}]"#);
    let view = first_view(&result);
    let scope = "the items of trial not ended, their talks and the observations of trial no item has taken in";
    assert!(
        view.starts_with(&format!("Matches of \"GREETING\" in {scope}, 6 in all:")),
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
        view.contains(", 7 in all:") && view.contains(&format!("- {c} \"Drop the old greeting\", title")),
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

// One observation past the view's bound is cut, saying how many bytes are left and the view that gives the rest; asked
// by that view, the next piece goes on where the first ended, and the pieces together are its text whole. Fails where a
// piece passes the bound, or a byte is lost or given twice between pieces.
#[test]
fn one_observation_past_its_bound_is_given_in_pieces_that_make_its_text_whole() {
    let (dir, driver) = opened();
    let text: String = (1..=60)
        .map(|n| format!("Line {n:02} of a long finding, which is cut into pieces.\n"))
        .collect();
    let text = text.trim_end().to_string();
    let number = observe(&dir, START, ("Long finding", &[], "trial", &text));
    let bound = 1000;
    let looking = looking(|bounds| bounds.observations = bound);
    let first = format!(r#"[{{"observations": {number}}}]"#);
    let pieces = pieces(&driver, &looking, START + HOUR, &first, bound);
    assert!(pieces.len() > 2, "{pieces:?}");
    let mut whole = String::new();
    for piece in &pieces {
        let (head, body) = piece.split_once('\n').expect("a head");
        assert!(head.ends_with(&format!("; {} bytes:", text.len())), "{head}");
        let body = body.rsplit_once("\n(Cut here, ").map_or(body, |(body, _)| body);
        whole.push_str(body);
    }
    assert_eq!(whole, text);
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

// A view's own key holding what the view does not take, a search of no words, a key another view takes, and a key one
// view takes only with another value of its own are each refused, saying why. Fails where such a request is run.
#[test]
fn a_list_view_asked_with_what_it_does_not_take_is_refused_saying_why() {
    let (_dir, driver) = opened();
    let looking = looking(|_| {});
    for (input, why) in [
        (r#"{"startable": 3}"#, "`startable` holds 3, which it does not take"),
        (r#"{"owner": 1}"#, "`owner` holds 1, which it does not take"),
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
             `observations`, `owner`, `pulls`, `main`",
        ),
    ] {
        let result = look(&driver, &looking, START, "trial", &format!("[{input}]"));
        let view: Value = serde_json::from_str(input).unwrap();
        assert!(result.contains(&format!("## {view}\nNot given: {why}.")), "{result}");
    }
}
