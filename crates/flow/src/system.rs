//! The system prompt of a line's session, made from the files beside the flows: the parts `agents/session.toml` names,
//! in the order it names them. A file of the project that its declaration names, headed as `session.toml` says; the
//! files of the project's design tree that hold the entries of each kind the line takes whole, each headed so as well;
//! the sets of rules for the agents that the line takes; a text of the engine's own words; and how a cell returns, made
//! from `agents/return/` with the words of each field and of each tool the flow names. It is the same for every cell of
//! a line, whose sets of rules and kinds of entries are the line's, and holds only what the line shares (principle
//! the-system-prompt-holds-what-a-line-shares).
//!
//! The engine gives it to a session as the session begins, and the owner's page shows it, both from [`parts`], so
//! that the page shows what is sent. Nothing here holds a word that is sent: only which part comes from which file, and
//! how the parts are put together.
//!
//! A part's text is kept in [`Piece`]s, what is sent as written apart from each place, `{name}`, that the engine fills
//! in a run; the page shows a place by its name. [`prompt`] puts the parts together as they are sent: each place
//! filled, and each setting a text names by its name between backticks given its value beside the name
//! ([`Settings`]), but in a file of the project, which is given as the project wrote it. Each part keeps the texts of
//! the files it is made of, each with its file ([`Said`]), so that [`check`] says what is wrong with a text against
//! the file that holds it, before any session begins; [`flow_texts`] are the flow's own texts sent in a message, which
//! name settings as well.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::agents::{
    AGENTS_DIR, Agents, DECLARATION, Declaration, Installation, LinePart, OUTPUTS, OfTheLine, ProjectPart, RULES_FILE,
    ReturnsPart, SessionPart, TREE_FILE, ToldAs, WordsPart, YOUR_LINE_FILE,
};
use crate::{CellSpec, Compiled, Kind};

/// The file, from the directory that holds the flows, that the part on returning is put together by.
const RETURN_FILE: &str = "agents/return/return.toml";

/// The file, from the directory that holds the flows, that says how a file of the project stands in the prompt.
const SESSION_FILE: &str = "agents/session.toml";

/// What a part of a line's system prompt is, as `agents/session.toml` names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Of {
    /// A file of the project.
    Project,
    /// The files of the project's design tree that hold the entries of a kind the line takes whole.
    EntryKind,
    /// A set of rules for the agents that the line takes.
    Rules,
    /// A text of the engine's own words.
    Words,
    /// How a cell returns.
    Returns,
}

impl Of {
    /// Whether the part is the project's own text, given as the project wrote it: no setting it names is given a value,
    /// since what the project writes is no text of the flow's.
    fn the_projects_own(self) -> bool {
        matches!(self, Of::Project | Of::EntryKind)
    }
}

/// One part of a line's system prompt, as the files say it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Part {
    pub of: Of,
    /// Its key in the files: a file of the project by its name in its declaration, the files of a kind of the design
    /// tree's entries by the kind's name in `tree.toml`, a set of rules by its name in `rules.toml`, a text of the
    /// engine's by its file in `agents/`, how a cell returns as `session.toml` names it.
    pub name: String,
    /// The file its words come from: a file of the project by its path in the project's checkout, the files of a kind
    /// of entries by the path of their directory there; any other by its path from the directory that holds the
    /// flows, with that directory's name before it.
    pub source: String,
    /// Its text; nothing of a file of the project that was not there to read.
    pub pieces: Vec<Piece>,
    /// Each text of the files beside the flows that the part is made of, with the places the builder fills filled:
    /// of a file of the project, the heading it stands under; of the engine's words, what fills `{your_line}` as well.
    pub texts: Vec<Said>,
}

/// A text of a file beside the flows, with that file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Said {
    /// The file, by its path from the directory that holds the flows, with that directory's name before it; or, of a
    /// flow's own text, the thing of the flow it is.
    pub source: String,
    pub text: String,
    /// Its places, `{name}`, are filled as it is sent; else it is sent as written, braces and all.
    pub places: bool,
}

/// A piece of the text of a part.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "piece", rename_all = "camelCase")]
pub enum Piece {
    /// Sent as written.
    Text { text: String },
    /// A place filled in a run, by its name.
    Slot { name: String },
}

/// A file of the project, by its path in the project's checkout, as [`parts`] asks for it: its text; nothing where there
/// is no checkout or the file is not in it, which a project that does not write it leaves; or why it is there and cannot
/// be read, which is no file that is not there.
pub fn project_file(checkout: Option<&std::path::Path>, path: &str) -> Result<Option<String>, String> {
    let Some(checkout) = checkout else {
        return Ok(None);
    };
    match std::fs::read_to_string(checkout.join(path)) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{path} cannot be read in the project's checkout: {e}")),
    }
}

/// The files under the directory `dir` of the project's checkout, each by its path in the checkout, in the byte order
/// of their paths, as [`parts`] asks for them: none where there is no checkout or it holds no such directory; or why
/// they cannot be listed, a symbolic link at the directory or under it among them, which no file of the project is
/// read through.
pub fn project_files_under(checkout: Option<&Path>, dir: &str) -> Result<Vec<String>, String> {
    let Some(checkout) = checkout else {
        return Ok(Vec::new());
    };
    let within = dir.trim_end_matches('/');
    let at = checkout.join(within);
    match std::fs::symlink_metadata(&at) {
        Ok(meta) if meta.file_type().is_symlink() => return Err(linked(within)),
        Ok(meta) if meta.is_dir() => {}
        Ok(_) => return Err(format!("{within} is no directory of the project's checkout")),
        // default: a checkout that holds no such directory holds no file under it.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("{within} cannot be listed in the project's checkout: {e}")),
    }
    let mut files = Vec::new();
    files_in(&at, within, &mut files)?;
    files.sort();
    Ok(files)
}

/// Why a path of the project is not read: it is a symbolic link, which could carry into a system prompt a file the
/// project's protection of its files does not cover.
fn linked(path: &str) -> String {
    format!("{path} is a symbolic link, which no file of the project is read through")
}

