//! `wf-agents flow situations`: what each agent's cell of a definition is sent in every situation a search of works of
//! the flow found an entry of it in (`context::witness`, `context::situations`), a file for each situation in a
//! directory for the cell; or, where only each cell's first entry is asked for, the one file of its first, from a
//! search that ends once each cell was entered, with how many words and characters the system prompt and the message
//! are. A file holds the situation,
//! as its keys write it; the system prompt of the cell's line, made as the engine makes it (`flow::system`); the
//! message, built by the builder the engine sends it with (`context::message`); and the form of a return, made as the
//! engine gives it to the agents' program (`flow::form`). What a run fills is left open as `{name}`, and a setting a
//! text names is given beside its name where a run gives it, its value left open as `{name}` too: the command reads
//! nothing of an installation or a work. The project's declaration (`wf-agents.toml`) and the files of it the system
//! prompt holds are read from a checkout where one is given, and are left out where none is.

use std::fmt::Write as _;
use std::path::Path;

use context::Values;
use context::situations::{self, Named};
use context::witness;
use flow::agents::{Agents, DECLARATION, Declaration};
use flow::{CellSpec, Compiled, Kind};

/// What the command is given.
pub struct Asked<'a> {
    /// The definition's directory.
    pub dir: &'a Path,
    /// Where each cell's directory is made.
    pub out: &'a Path,
    /// The one cell written, by its id; every agent's cell where none is.
    pub cell: Option<&'a str>,
    /// The project's checkout, whose declaration and files the system prompt holds.
    pub project: Option<&'a Path>,
    /// Only the situation of each cell's first entry, the search ending once each was found.
    pub first: bool,
    /// What bounds the search.
    pub bounds: witness::Bounds,
}

