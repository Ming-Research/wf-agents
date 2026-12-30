//! What is known of each key of the installation's settings, in one table: the shape of its value, what the engine takes
//! where the file leaves it out, and whether the owner's page changes it or the file alone does. The page lists every
//! key of the file by it, gives each its default, and changes only what it names; the tests hold it to the reader of the settings (`crates/carry/tests/all/settings_reading.rs`), so that a key added to
//! [`Settings`](super::Settings) without a row here is found.
//!
//! A path is the key within its tables, joined by dots; `_` stands for a name the file gives: a project's, an agents'
//! program's, a level's, a model's. Where a `_` also stands for names the file may not give yet, the key says so
//! ([`Key::listed`]): an agents' program the engine's binary registers, whose table the file leaves out, and each level
//! the file names, whose model and reasoning effort a program's table must give.

use serde_json::{Value, json};

use super::{
    backup_keep, gh, let_on_allowance, machine_minutes, most_subagents, origin, queued_minutes, reach_slots, runners,
    start_minutes, turn_minutes, warm_minutes,
};

/// The shape of a key's value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A text on one line.
    Name,
    /// A whole number.
    Count,
    /// A number of dollars, none below nothing.
    Dollars,
    /// A number of dollars a million tokens, none below nothing.
    Price,
    /// One of the levels the file names.
    Level,
    /// One of the projects the file names.
    Project,
    /// A list of texts on one line each.
    Names,
    /// One of the reasoning efforts a round may run at (`program::Effort`).
    Effort,
}

/// What the engine takes for a key the file leaves out.
#[derive(Clone, Debug, PartialEq)]
pub enum Default {
    /// The value it takes, as JSON writes it.
    Value(Value),
    /// None: the key left out is a state of its own, such as no budget or the top level.
    Unset,
    /// The engine refuses the file where the key is left out.
    Required,
}

/// Where names come from that a `_` of a path stands for, besides those the file gives at that place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Listed {
    /// The agents' programs the engine's binary registers, each of which the file may leave without a table.
    Programs,
    /// The levels the file names, each of which a program's table gives a model and a reasoning effort for.
    Levels,
}

/// A key of the settings.
#[derive(Clone, Debug, PartialEq)]
pub struct Key {
    /// Its path, tables and itself joined by dots, `_` for a name the file gives.
    pub path: &'static str,
    pub kind: Kind,
    pub default: Default,
    /// The least a count may be, where the reader of the settings refuses a smaller one; none where it names none.
    pub least: Option<u64>,
    /// The key whose value this key's may not pass, where the reader refuses it above that; none where it names none.
    /// Of a level, above is higher.
    pub at_most: Option<&'static str>,
    /// For each `_` of the path, in order, where its names also come from; none for a `_` that stands for the names the
    /// file gives alone (a model's, a project's). A key whose path has no `_` lists none.
    pub listed: &'static [Option<Listed>],
    /// Whether the owner's page changes it. A key it does not is the file's alone: the page shows it as the file writes it
    /// and gives no way to change it.
    pub page: bool,
}

fn key(path: &'static str, kind: Kind, default: Default) -> Key {
    Key {
        path,
        kind,
        default,
        least: None,
        at_most: None,
        listed: &[],
        page: true,
    }
}

/// A key whose `_`s are listed over these names besides those the file gives.
fn listed(key: Key, listed: &'static [Option<Listed>]) -> Key {
    Key { listed, ..key }
}

/// A key the file alone changes.
fn file_only(key: Key) -> Key {
    Key { page: false, ..key }
}

/// A key with a least the reader holds it to.
fn at_least(key: Key, least: u64) -> Key {
    Key {
        least: Some(least),
        ..key
    }
}

/// A key the reader holds to no more than another key.
fn no_more_than(key: Key, other: &'static str) -> Key {
    Key {
        at_most: Some(other),
        ..key
    }
}

fn required(path: &'static str, kind: Kind) -> Key {
    key(path, kind, Default::Required)
}

fn by_default(path: &'static str, kind: Kind, value: Value) -> Key {
    key(path, kind, Default::Value(value))
}