/// Adds to `files` each file in the directory at `at`, whose path in the checkout is `path`, and in the directories in
/// it, each by its path in the checkout; or says why they cannot be listed.
fn files_in(at: &Path, path: &str, files: &mut Vec<String>) -> Result<(), String> {
    let cannot = |e: std::io::Error| format!("{path} cannot be listed in the project's checkout: {e}");
    for entry in std::fs::read_dir(at).map_err(cannot)? {
        let entry = entry.map_err(cannot)?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            return Err(format!("a file's name in {path} is not UTF-8"));
        };
        let inner = format!("{path}/{name}");
        let kind = entry.file_type().map_err(cannot)?;
        if kind.is_symlink() {
            return Err(linked(&inner));
        } else if kind.is_dir() {
            files_in(&entry.path(), &inner, files)?;
        } else if kind.is_file() {
            files.push(inner);
        }
    }
    Ok(())
}

/// The parts of the system prompt of the session of the cell's line, in their order. A file of the project is read by
/// `read`, by its path in the project's checkout: its text, nothing where there is nothing to read it in, or why it
/// cannot be read; the files under a directory of it are listed by `under`, as [`project_files_under`] lists them. Or
/// everything that keeps it from being made, as [`made`] says it. `declaration` is the project's; where there is none,
/// a file of the project is a part with nothing in it, since nothing says where it is.
pub fn parts(
    agents: &Agents,
    declaration: Option<&Declaration>,
    flow: &Compiled,
    cell: &CellSpec,
    read: impl Fn(&str) -> Result<Option<String>, String>,
    under: impl Fn(&str) -> Result<Vec<String>, String>,
) -> Result<Vec<Part>, Vec<String>> {
    let (parts, wrong) = made(agents, declaration, flow, cell, read, under);
    if wrong.is_empty() { Ok(parts) } else { Err(wrong) }
}

/// The parts of the system prompt of the session of the cell's line that can be made, in their order, and what keeps
/// the others from being made, each once: a file of the project that cannot be read or a directory of it that cannot be
/// listed, a set of rules the line takes or a tool the flow names that nothing beside the flows defines, and a kind of
/// the design tree's entries the line takes that `tree.toml` does not have.
pub fn made(
    agents: &Agents,
    declaration: Option<&Declaration>,
    flow: &Compiled,
    cell: &CellSpec,
    read: impl Fn(&str) -> Result<Option<String>, String>,
    under: impl Fn(&str) -> Result<Vec<String>, String>,
) -> (Vec<Part>, Vec<String>) {
    let session = &agents.session;
    let mut out = Vec::new();
    let mut wrong: Vec<String> = Vec::new();
    for part in &session.parts {
        match part {
            SessionPart::Project(ProjectPart { project }) => {
                let project = project.to_string();
                let Some(declaration) = declaration else {
                    out.push(Part {
                        of: Of::Project,
                        name: project.clone(),
                        source: project,
                        pieces: Vec::new(),
                        texts: Vec::new(),
                    });
                    continue;
                };
                let Some(file) = declaration.files.get(&project) else {
                    wrong.push(format!(
                        "{DECLARATION} has no file `{project}`, which session.toml names"
                    ));
                    continue;
                };
                let heading = Said {
                    source: agents.source(SESSION_FILE),
                    text: as_written(&fill(&session.heading, &[("path", &file.path), ("text", "")])),
                    places: true,
                };
                let pieces = match read(&file.path) {
                    Ok(Some(text)) => fill(&session.heading, &[("path", &file.path), ("text", text.trim_end())]),
                    Ok(None) => Vec::new(),
                    Err(why) => {
                        wrong.push(why);
                        continue;
                    }
                };
                out.push(Part {
                    of: Of::Project,
                    name: project,
                    source: file.path.clone(),
                    pieces,
                    texts: vec![heading],
                });
            }
            SessionPart::Line(LinePart { line: OfTheLine::Rules }) => {
                for name in &cell.system {
                    match rules(agents, name) {
                        Ok(part) => out.push(part),
                        Err(why) => wrong.push(why),
                    }
                }
            }
            SessionPart::Line(LinePart {
                line: OfTheLine::EntryKinds,
            }) => {
                for kind in entry_kinds(flow, cell) {
                    match entries(agents, declaration, kind, &read, &under) {
                        Ok(part) => out.push(part),
                        Err(why) => wrong.push(why),
                    }
                }
            }
            SessionPart::Words(WordsPart { words }) => {
                // The files beside the flows are read with each text the session names, so that one that is not there
                // is a fault of what was given, said as the others are.
                let Some(text) = agents.words.get(words).map(String::as_str) else {
                    wrong.push(format!(
                        "{AGENTS_DIR}/{words}: the text the session names is not among those read"
                    ));
                    continue;
                };
                let source = agents.source(&format!("{AGENTS_DIR}/{words}"));
                let pieces = with_slots(text.trim_end());
                let mut texts = vec![Said {
                    source: source.clone(),
                    text: text.to_string(),
                    places: true,
                }];
                // What fills `{your_line}` is the engine's words as well, with the commands its place names filled.
                if pieces
                    .iter()
                    .any(|p| matches!(p, Piece::Slot { name } if name == "your_line"))
                {
                    let line = &agents.your_line;
                    let source = agents.source(&format!("{AGENTS_DIR}/{YOUR_LINE_FILE}"));
                    for text in [
                        &line.branch,
                        &line.follows_main,
                        &line.reads_only,
                        &line.writes,
                        &line.or,
                        &line.tests_only.replace("{paths}", ""),
                    ] {
                        texts.push(Said {
                            source: source.clone(),
                            text: text.clone(),
                            places: false,
                        });
                    }
                }
                out.push(Part {
                    of: Of::Words,
                    name: words.clone(),
                    source,
                    pieces,
                    texts,
                });
            }
            SessionPart::Returns(ReturnsPart { returns }) => {
                let (mut texts, filling, missing) = returning(agents, flow);
                wrong.extend(missing);
                let pieces = with_slots(&texts.iter().map(|s| s.text.as_str()).collect::<String>());
                // What fills a place of a tool's words is sent as well.
                texts.extend(filling);
                out.push(Part {
                    of: Of::Returns,
                    name: returns.name().to_string(),
                    source: agents.source(RETURN_FILE),
                    pieces,
                    texts,
                });
            }
        }
    }
    let mut once = Vec::new();
    for what in wrong {
        if !once.contains(&what) {
            once.push(what);
        }
    }
    (out, once)
}