/// Writes each agent's cell's situations, as the module says, the definition compiled against what the engine has;
/// for each cell, a line of how many it wrote, where, and how many lines of what a round stands in the search found
/// for it.
pub fn write(asked: &Asked, has: &flow::Has) -> Result<Vec<String>, String> {
    let shown = |e: &dyn std::fmt::Display| format!("{}: {e}", asked.dir.display());
    let source = flow::read(asked.dir).map_err(|e| shown(&e))?;
    let compiled = flow::compile(&source, has).map_err(|faults| {
        let n = faults.len();
        format!(
            "{} does not compile ({n} faults): `wf-agents flow check` says each",
            asked.dir.display()
        )
    })?;
    let root = (asked.dir.parent()).ok_or_else(|| shown(&"the flows' directory holds it, and it has none"))?;
    let beside = flow::agents::read(root)?;
    let cells: Vec<&CellSpec> = (compiled.cells.iter())
        .filter(|c| c.kind == Kind::Agent && asked.cell.is_none_or(|id| c.id.as_str() == id))
        .collect();
    if let (Some(id), true) = (asked.cell, cells.is_empty()) {
        return Err(format!("{} has no agent's cell {id}", compiled.name));
    }
    // A cell's directory that holds files already is not written over, which is told before the search, which takes time.
    for cell in &cells {
        let at = asked.out.join(cell.id.as_str());
        if holds_files(&at)? {
            return Err(format!("{} holds files already", at.display()));
        }
    }
    // The project's declaration, read from its checkout where one is given: its settings, and where its files are.
    let declaration = match asked.project {
        Some(checkout) => Some(declaration(checkout, &beside)?),
        None => None,
    };
    // A setting a text names is given beside its name as a run gives it, its value the place `{name}`.
    let named = flow::system::Settings::of(declaration.as_ref(), &beside.installation, |key| {
        Some(format!("{{{key}}}"))
    });
    // The blocks whose versions the engine compares itself, which a session that holds none of is told unread.
    let compared = carry::compared(&compiled);
    // The works of the flow the search runs, which the situations are the rounds of; of the one cell asked for, the
    // lines of that cell alone are sought.
    let focus = asked.cell.and(cells.first()).map(|c| c.id.clone());
    let search = if asked.first {
        witness::search_firsts
    } else {
        witness::search
    };
    let found = search(&compiled, &beside, &compared, focus.as_ref(), &asked.bounds);
    let mut said = Vec::new();
    let mut lacking = Vec::new();
    for cell in cells {
        let at = asked.out.join(cell.id.as_str());
        std::fs::create_dir_all(&at).map_err(|e| format!("{}: {e}", at.display()))?;
        // default: a cell of the agent kind always has a line, as a flow with none does not compile.
        let form = flow::form::form(&compiled, &beside, cell.line.as_deref().unwrap_or_default())?;
        let system = system(&beside, declaration.as_ref(), &compiled, cell, asked.project, &named)?;
        let all = match asked.first {
            true => situations::first(&found, cell).into_iter().collect(),
            false => situations::situations(&found, cell),
        };
        if asked.first && all.is_empty() {
            lacking.push(cell.id.as_str().to_string());
        }
        for (n, situation) in all.iter().enumerate() {
            let sent = context::message(&compiled, &beside, cell, &situation.situation, Values::Slots(&named));
            let message = context::message::text(&sent);
            let path = at.join(format!("{:03}-{}.md", n + 1, situation.name));
            let text = file(situation, &system, &message, &form);
            std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
            if asked.first {
                said.push(format!(
                    "{}: the system prompt is {}, the first message {}, in {}",
                    cell.id.as_str(),
                    size(&system),
                    size(&message),
                    path.display()
                ));
            }
        }
        if !asked.first {
            said.push(format!(
                "{}: {} situations, in {}; {} lines of what a round stands in were found",
                cell.id.as_str(),
                all.len(),
                at.display(),
                situations::witnessed(&found, cell)
            ));
        }
    }
    said.push(format!(
        "the search carried out {} rounds and kept {} states of works, {} of its histories were dropped",
        found.rounds,
        found.kept,
        found.faults.len()
    ));
    if !lacking.is_empty() {
        said.push(format!(
            "the search found no first entry of {}, so what {} first sent is not given",
            lacking.join(", "),
            if lacking.len() == 1 { "it is" } else { "they are" }
        ));
        return Err(said.join("\n"));
    }
    Ok(said)
}

/// How much a text is, in words and in characters, as it is written: what a place the engine fills is left open as
/// `{name}` and counts as the one word it is written as.
fn size(text: &str) -> String {
    format!(
        "{} words ({} characters)",
        text.split_whitespace().count(),
        text.chars().count()
    )
}

/// The declaration of the project, read from the root of its checkout as the engine reads one from a project's main;
/// or why it cannot be read.
fn declaration(checkout: &Path, beside: &Agents) -> Result<Declaration, String> {
    let path = checkout.join(DECLARATION);
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    Declaration::read(&text, &path.display().to_string(), beside)
}

/// The system prompt of the cell's line, put together as the engine puts it together (`flow::system::prompt`): each
/// place the engine fills left as `{name}`, and each setting named given beside its name as these settings give it.
fn system(
    beside: &Agents,
    declaration: Option<&Declaration>,
    flow: &Compiled,
    cell: &CellSpec,
    project: Option<&Path>,
    named: &flow::system::Settings,
) -> Result<String, String> {
    let read = |path: &str| flow::system::project_file(project, path);
    let parts = flow::system::parts(beside, declaration, flow, cell, read).map_err(|wrong| wrong.join("; "))?;
    let open = |name: &str| Some(format!("{{{name}}}"));
    flow::system::prompt(&parts, named, open).map_err(|wrong| wrong.join("; "))
}

