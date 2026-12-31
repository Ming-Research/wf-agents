//! The system prompt of a line's session, as the engine gives it: made from the files beside the flows by the builder
//! the owner's page shows it by too ([`flow::system`]), in the parts and the order `agents/session.toml` names. It is
//! the same for every cell of the line and every session of it, so that it holds only what the line shares (principle
//! the-system-prompt-holds-what-a-line-shares).
//!
//! The prompt is made as a session begins, the project's files read from the work's worktree, where the agent reads
//! the project, and kept with the session in the data directory: every later round of the session is given the kept
//! one ([`of_session`]), so that a change of the files by the work's own commits or by main taken in reaches a session
//! only when it is reopened, as a new session. The form of return the program is given with every call is the system
//! prompt sent another way, and is kept beside it by the same means ([`Begun`]): a flow installed since reaches a
//! session only as a new one (principle one-form-of-return-for-a-session). So a line begins a new session at its next
//! round where its session began with another system prompt or form than a new one would begin with now, or where a
//! new one cannot be made ([`changed`]): a change of the guide or of the files of the design tree a line takes whole,
//! by the work's commits or on main, reaches the line so. A file of the project is never read through a symbolic link
//! ([`read_within`]), nor is a directory of it listed through one ([`files_within`]).
//! The engine fills four places of the texts ([`Filling`]): `{your_line}`, what the current directory is and what the
//! line may do in it ([`Permissions::told`](crate::permissions::Permissions::told)); `{store}`, what the engine's
//! records hold, as [`crate::store`] gives it; `{named_checks}`, the checks an agent may name to
//! `run_tests`, in the words its file gives for how the installation runs the project's CI; and `{measure}`, what that
//! tool says of naming measurements, where the project declares a workflow that times them. Each setting the texts name, but in a file of the project, is given with
//! its value beside it: the project's from its declaration, and the installation's that `agents/installation.toml`
//! names, from these settings ([`named`]); so is each setting a message names, in the cell's task, in what the cell
//! does when a datum it watches is new, and in the words of what the cell returns (crate `context`), with these
//! settings.
//!
//! As the engine starts, every text sent to the agents is checked, each fault said with the file or the thing of the
//! flow that holds the text, all of them at once ([`faults`]): a place the engine does not fill, a setting named that
//! has no value, a set of rules or a tool that nothing beside the flows defines, the paths of the tests a line that
//! changes only them is told, where the project names none, and the work's head its run's change is read from, where
//! the flow has none. So are the project's files on main, where works branch from ([`project_files`]).

use std::path::{Component, Path, PathBuf};

use flow::agents::{Agents, Ci, Declaration, Tool};
use flow::{Compiled, Kind};
use uuid::Uuid;

use crate::git;
use crate::programs::Git;
use crate::settings::{Project, Settings};

/// The directory in the data directory where what each session began with is kept.
pub const SESSIONS: &str = "sessions";

/// What a session began with, which every call of it is given as it was made then: its system prompt, and the form of
/// return.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Begun {
    System,
    Form,
}

/// Where what the session began with is kept: each in a file of its own beside the other.
pub(crate) fn kept_at(data: &Path, session: Uuid, what: Begun) -> PathBuf {
    let file = match what {
        Begun::System => "system.md",
        Begun::Form => "form.json",
    };
    data.join(SESSIONS).join(format!("{session}.{file}"))
}

/// What a round's session began with, kept at `at`, its system prompt or its form: the kept one where the session has
/// one, however the round begins or goes on in it, so that a change of what it is made of, by the work's own commits,
/// by main taken in or by a flow installed since, never reaches a session under way; made by `make` and kept where it
/// has none. A session begun again under its own id, as one that was cut off before it began or that the program
/// lost, keeps what it began with.
pub(crate) fn of_session(at: &Path, make: impl FnOnce() -> Result<String, String>) -> Result<String, String> {
    let named = |e: std::io::Error| format!("{}: {e}", at.display());
    match std::fs::read_to_string(at) {
        Ok(kept) => return Ok(kept),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(named(e)),
    }
    let made = make()?;
    if let Some(dir) = at.parent() {
        std::fs::create_dir_all(dir).map_err(named)?;
    }
    // Written whole or not at all, so that a stop in the middle leaves nothing cut short.
    let mut writing = at.as_os_str().to_owned();
    writing.push(".part");
    let writing = PathBuf::from(writing);
    std::fs::write(&writing, &made).map_err(named)?;
    std::fs::rename(&writing, at).map_err(named)?;
    Ok(made)
}

