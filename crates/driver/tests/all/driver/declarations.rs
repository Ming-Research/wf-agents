//! What the driver does with a reading of a project's declaration that the engine made: keeps it for its launch, and,
//! where it is the first reading of a declaration the engine cannot use after the engine started, says so in an
//! observation of the engine's own project, in the words beside the flows.

use store::{DeclarationReading, Storage};

use super::test_times::{ENGINE, observed_works};
use super::*;

/// A reading of the project's declaration, this text of it, at this commit; unusable for this reason where one is given.
fn reading(commit: &str, text: &str, unusable: Option<&str>, start: bool) -> DeclarationReading {
    DeclarationReading {
        project: PROJECT.to_string(),
        commit: commit.to_string(),
        text: Some(format!("# {text}\n")),
        unusable: unusable.map(str::to_string),
        start,
    }
}

/// Keeps the reading, and says whether an observation was added.
fn kept(h: &mut H, read: &DeclarationReading) -> bool {
    let now = h.now();
    h.dm().keep_declaration(now, ENGINE, read).expect("the reading is kept")
}

// The readings are kept for the launch the driver runs on whether the engine holds a work or not; a reading of a
// declaration that cannot be used, made after the start, is said once in an observation of the engine's own project
// that `wait` lists, in the flow's words with the project, the commit and why, and the same text read at another commit,
// or at the start of another launch, says it no more; the start's own reading says nothing. Fails where a reading is not
// kept with no work held, where the words are not the flow's, or where one declaration is said twice.
#[test]
fn an_unusable_declaration_is_said_once_in_the_flows_words_and_each_reading_is_kept_with_no_work_held_too() {
    let mut h = H::new();
    assert!(!kept(&mut h, &reading("aaaaaaa", "good", None, true)));
    assert!(kept(
        &mut h,
        &reading("bbbbbbb", "broken", Some("unknown key `nonsense`."), false)
    ));
    assert!(!kept(
        &mut h,
        &reading("ccccccc", "broken", Some("unknown key `nonsense`."), false)
    ));
    let said = h.reader.engine_observations().expect("the observations are read");
    assert_eq!(said.len(), 1);
    assert_eq!(said[0].project.as_deref(), Some(ENGINE));
    assert_eq!(said[0].reported_by.as_deref(), Some(PROJECT));
    assert_eq!(
        said[0].title.as_deref(),
        Some("The declaration of one on main cannot be used by this engine")
    );
    assert!(
        said[0].text.contains("at the commit bbbbbbb of its main") && said[0].text.contains("unknown key `nonsense`."),
        "{}",
        said[0].text
    );
    assert_eq!(observed_works(&h), [None]);
    // Another launch of the engine, on the same store, reads the same text at its start, and the project is held.
    h.reopen();
    assert!(!kept(
        &mut h,
        &reading("ccccccc", "broken", Some("unknown key `nonsense`."), true)
    ));
    assert!(!kept(
        &mut h,
        &reading("ddddddd", "broken", Some("unknown key `nonsense`."), false)
    ));
    assert_eq!(h.reader.engine_observations().expect("read").len(), 1);
    let rows = h.reader.declaration_readings(PROJECT).expect("the readings are read");
    let commits: Vec<(&str, u64)> = rows.iter().map(|row| (row.commit.as_str(), row.launch.0)).collect();
    assert_eq!(commits, [("aaaaaaa", 1), ("bbbbbbb", 1), ("ccccccc", 2)]);
    // A work of the project holds the same words: it says the same of another declaration.
    let (_, work) = h.add(new_item("a", &[], "judged"));
    h.let_on(work);
    assert!(kept(
        &mut h,
        &reading("eeeeeee", "another", Some("another reason."), false)
    ));
    assert_eq!(h.reader.engine_observations().expect("read").len(), 2);
}

#[test]
fn reach_follows_the_last_usable_declaration_for_existing_and_new_works() {
    let mut h = H::with(vec![super::delivering::engineer()]);
    let (_, first) = h.add(new_item("first", &[], "engineer"));
    let block = decide::BlockId::from("reach_declaration");
    let latest = |h: &H, number| {
        let held = h.d().work(number).unwrap();
        let at = decide::latest_version(&held.work.records, &block, None)?;
        Some((at, held.work.content(&block, at).unwrap().unwrap()))
    };
    assert_eq!(latest(&h, first), None);
    let mut read = reading("aaaaaaa", "", None, true);
    read.text = Some(format!(
        "{}\n[ci.fast]\nworkflow = 'fast.yml'\nrunners = ['github']\ntoo_long = '5m'\n\
        [pull_request]\nmerge_method = 'merge'\ndelete_branch = true\nbatches = true\n\
        [ci.full]\nworkflows = ['ci.yml']\nrunners = ['github']\ntoo_long = '2h'",
        include_str!("../../../../flow/tests/declaration/wf-agents.toml")
    ));
    let apply = |h: &mut H, read: &DeclarationReading| {
        kept(h, read);
        let now = h.now();
        h.dm().bring_reach(now, &mut Vec::new()).unwrap();
    };
    apply(&mut h, &read);
    let rule = latest(&h, first).unwrap();
    assert!(rule.1.contains("ci.yml"));
    let (_, second) = h.add(new_item("second", &[], "engineer"));
    assert_eq!(latest(&h, second).unwrap().1, rule.1);
    apply(&mut h, &reading("bbbbbbb", "broken", Some("bad key"), false));
    assert_eq!(latest(&h, first).unwrap(), rule);
    read.commit = "ccccccc".into();
    read.text = Some(include_str!("../../../../flow/tests/declaration/wf-agents.toml").into());
    apply(&mut h, &read);
    assert!(latest(&h, first).unwrap().1.is_empty());
}