/// The kinds of the design tree's entries the cell's line takes whole, in the order its file names them: none for a
/// cell on no line.
fn entry_kinds<'f>(flow: &'f Compiled, cell: &CellSpec) -> &'f [String] {
    match (cell.line.as_ref()).and_then(|line| flow.lines.get(line)) {
        Some(line) => &line.entry_kinds,
        // default: an engine cell is on no line and takes none, and the line an agent cell names is always compiled.
        None => &[],
    }
}

/// The directory of the project's checkout that holds the files of a kind of entries, the source of its part: `dir`, the
/// kind's directory under the design tree, under `tree`, the tree's directory, each as written with or without a `/` at
/// its end.
pub fn entries_dir(tree: &str, dir: &str) -> String {
    let (tree, dir) = (tree.trim_end_matches('/'), dir.trim_end_matches('/'));
    match tree.is_empty() {
        true => format!("{dir}/"),
        false => format!("{tree}/{dir}/"),
    }
}

/// The part of a kind of the design tree's entries the line takes whole, by the kind's name in `tree.toml`: each
/// Markdown file under the kind's directory of the project's tree (`tree` of its declaration), listed by `under` and
/// read by `read`, in the byte order of their paths, which puts a concept's file before its subdirectory's, each whole
/// under its path as `session.toml` heads a file of the project, so that the agent knows where it came from. A part
/// with nothing in it where there is no declaration, since nothing says where the tree is. Or why it cannot be made: a
/// kind `tree.toml` does not have, a directory that cannot be listed or a file that cannot be read.
fn entries(
    agents: &Agents,
    declaration: Option<&Declaration>,
    kind: &str,
    read: &impl Fn(&str) -> Result<Option<String>, String>,
    under: &impl Fn(&str) -> Result<Vec<String>, String>,
) -> Result<Part, String> {
    let session = &agents.session;
    let kinds = &agents.acts.tree.format.kinds;
    let Some(of) = kinds.iter().find(|of| of.kind == kind) else {
        return Err(format!(
            "{AGENTS_DIR}/{TREE_FILE} has no kind of entries `{kind}`, which a line takes"
        ));
    };
    let Some(declaration) = declaration else {
        return Ok(Part {
            of: Of::EntryKind,
            name: kind.to_string(),
            source: of.dir.clone(),
            pieces: Vec::new(),
            texts: Vec::new(),
        });
    };
    let dir = entries_dir(&declaration.tree, &of.dir);
    let heading = Said {
        source: agents.source(SESSION_FILE),
        text: as_written(&fill(&session.heading, &[("path", &dir), ("text", "")])),
        places: true,
    };
    let mut paths = under(dir.as_str())?;
    paths.retain(|path| path.ends_with(".md"));
    paths.sort();
    paths.dedup();
    let mut pieces = Vec::new();
    for path in &paths {
        // default: a file listed that is gone as it is read is no file of the tree to give.
        let Some(text) = read(path.as_str())? else { continue };
        if !pieces.is_empty() {
            pieces.push(Piece::Text {
                text: "\n\n".to_string(),
            });
        }
        pieces.extend(fill(&session.heading, &[("path", path), ("text", text.trim_end())]));
    }
    Ok(Part {
        of: Of::EntryKind,
        name: kind.to_string(),
        source: dir,
        pieces: join(pieces),
        texts: vec![heading],
    })
}

/// A set of rules the line takes, by its name: one beside the flows, in `rules.toml`.
fn rules(agents: &Agents, name: &str) -> Result<Part, String> {
    let Some(set) = agents.rules.get(name) else {
        return Err(format!("{RULES_FILE} has no set `{name}`, which a line takes"));
    };
    // default: the directory label of the constant rules path only builds the name of a file in a message, and a set
    // that is missing is refused.
    let dir = RULES_FILE.rsplit_once('/').map_or("", |(dir, _)| dir);
    let (text, source) = (set.text.as_str(), agents.source(&format!("{dir}/{}", set.file)));
    Ok(Part {
        of: Of::Rules,
        name: name.to_string(),
        source: source.clone(),
        pieces: written(text.trim_end()),
        texts: vec![Said {
            source,
            text: text.to_string(),
            places: false,
        }],
    })
}

/// How a cell returns, the part on returning of a line's system prompt: the same for every cell of the flow, each field
/// and each tool the flow names with its words, in the order `[how_you_return]` of `return.toml` sets. Or that the flow
/// names a tool that `agents/tools/` does not define.
pub fn how_you_return(agents: &Agents, flow: &Compiled) -> Result<Vec<Piece>, Vec<String>> {
    let (texts, _, wrong) = returning(agents, flow);
    if !wrong.is_empty() {
        return Err(wrong);
    }
    Ok(with_slots(&texts.iter().map(|s| s.text.as_str()).collect::<String>()))
}