/// Whether the session would be given otherwise than a new session would begin with now: the system prompt or the form
/// it began with, kept in the data directory, is not what `make` makes of it now, byte for byte, or `make` cannot make
/// it. One the session keeps none of is made as it is given ([`of_session`]), and so is given as a new session would
/// be: a session that began with neither kept, as one whose first round has not begun, is given nothing else, and its
/// line begins no new session for it. Where one kept cannot be read, no: the round that reads it fails, saying why.
pub(crate) fn changed(data: &Path, session: Uuid, make: impl Fn(Begun) -> Result<String, String>) -> bool {
    let mut kept = Vec::new();
    for what in [Begun::System, Begun::Form] {
        match std::fs::read_to_string(kept_at(data, session, what)) {
            Ok(text) => kept.push((what, text)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            // default: a kept file that cannot be read gives no change here because the round that reads it fails
            // saying why (`of_session`), and a prompt that cannot be made counts as changed.
            Err(_) => return false,
        }
    }
    (kept.into_iter()).any(|(what, kept)| !make(what).is_ok_and(|now| now == kept))
}

/// The text of the file at `path` within `root`: refused where the path is not within it, or where the file or a
/// directory above it within `root` is a symbolic link, which could carry into a system prompt a file the project's
/// protection of its files does not cover; as the acts refuse a link where a worktree is ([`git::a_link`]).
pub(crate) fn read_within(root: &Path, path: &str) -> std::io::Result<String> {
    let refused = |why: String| std::io::Error::new(std::io::ErrorKind::InvalidInput, why);
    let within = Path::new(path);
    if path.is_empty() || !within.components().all(|c| matches!(c, Component::Normal(_))) {
        return Err(refused(format!("{path:?} is no path within the repository")));
    }
    let mut at = root.to_path_buf();
    for component in within.components() {
        at.push(component);
        if git::a_link(&at) {
            // default: the path is always under the root, so the prefix strip only shortens a name for the message.
            let link = at.strip_prefix(root).unwrap_or(&at).display().to_string();
            return Err(refused(format!(
                "{link} is a symbolic link, which no file of the project is read through"
            )));
        }
    }
    std::fs::read_to_string(root.join(within))
}

/// The files under the directory `dir` within `root`, each by its path from `root`, in the byte order of their paths,
/// as the system prompt lists the files of the design tree a line takes whole: none where `root` holds no such
/// directory. Refused as [`read_within`] refuses a file: where `dir` is not within `root`, or where it, a directory
/// above it within `root` or anything under it is a symbolic link. It is read from the directory itself, with no
/// program started, as the files are.
pub(crate) fn files_within(root: &Path, dir: &str) -> Result<Vec<String>, String> {
    let within = dir.trim_end_matches('/');
    if within.is_empty()
        || !Path::new(within)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
    {
        return Err(format!("{dir:?} is no directory within the repository"));
    }
    let mut at = root.to_path_buf();
    for component in Path::new(within).components() {
        at.push(component);
        if git::a_link(&at) {
            // default: the path is always under the root, so the prefix strip only shortens a name for the message.
            let link = at.strip_prefix(root).unwrap_or(&at).display().to_string();
            return Err(format!(
                "{link} is a symbolic link, which no file of the project is read through"
            ));
        }
    }
    flow::system::project_files_under(Some(root), within)
}

/// What the engine puts into the texts sent to the agents of every line of the installation alike.
pub struct Filling {
    /// The settings the texts may name, with their values.
    pub named: flow::system::Settings,
    /// What fills `{named_checks}`; none where no tool's file gives words for how the installation runs its CI.
    pub named_checks: Option<String>,
    /// What fills it for a batch's agents, who may name whole workflows too; none where the project declares none for
    /// the machine.
    pub batch_checks: Option<String>,
    /// What fills `{measure}`; none where no tool's file gives words for it.
    pub measure: Option<String>,
    /// What fills `{store}`: the schema's opening and each table with its columns' names ([`crate::store`]).
    pub store: String,
}

/// The place of a tool's words that says which checks an agent may name.
const NAMED_CHECKS: &str = "named_checks";

/// The place of a tool's words that says an agent may name measurements, where the project has a workflow that times them.
const MEASURE: &str = "measure";

/// What the engine puts into the texts, as these settings and the files beside the flows say. `{named_checks}` is
/// filled with the words its tool's file gives for how the installation runs the project's CI, as the host takes a
/// check named: by the project's fast workflow alone (`ci.fast` of its declaration), and only one it runs by name
/// (`checks`), each between backticks for `{checks}` in `named`, or `none_named` where it runs none by name; where the
/// project declares no workflows, nothing is run, `whole`. `{measure}` is filled with `declared` of its tool's file's words
/// where the project declares measurements (`ci.measure.<name>`), `{measurements}` in it each as `each` says it
/// ([`measurements`]), and with `none` where it declares none. A batch's agents may also name the workflows the project's
/// machine runs whole (`ci.full.whole`), as `batch` says it.
pub fn filling(settings: &Settings, beside: &Agents, declaration: &Declaration) -> Filling {
    let ways = beside.tools.values().find_map(|tool| tool.places.get(NAMED_CHECKS));
    let fast = declaration.ci.as_ref().map(|ci| &ci.fast);
    let quoted = |names: &[String]| names.iter().map(|c| format!("`{c}`")).collect::<Vec<_>>().join(", ");
    let named_checks = ways.and_then(|ways| match fast {
        Some(fast) if !fast.checks.is_empty() => {
            (ways.get("named")).map(|words| words.replace("{checks}", &quoted(&fast.checks)))
        }
        Some(_) => ways.get("none_named").cloned(),
        None => ways.get("whole").cloned(),
    });
    let batch_checks = ways.and_then(|ways| {
        let ci = declaration.ci.as_ref()?;
        let whole = &ci.full.whole.as_ref()?.workflows;
        let named = [("checks", &*quoted(&ci.fast.checks)), ("workflows", &*quoted(whole))];
        Some(flow::agents::fill(ways.get("batch")?, &named))
    });
    let measure = beside
        .tools
        .values()
        .find_map(|tool| measure_words(tool, declaration.ci.as_ref()));
    let store = crate::store(beside);
    Filling {
        named: named(settings, beside, declaration),
        named_checks,
        batch_checks,
        measure,
        store,
    }
}

/// What fills `{measure}` where a tool's file gives words for it, as the project declares its measurements (`ci` of its
/// declaration): `declared` of the words with `{measurements}` in it each as `each` says it ([`measurements`]), or
/// `none` where it declares none. The host says it too, where a request names nothing, so that one way works it out.
pub fn measure_words(tool: &Tool, ci: Option<&Ci>) -> Option<String> {
    let ways = tool.places.get(MEASURE)?;
    match ci.filter(|ci| !ci.measure.is_empty()) {
        Some(ci) => {
            let each = measurements(ways, tool.measurement.as_ref(), &ci.measure)?;
            (ways.get("declared")).map(|words| words.replace("{measurements}", &each))
        }
        None => ways.get("none").cloned(),
    }
}

/// The measurements a project declares, each as `each` of the words for `{measure}` says it, joined by `; `: its name,
/// what it measures, its workflow and runner, the inputs an agent may set as `open` says them, each between backticks,
/// where it may set any, and each metric with its unit as `unit` of the tool's `[measurement]` says it, joined as it
/// says. None where those words are not given.
fn measurements(
    ways: &std::collections::BTreeMap<String, String>,
    said: Option<&flow::agents::MeasurementWords>,
    declared: &std::collections::BTreeMap<String, flow::agents::Measurement>,
) -> Option<String> {
    let (each, open, said) = (ways.get("each")?, ways.get("open")?, said?);
    let lines: Vec<String> = (declared.iter())
        .map(|(name, measurement)| {
            let inputs: Vec<String> = measurement.open.iter().map(|input| format!("`{input}`")).collect();
            let open = match inputs.is_empty() {
                true => String::new(),
                false => flow::agents::fill(open, &[("inputs", &inputs.join(", "))]),
            };
            let metrics: Vec<String> = (measurement.metrics.iter())
                .map(|(metric, unit)| flow::agents::fill(&said.unit, &[("metric", metric), ("unit", unit)]))
                .collect();
            flow::agents::fill(
                each,
                &[
                    ("name", name),
                    ("about", &measurement.about),
                    ("workflow", &measurement.workflow),
                    ("runner", &measurement.runners.join(", ")),
                    ("open", &open),
                    ("metrics", &metrics.join(&said.units_join)),
                ],
            )
        })
        .collect();
    Some(lines.join("; "))
}

/// What fills each place of the texts the engine fills, by its name, for a line whose agents are told `your_line` of
/// what they may do in the worktree: `your_line`, that; `store`, what the engine's records hold, as `filling` has it;
/// `named_checks` and `measure`, as `filling` has them. None for any other.
fn filled(name: &str, your_line: &str, filling: &Filling) -> Option<String> {
    match name {
        "your_line" => Some(your_line.to_string()),
        "store" => Some(filling.store.clone()),
        NAMED_CHECKS => filling.named_checks.clone(),
        MEASURE => filling.measure.clone(),
        _ => None,
    }
}

/// The settings the texts beside the flows may name, the installation's each with the value these settings give it.
pub fn named(settings: &Settings, beside: &Agents, declaration: &Declaration) -> flow::system::Settings {
    flow::system::Settings::of(Some(declaration), &beside.installation, |key| settings.value(key))
}

/// The system prompt of the session of the cell's line, for a line whose agents are told `your_line` of what they may
/// do in the worktree, and its project's files read by `read` by their paths within the repository, those under a
/// directory listed by `under` ([`files_within`]); or why it cannot be made.
#[allow(clippy::too_many_arguments)]
pub(crate) fn of_line(
    beside: &Agents,
    declaration: &Declaration,
    filling: &Filling,
    flow: &Compiled,
    cell: &flow::CellSpec,
    your_line: &str,
    read: impl Fn(&str) -> std::io::Result<String>,
    under: impl Fn(&str) -> Result<Vec<String>, String>,
) -> Result<String, String> {
    let read =
        |path: &str| (read(path).map(Some)).map_err(|e| format!("{path} cannot be read in the work's worktree: {e}"));
    let parts =
        flow::system::parts(beside, Some(declaration), flow, cell, read, under).map_err(|wrong| wrong.join("; "))?;
    let batch = flow.root == Some(flow::Root::Batch);
    let fill = |name: &str| match (name, &filling.batch_checks) {
        (NAMED_CHECKS, Some(checks)) if batch => Some(checks.clone()),
        _ => filled(name, your_line, filling),
    };
    flow::system::prompt(&parts, &filling.named, fill).map_err(|wrong| wrong.join("; "))
}

/// What is wrong with the texts the flow's agents are sent, told apart by whose it is: the flow's, which is the same for
/// every project and keeps the engine from starting, and a project's, which its declaration causes and holds that
/// project alone.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Faults {
    pub of_flow: Vec<String>,
    pub of_project: Vec<String>,
}