/// A situation's file: the situation, then the system prompt, the message and the form, each under a line that says
/// which it is.
fn file(named: &Named, system: &str, message: &str, form: &str) -> String {
    let s = &named.situation;
    let list = |items: &[String]| {
        let quoted: Vec<String> = items.iter().map(|i| format!("{i:?}")).collect();
        format!("[{}]", quoted.join(", "))
    };
    let mut text = String::new();
    // default: `writeln!` into a `String` cannot fail.
    let _ = writeln!(text, "situation = {:?}", named.name);
    // default: `writeln!` into a `String` cannot fail.
    let _ = writeln!(text, "holds = {}", list(&s.holds));
    // default: `writeln!` into a `String` cannot fail.
    let _ = writeln!(text, "after_hand_in = {}", s.after_hand_in);
    // default: `writeln!` into a `String` cannot fail.
    let _ = writeln!(text, "new = {}", list(&s.new));
    if let Some(main) = &s.main {
        // default: `writeln!` into a `String` cannot fail.
        let _ = writeln!(text, "main = {main:?}");
    }
    // default: `writeln!` into a `String` cannot fail.
    let _ = writeln!(text, "results = {}", list(&s.results));
    // default: `writeln!` into a `String` cannot fail.
    let _ = writeln!(text, "sent_back = {}", s.sent_back);
    // default: `writeln!` into a `String` cannot fail.
    let _ = writeln!(text, "whole = {}", s.whole);
    // default: `writeln!` into a `String` cannot fail.
    let _ = writeln!(text, "\n[data]");
    for (block, stands) in &s.data {
        // default: `writeln!` into a `String` cannot fail.
        let _ = writeln!(text, "{block} = {:?}", stands.name());
    }
    for (what, body) in [("system prompt", system), ("message", message), ("return form", form)] {
        // default: `writeln!` into a `String` cannot fail.
        let _ = write!(text, "\n===== {what} =====\n\n{}\n", body.trim_end());
    }
    text
}