/// The texts how a cell returns is made of, each with its file, in their order, which written one after another are
/// its text; the words that may fill a place of a tool's words, each with its tool's file; and each tool the flow
/// names that `agents/tools/` does not define, and each field the form and its lists name that nothing defines.
fn returning(agents: &Agents, flow: &Compiled) -> (Vec<Said>, Vec<Said>, Vec<String>) {
    let told = &agents.returns.how_you_return;
    let ret = agents.source(RETURN_FILE);
    let field = |name: &str| agents.source(&format!("{AGENTS_DIR}/return/fields/{name}.toml"));
    let tool = |name: &str| agents.source(&format!("{AGENTS_DIR}/tools/{name}.toml"));
    let item = |words: &str| told.item.replace("{text}", words.trim_end());
    // A field the form or the lists name that the files do not define is left out of what is said, and said here: the
    // files are read with each they name, so it is a fault of what was given.
    let mut wrong: Vec<String> = Vec::new();
    for (list, names) in [
        ("the form's outcome", &agents.returns.form.outcome),
        ("the form's tools", &agents.returns.form.tools),
        ("how_you_return's listed", &told.listed),
        ("how_you_return's reads", &told.reads),
    ] {
        for name in names.iter().filter(|name| !agents.fields.contains_key(name.as_str())) {
            wrong.push(format!(
                "{RETURN_FILE}: {list} names `{name}`, which {AGENTS_DIR}/return/fields/ does not define"
            ));
        }
    }
    let mut said: Vec<Said> = Vec::new();
    // A paragraph after a blank line, an item of a list after a line's end, the words told with those of `outputs`
    // after a space.
    let mut put = |source: String, before: &str, text: &str| {
        let before = if said.is_empty() { "" } else { before };
        said.push(Said {
            source,
            text: format!("{before}{text}"),
            places: true,
        });
    };
    // The fields of the form, in its order.
    let in_order: Vec<&str> = (agents.returns.form.outcome.iter())
        .map(String::as_str)
        .filter(|name| agents.fields.get(*name).is_some_and(|field| field.in_flow(flow)))
        .collect();
    let told_as = |as_: ToldAs| {
        (in_order.iter())
            .filter(move |name| agents.fields[**name].told == as_)
            .map(|name| (*name, &agents.fields[*name]))
    };
    put(ret.clone(), "\n\n", &told.heading);
    put(ret.clone(), "\n\n", &told.first);
    let holds = |name: &String| agents.fields.get(name).is_some_and(|field| field.in_flow(flow));
    let beside = if agents.returns.form.tools.iter().any(holds) {
        told.beside.as_str()
    } else {
        ""
    };
    put(ret.clone(), "\n\n", &told.kinds.trim_end().replace("{beside}", beside));
    for (name, words) in told_as(ToldAs::Alone) {
        put(field(name), "\n\n", words.words.trim_end());
        if name == OUTPUTS {
            for (with, words) in told_as(ToldAs::WithOutputs) {
                put(field(with), " ", words.words.trim_end());
            }
        }
    }
    let listed: Vec<(&String, _)> = (told.listed.iter())
        .filter_map(|n| agents.fields.get(n).map(|f| (n, f)))
        .filter(|(_, field)| field.in_flow(flow))
        .collect();
    if !listed.is_empty() {
        put(ret.clone(), "\n\n", told.fields.trim_end());
        for (i, (name, words)) in listed.iter().enumerate() {
            put(field(name), if i == 0 { "\n\n" } else { "\n" }, &item(&words.words));
        }
        for (name, words) in &listed {
            if let Some(also) = &words.also {
                put(field(name), "\n\n", also.trim_end());
            }
        }
    }
    let reads: Vec<String> = (told.reads.iter())
        .filter(|n| holds(n))
        .map(|n| format!("`{n}`"))
        .collect();
    if !reads.is_empty() {
        put(
            ret.clone(),
            "\n\n",
            &told.owner_reads.replace("{fields}", &and(&reads, &told.and)),
        );
    }
    let mut filling = Vec::new();
    // The tools of the flow's form, which every agent cell of it has.
    let tools = crate::form::tools(flow);
    if !tools.is_empty() {
        let limits: Vec<String> = tools
            .iter()
            .filter_map(|name| agents.tools.get(*name).map(|tool| (name, tool)))
            .map(|(name, tool)| (told.limit.replace("{tool}", name)).replace("{requests}", &tool.requests.to_string()))
            .collect();
        let limits = limits.join(&told.limits_between);
        put(ret.clone(), "\n\n", &told.tools.trim_end().replace("{limits}", &limits));
        let mut first = true;
        for name in tools {
            match agents.tools.get(name) {
                Some(words) => {
                    put(tool(name), if first { "\n\n" } else { "\n" }, &item(&words.words));
                    first = false;
                    for text in words.places.values().flat_map(|ways| ways.values()) {
                        filling.push(Said {
                            source: tool(name),
                            text: text.clone(),
                            places: false,
                        });
                    }
                }
                None => wrong.push(format!(
                    "the flow names the tool `{name}`, which agents/tools/ does not have"
                )),
            }
        }
    }
    (said, filling, wrong)
}

/// The start of the names of the project's own settings: a fault that names one of them as having no value is the
/// project's fault, and one that names any other is the flow's.
pub const PROJECT_SETTINGS: &str = "project.";

/// Whether the fault, as [`check`] says it, is of a setting of the project's that has no value.
pub fn lacks_project_setting(fault: &str) -> bool {
    fault.contains(&format!("names the setting `{PROJECT_SETTINGS}"))
}

/// What is wrong with the texts the parts are made of, each with the file that holds it, each once: a place that
/// `fills` says the engine does not fill, and, but in what heads the project's own files, a setting a text names that
/// has no value.
pub fn check(parts: &[Part], settings: &Settings, fills: impl Fn(&str) -> bool) -> Vec<String> {
    let mut wrong: Vec<String> = Vec::new();
    let mut said = |what: String| {
        if !wrong.contains(&what) {
            wrong.push(what);
        }
    };
    for part in parts {
        for text in &part.texts {
            for piece in with_slots(&text.text).into_iter().filter(|_| text.places) {
                if let Piece::Slot { name } = piece
                    && !fills(&name)
                {
                    said(format!("{}: the engine fills no place `{{{name}}}`", text.source));
                }
            }
            if part.of.the_projects_own() {
                continue;
            }
            // default: `named_in(..).err().unwrap_or_default()` takes the names with no value from the `Err`, and none
            // where all have values.
            for name in settings.named_in(&text.text).err().unwrap_or_default() {
                said(format!(
                    "{}: names the setting `{name}`, which has no value",
                    text.source
                ));
            }
        }
    }
    wrong
}