/// Every key of the settings, each with whether the page changes it. What the file writes beyond them, the levels and
/// the projects it names and the models whose prices it holds, is the file's own: a table of one is added or taken out in
/// the file. A registered program whose table the file leaves out has the keys of its table listed all the same, and so
/// has each level the file names that a program's table gives no model, effort or context for ([`Key::listed`]), so that the
/// page gives them.
pub fn keys() -> Vec<Key> {
    use Kind::{Count, Dollars, Effort, Level, Name, Names, Price, Project};
    /// A program's key: its program is any the engine's binary registers.
    const PROGRAM: &[Option<Listed>] = &[Some(Listed::Programs)];
    /// A key of a program's table by level: its program as above, its level any the file names.
    const PROGRAM_LEVEL: &[Option<Listed>] = &[Some(Listed::Programs), Some(Listed::Levels)];
    /// A key of a program's table by model: its program as above, its model what the file gives.
    const PROGRAM_MODEL: &[Option<Listed>] = &[Some(Listed::Programs), None];
    let mut keys = vec![
        required("owner.language", Name),
        required("engine.project", Project),
        required("commits.name", Name),
        required("commits.email", Name),
        required("projects._.repo", Name),
        required("projects._.main", Name),
        // A project's slots have no least: with 0, of its agents only its architect runs, whose rounds take none.
        required("projects._.slots", Count),
        file_only(by_default("projects._.allowed_config", Names, json!([]))),
        required("projects._.github.repository", Name),
        file_only(required("projects._.github.direct.ssh", Name)),
        at_least(file_only(required("projects._.github.direct.slots", Count)), 1),
        at_least(
            file_only(by_default(
                "projects._.github.direct.reach_slots",
                Count,
                json!(reach_slots()),
            )),
            1,
        ),
        file_only(by_default("projects._.github.remote", Name, json!(origin()))),
        file_only(by_default(
            "projects._.github.start_minutes",
            Count,
            json!(start_minutes()),
        )),
        file_only(by_default("projects._.github.gh", Name, json!(gh()))),
        by_default("projects._.github.runners", Names, json!(runners())),
        at_least(required("github_app.app_id", Count), 1),
        at_least(required("github_app.installation_id", Count), 1),
        required("github_app.private_key", Name),
        key("agents.highest_level", Level, Default::Unset),
        by_default("agents.env", Names, json!([])),
        by_default("agents.subagents.most", Count, json!(most_subagents())),
        key("agents.work_budget_usd", Dollars, Default::Unset),
        by_default("agents.let_on_allowance_usd", Dollars, json!(let_on_allowance())),
        required("agents.levels._.desc", Name),
        key("agents.levels._.new_session_at", Count, Default::Unset),
        listed(required("agents.programs._.command", Name), PROGRAM),
        listed(required("agents.programs._.models._", Name), PROGRAM_LEVEL),
        listed(required("agents.programs._.efforts._", Effort), PROGRAM_LEVEL),
        listed(
            key("agents.programs._.compact_at._", Count, Default::Unset),
            PROGRAM_LEVEL,
        ),
        listed(
            by_default("agents.programs._.warm_minutes", Count, json!(warm_minutes())),
            PROGRAM,
        ),
        no_more_than(required("items.default_level", Level), "items.highest_level"),
        no_more_than(required("items.root_level", Level), "items.highest_level"),
        key("items.highest_level", Level, Default::Unset),
        required("items.title_max", Count),
        no_more_than(required("items.children_warn", Count), "items.children_max"),
        required("items.children_max", Count),
        by_default("wait.turn_minutes", Count, json!(turn_minutes())),
        by_default("wait.queued_minutes", Count, json!(queued_minutes())),
        by_default("wait.machine_minutes", Count, json!(machine_minutes())),
        by_default("machines.engine_only", Names, json!([])),
        required("backup.repository", Name),
        at_least(by_default("backup.keep", Count, json!(backup_keep())), 1),
        by_default("backup.gh", Name, json!(gh())),
        // The file's alone: it names a certificate of this machine's keychain that the owner made by hand.
        file_only(key("install.signing_identity", Name, Default::Unset)),
    ];
    keys.extend([
        listed(required("agents.programs._.prices._.input", Price), PROGRAM_MODEL),
        listed(required("agents.programs._.prices._.cached", Price), PROGRAM_MODEL),
        listed(required("agents.programs._.prices._.output", Price), PROGRAM_MODEL),
    ]);
    keys
}

/// The keys of the settings the page changes: every key of the table but those the file alone changes.
pub fn page_keys() -> Vec<Key> {
    keys().into_iter().filter(|key| key.page).collect()
}
