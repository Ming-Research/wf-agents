//! What a change of the settings takes away from works that have not ended, and what putting it in force makes again,
//! are one set of changes: a project's repository, main branch or repository on GitHub. Reference: the design of the
//! item that puts settings in force while the engine runs (a host is made again only for those three, so a work whose
//! worktree, branch and pull request belong to the old host is protected exactly where one is made again).

use carry::Settings;
use service::WorkUse;
use store::{ItemNumber, WorkNumber};

use crate::real::{Fake, On, Real, made_repository};

/// A work of the item, of this project, that has not ended.
fn of(project: &str) -> WorkUse {
    WorkUse {
        work: WorkNumber(1),
        item: ItemNumber(10),
        project: Some(project.to_string()),
        level: None,
        pin: None,
    }
}

/// One slot more for the project: a change the carriers take in place.
fn more_slots(settings: &mut Settings, project: &str) {
    let table = settings.projects.get_mut(project).expect("the project");
    table.slots = table.slots.map(|slots| slots + 1);
}

// For each change of a project's table of the settings: the rule that refuses a change where works that have not ended
// use the project lists the work exactly where putting the settings in force makes the project again (its declaration
// is read from main and its host made), and for no change that the carriers take in place. Fails where the rule lets
// through a change that makes the host again under a work that has not ended, or refuses a change that is taken in
// place and so protects nothing.
#[test]
fn the_rule_refuses_a_project_s_change_exactly_where_the_carriers_make_the_project_again() {
    let real = Real::open_as(On::Trial, Fake::default(), None, "true", |before| {
        before.project("second");
    });
    let dir = tempfile::tempdir().expect("a directory");
    let data = dir.path().join("data");
    std::fs::create_dir(&data).expect("a data directory");
    let moved = dir.path().join("moved");
    made_repository(&moved, "true");
    let flows = vec![super::compiled(On::Trial), repo_flows::home(), repo_flows::deliver()];
    let running: Settings = real.settings.clone();
    let carried = carry::carry(
        running.clone(),
        real.programs.clone(),
        &data,
        crate::real::beside(),
        &flows,
    )
    .expect("the carriers are made");
    let carrying = carried.carrying.clone();
    let name = crate::real::PROJECT;
    type Change = Box<dyn Fn(&mut Settings)>;
    let changes: Vec<(&str, Change, bool)> = vec![
        ("slots", Box::new(|s| more_slots(s, name)), false),
        (
            "allowed_config",
            Box::new(|s| s.projects.get_mut(name).expect("p").allowed_config = vec!["core.editor".to_string()]),
            false,
        ),
        (
            "commits.name",
            Box::new(|s| s.commits.name = "Another".to_string()),
            false,
        ),
        ("another project's slots", Box::new(|s| more_slots(s, "second")), false),
        (
            "repo",
            Box::new({
                let moved = moved.clone();
                move |s| s.projects.get_mut(name).expect("p").repo = moved.clone()
            }),
            true,
        ),
        (
            "main",
            Box::new(|s| s.projects.get_mut(name).expect("p").main = "elsewhere".to_string()),
            true,
        ),
    ];
    for (what, change, again) in changes {
        let mut new = running.clone();
        change(&mut new);
        let refused = !carry::settings::takes_away(&running, &new, &[of(name)]).is_empty();
        let prepared = carrying
            .prepare(new.clone())
            .unwrap_or_else(|why| panic!("{what}: the settings cannot be prepared: {why}"));
        let (built, held) = prepared.projects();
        let made_again = built.iter().chain(held.iter()).any(|made| made == name);
        assert_eq!(
            made_again, again,
            "{what}: the project is made again by putting it in force"
        );
        assert_eq!(
            refused, made_again,
            "{what}: the rule and the carriers agree on what moves the project"
        );
        let other: Vec<_> = built.iter().chain(held.iter()).filter(|made| *made != name).collect();
        assert!(other.is_empty(), "{what}: no other project is made again: {other:?}");
    }
}