/// The flow's own texts that a message sends its agent cells, each with what of the flow it is: each agent cell's
/// task, what it does when each datum it watches is new, and the words of each block, what it is and what a cell that
/// writes it is told of writing it, and, where the cell hands in a block every time, besides.
pub fn flow_texts(flow: &Compiled) -> Vec<Said> {
    let mut out = Vec::new();
    for cell in flow.cells.iter().filter(|c| c.kind == Kind::Agent) {
        let id = cell.id.as_str();
        if let Some(task) = &cell.task {
            out.push(Said {
                source: format!("cell {id}, its task"),
                text: task.clone(),
                places: false,
            });
        }
        for watched in &cell.watches {
            if let Some(does) = &watched.does {
                out.push(Said {
                    source: format!("cell {id}, what it does when {} is new", watched.name),
                    text: does.clone(),
                    places: false,
                });
            }
        }
    }
    for (name, block) in &flow.blocks {
        if let Some(what) = &block.what {
            out.push(Said {
                source: format!("block {}, its words", name.as_str()),
                text: what.clone(),
                places: false,
            });
        }
        if let Some(words) = &block.words {
            out.push(Said {
                source: format!("block {}, what its writer is told", name.as_str()),
                text: words.clone(),
                places: false,
            });
        }
        if let Some(words) = &block.words_if_marked {
            out.push(Said {
                source: format!(
                    "block {}, what its writer is told if it hands in a block every time",
                    name.as_str()
                ),
                text: words.clone(),
                places: false,
            });
        }
    }
    out
}

/// The names the parts of a line's system prompt that are not the line's sets of rules are given, as
/// `agents/session.toml` names them: a file of the project by its name in its declaration, a text of the engine's by its
/// file, how a cell returns by its name. A set of rules that took one of them would be told apart from it by nothing.
pub fn reserved(agents: &Agents) -> Vec<String> {
    (agents.session.parts.iter())
        .filter_map(|part| match part {
            SessionPart::Project(_) => part.file().map(str::to_string),
            SessionPart::Words(WordsPart { words }) => Some(words.clone()),
            SessionPart::Returns(ReturnsPart { returns }) => Some(returns.name().to_string()),
            SessionPart::Line(_) => None,
        })
        .collect()
}

/// The settings a text sent to an agent may name, each by its name, with its value, or with none where the
/// installation has none for it: the project's, in `[project]` of its declaration, each as `project.<name>`; and the
/// installation's that `names` in `agents/installation.toml` beside the flows lists, whose values the installation
/// holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings(BTreeMap<String, Option<String>>);

impl Settings {
    /// The settings the project's declaration gives, none where there is none, and those of the installation `names`
    /// lists, each with the value `value` gives it.
    pub fn of(
        project: Option<&Declaration>,
        names: &Installation,
        installation: impl Fn(&str) -> Option<String>,
    ) -> Settings {
        let mut values = BTreeMap::new();
        for (name, value) in project.iter().flat_map(|p| &p.project) {
            values.insert(format!("{PROJECT_SETTINGS}{name}"), Some(value.clone()));
        }
        for name in &names.names {
            values.entry(name.clone()).or_insert_with(|| installation(name));
        }
        Settings(values)
    }

    /// The names of the settings, in the order of their names.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(String::as_str)
    }

    /// The text with the value of each setting it names written beside the name: `` `owner.language` `` becomes
    /// `` `owner.language` (Chinese) ``. A name is what stands between two backticks outside a block of code, where it
    /// is one of these settings; anything else between backticks is left as it is. Or every setting the text names
    /// that has no value, each once, in the order of the text: such a text is not given with the name bare, which the
    /// agent could not tell from a setting the owner left empty.
    pub fn named_in(&self, text: &str) -> Result<String, Vec<String>> {
        let mut out = String::with_capacity(text.len());
        let mut lacking: Vec<String> = Vec::new();
        let mut at = 0;
        for (start, end) in quoted(text) {
            let name = &text[start..end];
            match self.0.get(name) {
                None => {}
                Some(Some(value)) => {
                    out.push_str(&text[at..=end]);
                    out.push_str(&format!(" ({value})"));
                    at = end + 1;
                }
                Some(None) if !lacking.iter().any(|l| l == name) => lacking.push(name.to_string()),
                Some(None) => {}
            }
        }
        out.push_str(&text[at..]);
        if lacking.is_empty() { Ok(out) } else { Err(lacking) }
    }
}

/// The system prompt the parts make, as it is sent: each part's text with its places filled by `fill`, and, but in the
/// project's own files, each setting it names given its value beside its name; the parts apart by a blank line, a part
/// with no text left out. Or what is wrong with it, each once, with the file it is in: a place `fill` does not fill, a
/// setting named that has no value.
pub fn prompt(
    parts: &[Part],
    settings: &Settings,
    fill: impl Fn(&str) -> Option<String>,
) -> Result<String, Vec<String>> {
    let mut wrong: Vec<String> = Vec::new();
    let mut said = |what: String| {
        if !wrong.contains(&what) {
            wrong.push(what);
        }
    };
    let mut texts = Vec::new();
    for part in parts {
        let mut text = String::new();
        for piece in &part.pieces {
            match piece {
                Piece::Text { text: written } => text.push_str(written),
                Piece::Slot { name } => match fill(name) {
                    Some(value) => text.push_str(&value),
                    None => said(format!("{}: the engine fills no place `{{{name}}}`", part.source)),
                },
            }
        }
        if !part.of.the_projects_own() {
            match settings.named_in(&text) {
                Ok(named) => text = named,
                Err(lacking) => {
                    for name in lacking {
                        said(format!(
                            "{}: names the setting `{name}`, which has no value",
                            part.source
                        ));
                    }
                }
            }
        }
        if !text.is_empty() {
            texts.push(text);
        }
    }
    if wrong.is_empty() {
        Ok(texts.join("\n\n"))
    } else {
        Err(wrong)
    }
}