/// What is wrong with the texts the flow's agents are sent that is known before any session begins, every fault at
/// once, each once, with the flow and the file or the thing of the flow that holds the text: of each line's system
/// prompt, a set of rules or a tool that nothing beside the flows defines, and a place the engine does not fill (a file
/// of the project standing as empty under its heading), which are the flow's; a setting named that has no value, which
/// is the project's where it is one of its own (`project.<name>`) and the flow's where it is the installation's; a line
/// that changes only the project's tests, of a project whose declaration names no paths of its tests, which is the
/// project's, or of a flow with no block of the work's head, which is the flow's; and a setting named with no value in
/// a cell's task, in what the cell does when a datum it watches is new, in the words of a block, or in the words of
/// what a cell returns (`[outputs]` of `agents/return/return.toml`).
pub fn faults(settings: &Settings, beside: &Agents, declaration: &Declaration, flow: &Compiled) -> Faults {
    let filling = filling(settings, beside, declaration);
    let named = &filling.named;
    let mut faults = Faults::default();
    let mut add = |what: String, project: bool| {
        let fault = format!("flow {}: {what}", flow.name);
        let into = if project {
            &mut faults.of_project
        } else {
            &mut faults.of_flow
        };
        if !into.contains(&fault) {
            into.push(fault);
        }
    };
    // The prompt is the same for every cell of a line: its first cell stands for it.
    let mut lines: Vec<&str> = Vec::new();
    for cell in flow.cells.iter().filter(|c| c.kind == Kind::Agent) {
        let Some(line) = cell.line.as_deref() else { continue };
        if lines.contains(&line) {
            continue;
        }
        lines.push(line);
        let given = |_: &str| Ok(Some(String::new()));
        // What a line takes of the design tree is the project's, read as a session begins: none is listed here.
        let listed = |_: &str| Ok(Vec::new());
        let (parts, wrong) = flow::system::made(beside, Some(declaration), flow, cell, given, listed);
        let fills = |name: &str| filled(name, "", &filling).is_some();
        for what in wrong.into_iter().chain(flow::system::check(&parts, named, fills)) {
            let project = flow::system::lacks_project_setting(&what);
            add(format!("the system prompt of the line {line}: {what}"), project);
        }
        // Its agents are told the paths of the tests and held to them: with no paths neither can be done, and with no
        // head block a run that began before the heads its rounds began on were kept has nothing to be counted from.
        if flow.lines[line].tests_only && crate::tests_only::paths(declaration).is_empty() {
            add(
                format!(
                    "the line {line} changes only the project's tests, and {} names none in [tests] paths",
                    flow::agents::DECLARATION
                ),
                true,
            );
        }
        let has_head = (flow.blocks.values()).any(|b| b.writers.outside.as_deref() == Some(crate::head::HEAD));
        if flow.lines[line].tests_only && !has_head {
            add(
                format!(
                    "the line {line} changes only the project's tests, and the flow has no block of the work's head (`{}`), \
                     from which what its run changed is read",
                    crate::head::HEAD
                ),
                false,
            );
        }
    }
    // The flow's texts a message sends, and the words of what a cell returns, which a message gives each setting they
    // name with its value as the system prompt does.
    let told = &beside.returns.outputs;
    let returns = beside.source("agents/return/return.toml");
    let outputs = [
        &told.heading,
        &told.block,
        &told.choice,
        &told.shown,
        &told.must_write,
        &told.none,
        &told.owner_reads,
    ];
    let words = outputs.into_iter().map(|text| flow::system::Said {
        source: format!("{returns}, [outputs]"),
        text: text.clone(),
        places: true,
    });
    for said in flow::system::flow_texts(flow).into_iter().chain(words) {
        // default: a text whose settings all have values gives no names, and each name with no value is added as a
        // fault.
        for name in named.named_in(&said.text).err().unwrap_or_default() {
            add(
                format!("{}: names the setting `{name}`, which has no value", said.source),
                name.starts_with(flow::system::PROJECT_SETTINGS),
            );
        }
    }
    faults
}

