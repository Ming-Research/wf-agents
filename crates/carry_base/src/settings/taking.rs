//! What a change of the settings would take away from works that have not ended. A work's worktree, its branch and its
//! pull request belong to the repository of its project as it began in, its rounds run at its item's level, and a
//! round of an item pinned to an account runs with the program of that account: settings that no longer name the
//! project, that give it another repository, main branch or repository on GitHub, that no longer let an item stand at
//! the level (it is no longer one of the levels, or is above the highest an item may be at), or that no longer have the
//! table of the program the account was added for, leave the work with nothing to run on. The
//! rule is one function, which the page's save and restart, and the loop as it puts settings in force, judge a change
//! by; it is not what an engine that starts on such settings does, whose works of a missing project fail each round
//! saying so.

use service::WorkUse;
use store::{ItemNumber, WorkNumber};

use super::Settings;

/// A work that has not ended, and what the new settings would take from it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unfinished {
    pub work: WorkNumber,
    pub item: ItemNumber,
    pub taken: Taken,
}

/// What a change of the settings takes away.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Taken {
    /// The settings no longer name the project.
    Project(String),
    /// The project's repository, its main branch or its repository on GitHub is another, by the key that says it.
    Repository { project: String, key: &'static str },
    /// The settings no longer let an item stand at the level, for the reason in words that the levels give.
    Level { level: String, why: String },
    /// The settings no longer have the table of the program the account the item is pinned to was added for.
    Program { program: String, account: String },
}

impl Taken {
    /// What is taken, in words.
    pub fn words(&self) -> String {
        match self {
            Taken::Project(project) => format!("the settings no longer name the project {project}"),
            Taken::Repository { project, key } => {
                format!("the settings give the project {project} another {key}, which its works were not begun in")
            }
            Taken::Level { level, why } => {
                format!("the settings no longer let an item stand at the level {level}: {why}")
            }
            Taken::Program { program, account } => format!(
                "the settings no longer have the table of the program {program}, which the account {account} was \
                 added for"
            ),
        }
    }
}

/// Whether an item may stand at the level under these settings, as the rounds of the item judge it; why not, in words.
/// Levels the settings cannot make are no place for an item to stand.
fn stands_at(settings: &Settings, level: &str) -> Result<(), String> {
    settings.levels()?.of_item(Some(level)).map(drop)
}

/// What the new settings take away from the works, in the order of the works and each work once for each thing taken:
/// the works that have not ended whose item is of a project that is no longer named or whose repository, main branch or
/// repository on GitHub changed, whose item stands at a level that is no longer there or is above the highest an item
/// may be at, or is pinned to an account of a program whose table is no longer there.
/// `running` is the settings the engine runs with.
pub fn takes_away(running: &Settings, new: &Settings, works: &[WorkUse]) -> Vec<Unfinished> {
    let mut found = Vec::new();
    for used in works {
        let mut taken = Vec::new();
        if let Some(name) = &used.project
            && let Some(was) = running.projects.get(name)
        {
            match new.projects.get(name) {
                None => taken.push(Taken::Project(name.clone())),
                Some(now) => {
                    let moved = |key: &'static str| Taken::Repository {
                        project: name.clone(),
                        key,
                    };
                    if was.repo != now.repo {
                        taken.push(moved("repo"));
                    }
                    if was.main != now.main {
                        taken.push(moved("main"));
                    }
                    let github = |settings: &super::Project| settings.github.as_ref().map(|g| g.repository.clone());
                    if github(was) != github(now) {
                        taken.push(moved("github.repository"));
                    }
                }
            }
        }
        if let Some(level) = &used.level
            && stands_at(running, level).is_ok()
            && let Err(why) = stands_at(new, level)
        {
            taken.push(Taken::Level {
                level: level.clone(),
                why,
            });
        }
        if let Some(pin) = &used.pin
            && running.agents.programs.contains_key(&pin.program)
            && !new.agents.programs.contains_key(&pin.program)
        {
            taken.push(Taken::Program {
                program: pin.program.clone(),
                account: pin.account.clone(),
            });
        }
        found.extend(taken.into_iter().map(|taken| Unfinished {
            work: used.work,
            item: used.item,
            taken,
        }));
    }
    found
}

/// How many works a refusal lists by name for each thing taken; the rest are counted.
const LISTED: usize = 8;