/// Where each text between two backticks stands, from its first byte to the byte of the backtick that closes it. A
/// block of code, between fences of three backticks or more, holds none: what it holds is code, given as it is. A
/// backtick that nothing closes before a blank line or the end of the text opens nothing.
fn quoted(text: &str) -> Vec<(usize, usize)> {
    let bytes = text.as_bytes();
    let mut spans = Vec::new();
    let mut open: Option<usize> = None;
    let mut fenced = false;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\n' && open.is_some() {
            let line = bytes[i + 1..].iter().take_while(|b| **b != b'\n');
            if line.clone().all(|b| b.is_ascii_whitespace()) {
                open = None;
            }
        }
        if bytes[i] != b'`' {
            i += 1;
            continue;
        }
        let run = bytes[i..].iter().take_while(|b| **b == b'`').count();
        if run >= 3 {
            fenced = !fenced;
            open = None;
        } else if run == 1 && !fenced {
            match open.take() {
                Some(start) => spans.push((start, i)),
                None => open = Some(i + 1),
            }
        }
        i += run;
    }
    spans
}

/// Names joined by commas, the last by `and`.
fn and(names: &[String], and: &str) -> String {
    match names.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{}{and}{last}", rest.join(", ")),
        None => String::new(),
    }
}

/// Pieces as the files write them, each place by its name.
pub fn as_written(pieces: &[Piece]) -> String {
    (pieces.iter())
        .map(|piece| match piece {
            Piece::Text { text } => text.clone(),
            Piece::Slot { name } => format!("{{{name}}}"),
        })
        .collect()
}

/// The text in a fenced block, so that nothing it holds reads as the structure of the words around it, a heading or a
/// list: the fence is longer than any run of backquotes in it, and at least three.
pub fn fenced(text: &str) -> String {
    let fence = "`".repeat(fence_width(text));
    format!("{fence}\n{text}\n{fence}")
}

/// How many backticks a fence needs to contain this text.
pub(crate) fn fence_width(text: &str) -> usize {
    // default: a text with no run of backquotes has the longest run 0, and the fence is then the shortest allowed.
    let longest = (text.split(|c| c != '`')).map(str::len).max().unwrap_or(0);
    longest.max(2) + 1
}

/// A text in at most `budget` bytes: as it is where it is no longer, and otherwise its beginning and its end with
/// `left`, in which `{bytes}` is how many bytes were left out and `{lines}` how many whole lines, on a line between
/// them. The beginning is as many whole lines as fit in two thirds of what the marker leaves, the end as many whole
/// lines as fit in the rest; where a line is longer than that room, the beginning or the end is a part of it, cut at a
/// character, and a line of which a part is kept is not counted as left out. The marker is longer than `budget` only
/// where `budget` has no room for it.
pub fn within(text: &str, budget: usize, left: &str) -> String {
    within_counted(text, budget, left).0
}

/// [`within`], and how many bytes it left out: none where the text is as it was.
pub fn within_counted(text: &str, budget: usize, left: &str) -> (String, usize) {
    let cut = within_cut(text, budget, left);
    (cut.text, cut.out)
}

/// What [`within`] gave of a text: the text given, how many bytes of the original it left out, and how its two ends
/// stand in the original: the first `head` bytes and the last `tail` bytes of it are what is given of it, and what the
/// text given holds besides them, a line with the marker and the line breaks around it, begins at `head` in the text
/// given. A text as it was has all of it in `head` and none in `tail`, and adds nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cut {
    pub text: String,
    pub out: usize,
    pub head: usize,
    pub tail: usize,
}

impl Cut {
    /// Where the text given holds what it adds to the original, the marker with its line breaks, as the byte it begins
    /// at and the byte it ends before; none where it adds nothing.
    pub fn added(&self) -> Option<(usize, usize)> {
        (self.out > 0).then(|| (self.head, self.text.len() - self.tail))
    }
}

/// [`within_counted`], with where the ends of the text stand: see [`Cut`].
pub fn within_cut(text: &str, budget: usize, left: &str) -> Cut {
    if text.len() <= budget {
        return Cut {
            text: text.to_string(),
            out: 0,
            head: text.len(),
            tail: 0,
        };
    }
    let total = text.lines().count();
    let marker = |bytes: usize, lines: usize| {
        left.replace("{bytes}", &bytes.to_string())
            .replace("{lines}", &lines.to_string())
    };
    // Two bytes are the line breaks around the marker, which is at its longest where every byte is left out.
    let room = budget.saturating_sub(marker(text.len(), total).len() + 2);
    let head = head_within(text, room * 2 / 3);
    let tail = tail_within(&text[head.len()..], room - head.len().min(room));
    let lines = total.saturating_sub(head.lines().count() + tail.lines().count());
    let (head, tail) = (head.trim_end_matches('\n'), tail.trim_start_matches('\n'));
    let out = text.len() - head.len() - tail.len();
    Cut {
        text: format!("{head}\n{}\n{tail}", marker(out, lines)),
        out,
        head: head.len(),
        tail: tail.len(),
    }
}

/// The most whole lines of a text, each with its line break, that fit in `room` bytes; where the first is longer, the
/// most of it that does, at a character.
fn head_within(text: &str, room: usize) -> &str {
    let cut = char_boundary_before(text, room);
    match text[..cut].rfind('\n') {
        Some(i) => &text[..=i],
        None => &text[..cut],
    }
}

/// The most whole lines at the end of a text that fit in `room` bytes; where the last is longer, the most of it that
/// does, at a character.
fn tail_within(text: &str, room: usize) -> &str {
    let from = char_boundary_after(text, text.len().saturating_sub(room));
    let starts_a_line = from == 0 || text.as_bytes()[from - 1] == b'\n';
    let line = match text[from..].find('\n') {
        _ if starts_a_line => from,
        Some(i) => from + i + 1,
        None => text.len(),
    };
    match line < text.len() {
        true => &text[line..],
        false => &text[from..],
    }
}

/// The last place at or before `at` where a character begins, or the end of the text where `at` is past it.
fn char_boundary_before(text: &str, at: usize) -> usize {
    let mut at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}

/// The first place at or after `at` where a character begins.
fn char_boundary_after(text: &str, at: usize) -> usize {
    let mut at = at;
    while !text.is_char_boundary(at) {
        at += 1;
    }
    at
}

/// A text sent as written, or nothing where there is none.
pub fn written(text: &str) -> Vec<Piece> {
    if text.is_empty() {
        return Vec::new();
    }
    vec![Piece::Text { text: text.to_string() }]
}