/// What is wrong with the project's files the system prompts hold, each a file a part of `agents/session.toml` names,
/// in its order, on main where works branch from, as the host last gave it: one not named by a path within the
/// repository, one main does not hold as a file, or one a symbolic link on main leads to, the file or a directory above
/// it. A work's worktree is made from main, so its sessions would find none, or read through the link.
pub fn project_files(project: &Project, beside: &Agents, declaration: &Declaration) -> Vec<String> {
    let repo = &project.repo;
    let main = crate::host::kept_main(project);
    let git = |args: &[&str]| crate::git::blocking(Git::Read, repo, args);
    match git(&["rev-parse", "--verify", "--quiet", &format!("{main}^{{commit}}")]) {
        Ok(found) if found.status.success() => {}
        Ok(_) => {
            return vec![format!(
                "{main}, main's head where works branch from, is not in the project's repository: the files \
                 {} names are not looked for there",
                flow::agents::DECLARATION
            )];
        }
        Err(e) => return vec![format!("git could not be run to look for main's head, {main}: {e}")],
    }
    let mut wrong = Vec::new();
    for part in &beside.session.parts {
        let Some(name) = part.file() else {
            continue;
        };
        let Some(file) = declaration.files.get(name) else {
            continue;
        };
        let path = &file.path;
        let within = (Path::new(path).components()).all(|c| matches!(c, Component::Normal(_)));
        if path.is_empty() || !within {
            wrong.push(format!(
                "{}: the file {name} is named by its path within the repository, not {path:?}",
                flow::agents::DECLARATION
            ));
            continue;
        }
        // Each step of the path, the file last, as main's tree holds it: its mode, or nothing where it holds none.
        let mut step = PathBuf::new();
        for component in Path::new(path).components() {
            step.push(component);
            let step = step.display().to_string();
            let listed = match git(&["ls-tree", &main, "--", &step]) {
                Ok(listed) if listed.status.success() => String::from_utf8_lossy(&listed.stdout).into_owned(),
                Ok(listed) => {
                    let said = String::from_utf8_lossy(&listed.stderr).trim().to_string();
                    wrong.push(format!(
                        "{}: git could not look for {path} on {main}: {said}",
                        flow::agents::DECLARATION
                    ));
                    break;
                }
                Err(e) => {
                    wrong.push(format!(
                        "{}: git could not be run to look for {path}: {e}",
                        flow::agents::DECLARATION
                    ));
                    break;
                }
            };
            // default: an empty listing is a file not on main, and each other mode, failure of git or missing head is
            // made a fault with its words.
            let mode = listed.split_whitespace().next().unwrap_or_default().to_string();
            let last = step == *path;
            let fault = match mode.as_str() {
                "" => format!("the file {name}, {path}, is not on main, {main}, where works branch from"),
                "120000" => format!(
                    "the file {name}, {path}: {step} is a symbolic link on main, {main}, which no file of the project \
                     is read through"
                ),
                "100644" | "100755" if last => continue,
                "040000" if !last => continue,
                _ => format!("the file {name}, {path}, is not a file on main, {main}"),
            };
            wrong.push(format!("{}: {fault}", flow::agents::DECLARATION));
            break;
        }
    }
    wrong
}

#[cfg(test)]
mod tests;