/// The words of a refusal for these works: each thing taken once, with the items whose works have not ended and use it.
/// Where a refusal is none, empty.
pub fn refusal(unfinished: &[Unfinished]) -> String {
    let mut things: Vec<&Taken> = Vec::new();
    for one in unfinished {
        if !things.contains(&&one.taken) {
            things.push(&one.taken);
        }
    }
    let said: Vec<String> = things
        .into_iter()
        .map(|taken| {
            let works: Vec<&Unfinished> = unfinished.iter().filter(|one| &one.taken == taken).collect();
            let named: Vec<String> = (works.iter().take(LISTED))
                .map(|one| format!("{} ({})", one.item, one.work))
                .collect();
            let more = match works.len().saturating_sub(LISTED) {
                0 => String::new(),
                n => format!(" and {n} more"),
            };
            format!(
                "{}, and the works of these items have not ended: {}{more}",
                taken.words(),
                named.join(", ")
            )
        })
        .collect();
    said.join("; ")
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = include_str!("../../../carry/install.sample.toml");

    fn settings() -> Settings {
        let programs =
            program::Registry::new(vec![std::sync::Arc::new(claude::Claude)], "claude").expect("one program");
        Settings::read(SAMPLE, &programs).expect("the sample reads")
    }

    fn used(work: u64, project: Option<&str>, level: Option<&str>, pin: Option<(&str, &str)>) -> WorkUse {
        WorkUse {
            work: WorkNumber(work),
            item: ItemNumber(work * 10),
            project: project.map(str::to_string),
            level: level.map(str::to_string),
            pin: pin.map(|(account, program)| store::Pin {
                account: account.to_string(),
                program: program.to_string(),
            }),
        }
    }

    // A project the new settings no longer name, one whose repository, main branch or repository on GitHub is another,
    // a level no longer there and a program whose table is gone each take something from the works that use it, and
    // from no other. Fails where a work is listed for a thing it does not use, or one that uses it is left out.
    #[test]
    fn what_the_new_settings_take_away_is_listed_for_the_works_that_use_it_alone() {
        let running = settings();
        let project = running.projects.keys().next().expect("a project").clone();
        let level = running.agents.levels.keys().next().expect("a level").clone();
        let program = running.agents.programs.keys().next().expect("a program").clone();
        let works = [
            used(1, Some(&project), Some(&level), Some(("home", &program))),
            used(2, Some("elsewhere"), None, None),
        ];
        assert_eq!(takes_away(&running, &running, &works), Vec::new(), "nothing changed");
        let mut gone = running.clone();
        gone.projects.remove(&project);
        assert_eq!(
            takes_away(&running, &gone, &works)
                .into_iter()
                .map(|one| (one.work.0, one.taken))
                .collect::<Vec<_>>(),
            [(1, Taken::Project(project.clone()))]
        );
        let mut moved = running.clone();
        moved.projects.get_mut(&project).expect("the project").main = "another".to_string();
        assert_eq!(
            takes_away(&running, &moved, &works)[0].taken,
            Taken::Repository {
                project: project.clone(),
                key: "main"
            }
        );
        let mut without_level = running.clone();
        without_level.agents.levels.remove(&level);
        assert!(
            matches!(&takes_away(&running, &without_level, &works)[0].taken, Taken::Level { level: l, .. } if *l == level)
        );
        let mut without_program = running.clone();
        without_program.agents.programs.remove(&program);
        assert_eq!(
            takes_away(&running, &without_program, &works)[0].taken,
            Taken::Program {
                program: program.clone(),
                account: "home".to_string()
            }
        );
        assert_eq!(
            takes_away(&running, &without_program, &[]),
            Vec::new(),
            "no work uses it"
        );
    }

    // The clone's name for the repository on GitHub is taken in place by the host, so a change of it takes nothing from
    // a work, and a change of the repository on GitHub does. Fails where either is the other.
    #[test]
    fn the_clones_name_for_the_repository_on_github_takes_nothing_and_the_repository_does() {
        let mut running = settings();
        let project = running.projects.keys().next().expect("a project").clone();
        running.projects.get_mut(&project).expect("the project").github = Some(crate::settings::GitHub {
            repository: "owner/name".to_string(),
            remote: "origin".to_string(),
            direct: None,
            start_minutes: 10,
            gh: "gh".to_string(),
            runners: vec!["github".to_string()],
        });
        let works = [used(1, Some(&project), None, None)];
        let mut renamed = running.clone();
        renamed
            .projects
            .get_mut(&project)
            .expect("the project")
            .github
            .as_mut()
            .expect("github")
            .remote = "upstream".to_string();
        assert_eq!(takes_away(&running, &renamed, &works), Vec::new());
        let mut elsewhere = running.clone();
        elsewhere
            .projects
            .get_mut(&project)
            .expect("the project")
            .github
            .as_mut()
            .expect("github")
            .repository = "owner/other".to_string();
        assert_eq!(
            takes_away(&running, &elsewhere, &works)[0].taken,
            Taken::Repository {
                project,
                key: "github.repository"
            }
        );
    }

    // A level an item may no longer stand at because it is above the highest an item may be at is taken away as a level
    // that is gone is, from the works whose item stands at it alone, and not where it was already above the highest.
    // Fails where lowering items.highest_level under an item's level is let through, or where an item that was not at
    // the level the settings allowed before is listed for it.
    #[test]
    fn a_level_above_the_highest_an_item_may_be_at_is_taken_away_from_the_items_at_it() {
        let running = settings();
        assert_eq!(running.items.highest_level.as_deref(), Some("3"));
        let mut lowered = running.clone();
        lowered.items.highest_level = Some("2".to_string());
        lowered.items.root_level = "2".to_string();
        let works = [
            used(1, None, Some("3"), None),
            used(2, None, Some("2"), None),
            used(3, None, Some("4"), None),
        ];
        let found = takes_away(&running, &lowered, &works);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].work, WorkNumber(1));
        let said = found[0].taken.words();
        assert!(
            said.contains("the level 3") && said.contains("the highest level an item may be at"),
            "{said}"
        );
    }

    // A refusal names each thing taken once, with the items that use it, and counts those past the listed few. Fails
    // where a thing is named once for each work, or where the items are left out.
    #[test]
    fn a_refusal_names_each_thing_taken_once_with_the_items_that_use_it() {
        let taken = Taken::Level {
            level: "2".to_string(),
            why: "2 is no level".to_string(),
        };
        let unfinished: Vec<Unfinished> = (1..=10)
            .map(|n| Unfinished {
                work: WorkNumber(n),
                item: ItemNumber(n * 10),
                taken: taken.clone(),
            })
            .collect();
        let said = refusal(&unfinished);
        assert_eq!(
            said.matches("the settings no longer let an item stand at the level 2")
                .count(),
            1,
            "{said}"
        );
        assert!(said.contains("#10 (W1)"), "{said}");
        assert!(said.ends_with("and 2 more"), "{said}");
    }
}