/// A text with the places the flow fills in filled, each by its name; a place filled in a run stays one. What fills a
/// place is sent as it is: a place in it is not filled again.
pub fn fill(text: &str, known: &[(&str, &str)]) -> Vec<Piece> {
    let pieces = (with_slots(text).into_iter())
        .map(|piece| match &piece {
            Piece::Slot { name } => match known.iter().find(|(k, _)| k == name) {
                Some((_, value)) => Piece::Text {
                    text: value.to_string(),
                },
                None => piece,
            },
            Piece::Text { .. } => piece,
        })
        .collect();
    join(pieces)
}

/// Pieces with each run of text made one, and no empty text.
pub fn join(pieces: Vec<Piece>) -> Vec<Piece> {
    let mut out: Vec<Piece> = Vec::new();
    for piece in pieces {
        match (out.last_mut(), piece) {
            (Some(Piece::Text { text }), Piece::Text { text: more }) => text.push_str(&more),
            (_, piece) => out.push(piece),
        }
    }
    out.retain(|p| !matches!(p, Piece::Text { text } if text.is_empty()));
    out
}

/// A text with its places to fill in apart from what is sent as written, the places found as every reader of the
/// engine's words finds them ([`crate::agents::pieces`]).
pub fn with_slots(text: &str) -> Vec<Piece> {
    let pieces = (crate::agents::pieces(text).into_iter()).map(|piece| match piece {
        crate::agents::Piece::Text(text) => Piece::Text { text: text.to_string() },
        crate::agents::Piece::Place(name) => Piece::Slot { name: name.to_string() },
    });
    join(pieces.collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(text: &str) -> Piece {
        Piece::Text { text: text.into() }
    }

    #[test]
    fn a_place_to_fill_in_is_told_apart_from_what_is_sent_as_written_and_a_lone_brace_is_sent() {
        assert_eq!(
            with_slots("Work here. {your_line} Write in {owner_language}."),
            vec![
                text("Work here. "),
                Piece::Slot {
                    name: "your_line".into()
                },
                text(" Write in "),
                Piece::Slot {
                    name: "owner_language".into()
                },
                text(".")
            ]
        );
        assert_eq!(with_slots("a {\"type\": 1} b {x"), vec![text("a {\"type\": 1} b {x")]);
        assert_eq!(with_slots("as {{name}} says"), vec![text("as {{name}} says")]);
        assert_eq!(with_slots(""), Vec::<Piece>::new());
    }

    #[test]
    fn what_fills_a_place_is_not_filled_again() {
        assert_eq!(
            fill("## {task}", &[("task", "say {{q}} and {x}")]),
            vec![text("## say {{q}} and {x}")]
        );
    }

    /// The settings of the tests: the project's `research` and `test_names`, and the installation's `owner.language`,
    /// `agents.subagents.most` and `github.checks`, the last with no value.
    fn settings() -> Settings {
        let project: Declaration = toml::from_str(
            "tree = \"design/\"\n[files]\n[project]\nresearch = \"research/\"\ntest_names = \"By its own name.\"\n\
             [heavy]\ncommands = []\n[environment]\n",
        )
        .unwrap();
        let names = Installation {
            names: ["owner.language", "agents.subagents.most", "github.checks"]
                .map(String::from)
                .to_vec(),
            ..Default::default()
        };
        Settings::of(Some(&project), &names, |name| match name {
            "owner.language" => Some("Chinese".to_string()),
            "agents.subagents.most" => Some("3".to_string()),
            _ => None,
        })
    }

    // Each setting a text names has its value beside its name, wherever it stands and however often; a name that is no
    // setting, as a path, a block or a key the installation has but the flow does not name, has none.
    #[test]
    fn each_named_setting_has_its_value_beside_it_and_an_unknown_one_has_none() {
        let text = "Write in `owner.language`; at most `agents.subagents.most`; name tests as `project.test_names` \
                    says, in `project.research`. Not `agents.slots`, `owner.voice`, `design/constitution.md`, `plan` or \
                    `owner.language is`. Again `owner.language`.";
        assert_eq!(
            settings().named_in(text).unwrap(),
            "Write in `owner.language` (Chinese); at most `agents.subagents.most` (3); name tests as \
             `project.test_names` (By its own name.) says, in `project.research` (research/). Not `agents.slots`, \
             `owner.voice`, `design/constitution.md`, `plan` or `owner.language is`. Again `owner.language` (Chinese)."
        );
        assert_eq!(
            settings().names().collect::<Vec<_>>(),
            [
                "agents.subagents.most",
                "github.checks",
                "owner.language",
                "project.research",
                "project.test_names"
            ]
        );
    }

    // A setting a text names that has no value is said, once, and the text is not given with it bare.
    #[test]
    fn a_named_setting_with_no_value_is_said_and_not_given_bare() {
        let text = "Among `github.checks`, in `owner.language`, again `github.checks`.";
        assert_eq!(settings().named_in(text).unwrap_err(), ["github.checks"]);
    }

    // What a block of code holds is code: no setting is named in it. A backtick nothing closes before a blank line opens
    // nothing, so that the setting after it is still named.
    #[test]
    fn neither_code_nor_a_stray_backtick_hides_or_makes_a_name() {
        let fenced = "```toml\nkey = `owner.language`\n```\nIn `owner.language`.";
        assert_eq!(
            settings().named_in(fenced).unwrap(),
            "```toml\nkey = `owner.language`\n```\nIn `owner.language` (Chinese)."
        );
        let stray = "A stray ` here.\n\nWrite in `owner.language`.";
        assert_eq!(
            settings().named_in(stray).unwrap(),
            "A stray ` here.\n\nWrite in `owner.language` (Chinese)."
        );
    }

    // The parts are put together with their places filled and their settings named, but in a file of the project,
    // which is given as written; a place nothing fills and a setting with no value are each said with the file.
    #[test]
    fn the_prompt_fills_the_places_and_names_the_settings_but_in_the_projects_files() {
        let part = |of, source: &str, pieces| Part {
            of,
            name: source.to_string(),
            source: source.to_string(),
            pieces,
            texts: Vec::new(),
        };
        let parts = [
            part(
                Of::Project,
                "AGENTS.md",
                written("# `AGENTS.md`\n\nIn `owner.language`."),
            ),
            part(Of::Project, "absent.md", Vec::new()),
            part(Of::Words, "w.md", with_slots("Here. {your_line} In `owner.language`.")),
        ];
        let fill = |name: &str| (name == "your_line").then(|| "You commit.".to_string());
        assert_eq!(
            prompt(&parts, &settings(), fill).unwrap(),
            "# `AGENTS.md`\n\nIn `owner.language`.\n\nHere. You commit. In `owner.language` (Chinese)."
        );
        let wrong = [part(
            Of::Rules,
            "r.md",
            with_slots("{other} `github.checks` {other} `github.checks`"),
        )];
        assert_eq!(
            prompt(&wrong, &settings(), fill).unwrap_err(),
            [
                "r.md: the engine fills no place `{other}`",
                "r.md: names the setting `github.checks`, which has no value"
            ]
        );
    }

    // The start check says what is wrong with each text against the file that holds it, each once: a place the engine
    // does not fill, where the text's places are filled, and a setting named that has no value, but in what heads a file
    // of the project.
    #[test]
    fn the_check_says_each_fault_against_the_file_that_holds_its_text() {
        let said = |source: &str, text: &str, places: bool| Said {
            source: source.to_string(),
            text: text.to_string(),
            places,
        };
        let part = |of, texts| Part {
            of,
            name: String::new(),
            source: "part.toml".to_string(),
            pieces: Vec::new(),
            texts,
        };
        let parts = [
            part(
                Of::Project,
                vec![said("session.toml", "# `AGENTS.md` {other} `github.checks`", true)],
            ),
            part(
                Of::Returns,
                vec![
                    said("return.toml", "{your_line} {store} `owner.language`", true),
                    said("fields/x.toml", " `github.checks` {other}", true),
                    said("tools/y.toml", " `github.checks` `github.checks`", true),
                ],
            ),
            part(Of::Rules, vec![said("rules/r.md", "A {brace} as written.", false)]),
        ];
        let fills = |name: &str| ["your_line", "store"].contains(&name);
        assert_eq!(
            check(&parts, &settings(), fills),
            [
                "session.toml: the engine fills no place `{other}`",
                "fields/x.toml: the engine fills no place `{other}`",
                "fields/x.toml: names the setting `github.checks`, which has no value",
                "tools/y.toml: names the setting `github.checks`, which has no value",
            ]
        );
    }
    const LEFT: &str = "[{lines} lines, {bytes} bytes left out]";

    /// The lines and the bytes a cut text left out, as its marker says them.
    fn said_left_with_lines(cut: &str) -> (usize, usize) {
        let marker = cut
            .lines()
            .find(|l| l.starts_with('[') && l.ends_with(" bytes left out]"))
            .expect("a marker");
        let (lines, bytes) = marker
            .trim_start_matches('[')
            .trim_end_matches(" bytes left out]")
            .split_once(" lines, ")
            .expect("lines and bytes");
        (lines.parse().expect("a number"), bytes.parse().expect("a number"))
    }

    /// The bytes a cut text left out, as its marker says them.
    fn said_left(cut: &str) -> usize {
        said_left_with_lines(cut).1
    }

    #[test]
    fn a_text_that_fits_is_given_as_it_is() {
        let text = "a\n\nb  \n";
        assert_eq!(within(text, text.len(), LEFT), text);
        assert_eq!(within("", 0, LEFT), "");
    }

    #[test]
    fn a_text_too_long_keeps_its_first_lines_and_its_end_in_the_bytes_given_and_says_how_many_it_left_out() {
        let text: String = (0..1000).map(|n| format!("line {n:04}\n")).collect();
        let text = text.trim_end_matches('\n');
        let cut = within(text, 400, LEFT);
        assert!(cut.len() <= 400, "{}", cut.len());
        assert!(cut.starts_with("line 0000\n") && cut.ends_with("line 0999"), "{cut}");
        // What stands before and after the marker, with what it says was left out, is the whole text.
        let (head, rest) = cut.split_once("\n[").expect("a marker");
        let tail = rest.split_once("]\n").expect("the marker ends").1;
        assert_eq!(head.len() + said_left(&cut) + tail.len(), text.len(), "{cut}");
        // The lines it says it left out are those between what is kept: each of the 1000 lines is kept or left out.
        let (kept, left) = (
            head.lines().count() + tail.lines().count(),
            said_left_with_lines(&cut).0,
        );
        assert_eq!(kept + left, 1000, "{cut}");
        // A marker is on a line of its own, and only whole lines are kept where a line fits.
        assert!(
            head.lines().all(|l| l.len() == 9) && tail.lines().all(|l| l.len() == 9),
            "{cut}"
        );
    }

    #[test]
    fn a_line_longer_than_the_bytes_given_keeps_its_beginning_and_its_end_at_characters() {
        let line = "é".repeat(5000);
        let cut = within(&line, 301, LEFT);
        assert!(cut.len() <= 301, "{}", cut.len());
        let (head, rest) = cut.split_once("\n[").expect("a marker");
        let tail = rest.split_once("]\n").expect("the marker ends").1;
        assert!(
            head.starts_with('é') && tail.ends_with('é') && !head.is_empty() && !tail.is_empty(),
            "{cut}"
        );
        assert_eq!(head.len() + said_left(&cut) + tail.len(), line.len());
        // The one line is kept in part, so no line is left out whole.
        assert_eq!(said_left_with_lines(&cut).0, 0, "{cut}");
    }

    #[test]
    fn a_text_one_byte_over_is_cut_and_one_at_the_bytes_is_not() {
        let text = "x".repeat(1000);
        assert_eq!(within(&text, 1000, LEFT), text);
        let cut = within(&text, 999, LEFT);
        assert!(cut.len() <= 999 && cut.contains(" bytes left out]"), "{cut}");
    }
}