/// Whether the directory holds a file already; no directory there holds none, and one that cannot be read is why.
fn holds_files(dir: &Path) -> Result<bool, String> {
    match std::fs::read_dir(dir) {
        Ok(mut entries) => Ok(entries.next().is_some()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(format!("{}: {e}", dir.display())),
    }
}

#[cfg(test)]
mod tests {
    use super::{Asked, holds_files, write};

    // A directory that cannot be read is why, and is not one that holds nothing, which would be written over: here a file
    // stands where it would be. A directory that is not there, and an empty one, hold nothing. Fails where a read that
    // fails is taken as a directory with no files.
    #[test]
    fn a_directory_that_cannot_be_read_is_why_and_not_a_directory_that_holds_nothing() {
        let dir = tempfile::tempdir().expect("a directory");
        let file = dir.path().join("a-file");
        std::fs::write(&file, "not a directory").expect("a file");
        let why = holds_files(&file).expect_err("a file is no directory to read");
        assert!(why.starts_with(&file.display().to_string()), "{why}");
        assert_eq!(
            holds_files(&dir.path().join("none")),
            Ok(false),
            "no directory holds none"
        );
        let empty = dir.path().join("empty");
        std::fs::create_dir(&empty).expect("a directory");
        assert_eq!(holds_files(&empty), Ok(false), "an empty directory holds none");
        std::fs::write(empty.join("one"), "x").expect("a file");
        assert_eq!(holds_files(&empty), Ok(true), "a directory with a file holds one");
    }

    fn engineer() -> std::path::PathBuf {
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../flow/engineer")
    }

    // The first entry of a cell is written alone, from a search that ends once the cell was entered, with how big the
    // system prompt and the message are: one file for the cell, a line of sizes, and the files of no other cell. Fails
    // where the search runs on to its bounds (more rounds than its bound), where more than the first entry is written,
    // or where a size is not said. The engineer's flow, one cell asked: a few rounds of the search.
    #[test]
    fn a_cells_first_entry_is_written_alone_with_the_size_of_what_it_is_sent() {
        let out = tempfile::tempdir().expect("a directory");
        let asked = Asked {
            dir: &engineer(),
            out: out.path(),
            cell: Some("R1"),
            project: None,
            first: true,
            bounds: context::witness::BOUNDS,
        };
        let said = write(&asked, &crate::has(&engineer())).expect("the first entry of R1 is found");
        let files: Vec<_> = std::fs::read_dir(out.path().join("R1"))
            .expect("R1's directory")
            .map(|e| e.expect("an entry").file_name().to_string_lossy().to_string())
            .collect();
        assert_eq!(files.len(), 1, "{files:?}");
        assert!(files[0].contains("first"), "the file names the entry: {files:?}");
        let line = said.iter().find(|l| l.starts_with("R1: ")).expect("a line for R1");
        assert!(
            line.contains("the system prompt is ") && line.contains(" words (") && line.contains("the first message"),
            "{line}"
        );
        let rounds = said.last().expect("the search's line");
        let carried: usize = (rounds.split(' ').nth(4))
            .and_then(|n| n.parse().ok())
            .expect("a number of rounds");
        assert!(
            carried < context::witness::BOUNDS.rounds / 10,
            "the search ended once R1 was entered: {rounds}"
        );
    }

    // A cell the search did not enter within its bounds fails the command, naming it, after the lines of what was
    // written; the size of what it is sent is not given. Fails where a cell it found no first entry of is only named
    // and the command succeeds.
    #[test]
    fn a_cell_the_search_did_not_enter_fails_the_command_naming_it() {
        let out = tempfile::tempdir().expect("a directory");
        let asked = Asked {
            dir: &engineer(),
            out: out.path(),
            cell: Some("T4"),
            project: None,
            first: true,
            bounds: context::witness::Bounds {
                rounds: 3,
                plateau: 3,
                archive: 10,
                draws: 1,
            },
        };
        let why = write(&asked, &crate::has(&engineer())).expect_err("T4 is not reached in three rounds");
        assert!(why.contains("found no first entry of T4"), "{why}");
    }

    // Every agent's cell of the repository's engineer flow has a first entry the search finds within its bounds, so that
    // what each is first sent can be counted: the command succeeds, writes one file for each agent's cell and says the
    // size of each; the search ends well before its bound. Fails where a change of the flow, or of how a search enters
    // the cells, leaves a cell none of whose first entry the search reaches.
    #[test]
    fn the_search_finds_the_first_entry_of_every_agent_cell_of_the_engineers_flow() {
        let out = tempfile::tempdir().expect("a directory");
        let asked = Asked {
            dir: &engineer(),
            out: out.path(),
            cell: None,
            project: None,
            first: true,
            bounds: context::witness::BOUNDS,
        };
        let said = write(&asked, &crate::has(&engineer())).unwrap_or_else(|why| panic!("{why}"));
        let source = flow::read(&engineer()).expect("the engineer's flow is read");
        let compiled = flow::compile(&source, &crate::has(&engineer())).expect("the engineer's flow compiles");
        let agents: Vec<&str> = (compiled.cells.iter())
            .filter(|c| c.kind == flow::Kind::Agent)
            .map(|c| c.id.as_str())
            .collect();
        assert!(agents.len() > 1, "the engineer's flow has agents' cells");
        for id in &agents {
            let sized = format!("{id}: the system prompt is ");
            assert!(said.iter().any(|l| l.starts_with(&sized)), "no size of {id}: {said:#?}");
            let files = std::fs::read_dir(out.path().join(id))
                .expect("the cell's directory")
                .count();
            assert_eq!(files, 1, "one file for {id}");
        }
        let rounds = said.last().expect("the search's line");
        let carried: usize = (rounds.split(' ').nth(4))
            .and_then(|n| n.parse().ok())
            .expect("a number of rounds");
        assert!(
            carried < context::witness::BOUNDS.rounds / 2,
            "the search ended once each cell was entered: {rounds}"
        );
    }
}
