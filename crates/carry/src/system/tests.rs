//! The system prompt of the lines of the engineer's flow as the repository defines it (`flow/engineer`), made from the
//! files beside it, with the sample's settings.

use std::collections::{BTreeMap, BTreeSet};

use flow::{CellSpec, Compiled, Has};

use super::*;
use crate::permissions::{Permissions, Told as _};

/// The directory that holds the repository's flows.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow")
}

fn beside() -> Agents {
    repo_flows::beside()
}

/// The repository's own declaration, `wf-agents.toml` at its root, read as the engine reads a project's.
fn declaration() -> Declaration {
    let text = std::fs::read_to_string(root().join("../wf-agents.toml")).expect("the declaration is read");
    Declaration::read(&text, flow::agents::DECLARATION, &beside()).expect("the repository's declaration is one")
}

/// Every fault the texts have, the flow's and the project's together.
fn said(settings: &Settings, beside: &Agents, declaration: &Declaration, flow: &Compiled) -> Vec<String> {
    let found = faults(settings, beside, declaration, flow);
    [found.of_flow, found.of_project].concat()
}

/// The engineer's flow, compiled against what the engine has for it.
fn engineer() -> Compiled {
    compiled(&flow::read(&root().join("engineer")).expect("the engineer's flow is read"))
}

/// The engineer's flow with its line `engineer` taking the project's principles whole, compiled as [`engineer`] is.
fn engineer_taking_principles() -> Compiled {
    let mut source = flow::read(&root().join("engineer")).expect("the engineer's flow is read");
    let line = (source.files.get_mut("lines/engineer.toml")).expect("the line engineer has its file");
    line.push_str("\nentry_kinds = [\"principle\"]\n");
    compiled(&source)
}

/// A flow compiled against what the engine has for the engineer's flow.
fn compiled(source: &flow::Source) -> Compiled {
    let names = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<BTreeSet<_>>();
    let has = Has {
        sources: names(&[
            "completion_hold",
            "reach_declaration",
            "answer",
            "asked",
            "dependencies",
            "handed_in",
            "main",
            "start",
            "running",
            "head",
            "test_times",
            "expected_files",
            "protected_reasons",
            "ahead",
            "precheck",
            "lot",
            "merge_mode",
            "merge_first",
            "fork_runs",
            "test_runs",
            "tree",
            "conversation",
            "words",
        ]),
        acts: names(&[
            "start",
            "check",
            "mergeable",
            "enter",
            "reach",
            "ahead",
            "precheck",
            "landable",
            "merge",
            "deliver",
            "prepare_completion",
            "check_completion",
            "complete_unchanged",
        ]),
        tools: names(&["fork", "item_text", "query", "run_tests", "version", "conversation"]),
        ..Default::default()
    };
    flow::compile(source, &has).expect("the flow compiles")
}

/// The sample's settings on GitHub with a fast CI, whose checks by name the words of `run_tests` name.
fn settings() -> Settings {
    let programs =
        program::Registry::new(vec![std::sync::Arc::new(claude::Claude)], claude::NAME).expect("one program");
    let mut settings = Settings::read(include_str!("../../install.sample.toml"), &programs).expect("the sample reads");
    let github = "repository = \"owner/name\"\n";
    settings.projects.get_mut("example").unwrap().github = Some(toml::from_str(github).unwrap());
    settings
}

/// The project's files, by their paths in its declaration.
fn project(path: &str) -> std::io::Result<String> {
    match path {
        "AGENTS.md" => Ok("# Working here\n\nThe guide.\n".to_string()),
        "design/constitution.md" => Ok("# The constitution\n\nArticle 1.\n".to_string()),
        _ => Err(std::io::Error::from(std::io::ErrorKind::NotFound)),
    }
}

/// The files under a directory of the project: none, as for a project whose design tree has no such directory.
fn nothing_under(_: &str) -> Result<Vec<String>, String> {
    Ok(Vec::new())
}

/// The lines of the flow's agent cells, each once, in the order of their first cell.
fn lines(flow: &Compiled) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for line in flow.cells.iter().filter_map(|c| c.line.clone()) {
        if !lines.contains(&line) {
            lines.push(line);
        }
    }
    lines
}

/// The first agent cell of the line.
fn cell<'a>(flow: &'a Compiled, line: &str) -> &'a CellSpec {
    (flow.cells.iter())
        .find(|c| c.line.as_deref() == Some(line))
        .expect("a cell of the line")
}

fn of(line: &str) -> String {
    let (settings, beside, declaration, flow) = (settings(), beside(), declaration(), engineer());
    let cell = cell(&flow, line);
    let protected = &declaration.protected;
    let tests = cell.tests_only.then(|| crate::tests_only::paths(&declaration));
    let permissions = Permissions::of(
        cell.reads_only,
        &[],
        std::path::Path::new("/x/W"),
        std::path::Path::new("/x/T"),
        &[],
    );
    let your_line = permissions.told(
        &beside.your_line,
        cell.follows_main,
        protected,
        tests,
        declaration.expected(),
    );
    let filling = filling(&settings, &beside, &declaration);
    of_line(
        &beside,
        &declaration,
        &filling,
        &flow,
        cell,
        &your_line,
        project,
        nothing_under,
    )
    .expect("it is made")
}

// The system prompt holds, in the order `session.toml` names them, the project's files each headed by its path, the
// line's own sets of rules, the engine's words with what the line may do filled in, and how a cell returns; each
// setting they name, but in the project's files, with its value from the settings or from its declaration.
#[test]
fn a_lines_system_prompt_holds_its_parts_in_their_order_with_the_settings_they_name() {
    let engineer = of("engineer");
    let at = |text: &str| {
        engineer
            .find(text)
            .unwrap_or_else(|| panic!("{text}:\n{}", test_support::cut(&engineer, 2_000)))
    };
    let order = [
        "# `AGENTS.md`\n\n# Working here\n\nThe guide.",
        "# `design/constitution.md`\n\n# The constitution",
        "# The design tree\n\nRead these rules as an engineer",
        "# How every agent works\n\n- Check each fact when you write it",
        "# How an engineer works",
        "# How you work here",
        "## How you return",
    ];
    let places: Vec<usize> = order.iter().map(|text| at(text)).collect();
    assert!(places.windows(2).all(|w| w[0] < w[1]), "{engineer}");
    assert!(engineer.starts_with(order[0]), "{engineer}");
    assert!(
        engineer.contains(
            "You work in the current directory. It is the worktree of the work's own branch: never switch to another \
             branch. Where your task allows changes, make them there and commit them there. The project's expected \
             values are `crates/carry/tests/fixtures/` and `crates/flow/tests/project/`. The project protects \
             `AGENTS.md`, "
        ),
        "{engineer}"
    );
    assert!(
        engineer.contains(
            "`.github/workflows/`, `.github/actions/`, `wf-agents.toml` and `db/schema.sql`: change what is there \
             only where the work needs it. Of a change to `AGENTS.md`, say also which of its words an agent is sent and \
             in which cells, "
        ),
        "{engineer}"
    );
    assert!(
        engineer.contains(
            " Of a change to `design/principles/`, say also what shows that the rule must change. Of a change to \
             `flow/`, say also "
        ),
        "{engineer}"
    );
    assert!(
        engineer.contains("and how the new words were tried.\n"),
        "what the project has a work say stands last: {engineer}"
    );
    assert!(
        engineer.contains("\n- `protected_changes`: for each file the project protects"),
        "{engineer}"
    );
    assert!(
        engineer.contains("\n- `expected_changes`: for each file of the project's expected values"),
        "{engineer}"
    );
    for named in [
        "`agents.subagents.most` (3)",
        "`project.research` (research/)",
        "`owner.language` (Chinese)",
        "Name checks among `lint`, `rust-workspace-lint`, `all-rust-tests`, `all-page-tests`, `oldest-git`, `flow-texts`;",
    ] {
        assert!(engineer.contains(named), "{named}:\n{engineer}");
    }
    assert!(
        !engineer.contains("{your_line}") && !engineer.contains("{store}"),
        "{engineer}"
    );
    let reviewer = of("code_reviewer");
    assert!(
        reviewer.contains(
            "You work in the current directory. It is the worktree of the work's own branch: never switch to another \
             branch. Read only. List branches with `git for-each-ref refs/heads`. The project protects `AGENTS.md`, "
        ),
        "{reviewer}"
    );
    assert!(
        !reviewer.contains("make them there and commit them there"),
        "{reviewer}"
    );
}

// The words of `run_tests` name how tests are named by the setting `project.test_names`, whose value is one short phrase
// that the engine's way of giving a setting's value beside its name, in brackets, can hold; the sentence is said as the
// words write it, whatever the lines break.
#[test]
fn the_words_of_run_tests_name_the_projects_naming_of_tests_with_one_short_phrase_beside_it() {
    let value = declaration().project["test_names"].clone();
    assert!(
        value.len() <= 250 && !value.contains('\n') && !value.contains(". "),
        "{value}"
    );
    let said = "Name each test exactly as its JUnit result names it; this project's naming is `project.test_names` (a \
                Rust test as nextest names it, such as `tests::a_row`, with no test binary; a page test as vitest \
                lists it, its describes and its title joined by ` > `; a binary, module, file or describe alone names \
                none; no Python test can be named). Name checks among `lint`, `rust-workspace-lint`, `all-rust-tests`, `all-page-tests`, `oldest-git`, `flow-texts`;";
    for line in lines(&engineer()) {
        let prompt = of(&line);
        let flat = prompt.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(flat.contains(said), "{line}:\n{prompt}");
    }
}

// What a block marked "hand it in every time" is, is told with the cell's own blocks, to a cell that has such a block,
// and to no other: no line's system prompt says it, which every cell of the line would read; a text may point to a
// question as `{{name}}`, which every cell of every line is told how to read.
#[test]
fn no_system_prompt_tells_what_a_marked_block_is_and_every_one_tells_what_a_pointer_to_a_question_is() {
    let flow = engineer();
    assert!(!lines(&flow).is_empty());
    for line in lines(&flow) {
        let prompt = of(&line);
        assert!(!prompt.contains("hand it in every time"), "{line}:\n{prompt}");
        assert!(
            prompt.contains("A text may point to a question as `{{name}}`: it is the question of that name"),
            "{line}:\n{prompt}"
        );
    }
}

// The tester's line changes only the project's tests, as its file says: its system prompt tells it so, with the paths
// its declaration names for them, and the paths of its expected values and those the project protects after them.
#[test]
fn the_testers_system_prompt_says_it_changes_only_the_projects_tests() {
    let tester = of("tester");
    let told = "Where your task allows changes, make them there and commit them there. Change only the project's \
                tests, the files that `:(glob)crates/**/tests/**`, ";
    assert!(tester.contains(told), "{tester}");
    assert!(
        tester.contains(
            "`:(glob)flow/**/tests/**` match. If a test must go into another file, say so in what you hand in. \
             The project's expected values are `crates/carry/tests/fixtures/` and `crates/flow/tests/project/`. The \
             project protects `AGENTS.md`, "
        ),
        "{tester}"
    );
    assert!(!of("engineer").contains("Change only the project's tests"));
}

// A line that changes only the project's tests is held to the paths its project's declaration names for them: a
// declaration that names none holds that project, said of the line, and is no fault of the flow's.
#[test]
fn a_line_that_changes_only_the_tests_of_a_project_that_names_none_is_the_projects_fault() {
    let (beside, flow) = (beside(), engineer());
    let fault = "flow engineer: the line tester changes only the project's tests, and wf-agents.toml names none in \
                 [tests] paths";
    for declared in [None, Some(Vec::new())] {
        let mut declaration = declaration();
        match declared {
            None => declaration.tests = None,
            Some(paths) => {
                declaration
                    .tests
                    .as_mut()
                    .expect("the project declares its tests")
                    .paths = paths
            }
        }
        let found = faults(&settings(), &beside, &declaration, &flow);
        assert_eq!(found.of_project, [fault]);
        assert_eq!(found.of_flow, Vec::<String>::new());
    }
}

// What the run of a line that changes only the project's tests changed is, where it began before the heads its rounds
// began on were kept, read from the version of the work's head the records hold: a flow with no block of the work's
// head keeps the engine from starting, said of the line.
#[test]
fn a_line_that_changes_only_the_tests_of_a_flow_with_no_head_is_refused_as_the_engine_starts() {
    let mut flow = engineer();
    assert_eq!(faults(&settings(), &beside(), &declaration(), &flow), Faults::default());
    flow.blocks
        .retain(|_, block| block.writers.outside.as_deref() != Some(crate::head::HEAD));
    let fault = "flow engineer: the line tester changes only the project's tests, and the flow has no block of the \
                 work's head (`head`), from which what its run changed is read";
    let found = faults(&settings(), &beside(), &declaration(), &flow);
    assert_eq!(
        found.of_flow,
        [fault],
        "a flow without a head is the flow's fault, whatever the project"
    );
    assert_eq!(found.of_project, Vec::<String>::new());
}

// The guide is a file of the project like the constitution (design document `data-and-context`, 24; decision
// the-projects-files-as-the-work-has-them): a session begins with the file as the work's worktree has it as the
// session begins, a change the work made to it before then included.
#[test]
fn a_session_begins_with_the_guide_the_worktree_has_as_it_begins() {
    let (settings, beside, declaration, flow) = (settings(), beside(), declaration(), engineer());
    let filling = filling(&settings, &beside, &declaration);
    let dir = tempfile::tempdir().expect("a directory");
    std::fs::create_dir_all(dir.path().join("design")).unwrap();
    for path in ["AGENTS.md", "design/constitution.md"] {
        std::fs::write(dir.path().join(path), project(path).unwrap()).unwrap();
    }
    std::fs::write(dir.path().join("AGENTS.md"), "# Working here\n\nChanged by the work.\n").unwrap();
    let read = |path: &str| read_within(dir.path(), path);
    let began = of_line(
        &beside,
        &declaration,
        &filling,
        &flow,
        cell(&flow, "engineer"),
        "",
        read,
        nothing_under,
    )
    .expect("it is made");
    assert!(
        began.starts_with("# `AGENTS.md`\n\n# Working here\n\nChanged by the work."),
        "{began}"
    );
}

// A session keeps the system prompt and the form it began with, each alike: made and kept where it has none, and the
// kept one given whenever it has one, whatever it was made of became since and however the round begins in it.
#[test]
fn a_session_keeps_the_system_prompt_and_the_form_it_began_with() {
    let dir = tempfile::tempdir().expect("a directory");
    let made = |text: &'static str| move || Ok::<_, String>(text.to_string());
    for what in [Begun::System, Begun::Form] {
        let at = kept_at(dir.path(), Uuid::nil(), what);
        assert_eq!(of_session(&at, made("as it began")).unwrap(), "as it began", "{what:?}");
        assert_eq!(
            of_session(&at, made("changed since")).unwrap(),
            "as it began",
            "{what:?}"
        );
        // Another session, under an id of its own, is made anew.
        let other = kept_at(dir.path(), Uuid::max(), what);
        assert_eq!(of_session(&other, made("another")).unwrap(), "another", "{what:?}");
        assert_eq!(
            of_session(&at, made("changed again")).unwrap(),
            "as it began",
            "{what:?}"
        );
    }
    // Each is kept apart: the form the session began with is not its system prompt.
    let form = kept_at(dir.path(), Uuid::nil(), Begun::Form);
    assert_ne!(form, kept_at(dir.path(), Uuid::nil(), Begun::System));
}

// A session whose first round was cut off before the program began it is begun again under its id, and one the
// program lost is begun anew under it: either way it keeps the prompt it was first given, though the files changed.
#[test]
fn a_session_cut_off_and_begun_again_keeps_its_prompt() {
    let (settings, beside, declaration, flow) = (settings(), beside(), declaration(), engineer());
    let filling = filling(&settings, &beside, &declaration);
    let cell = cell(&flow, "engineer");
    let dir = tempfile::tempdir().expect("a directory");
    let worktree = dir.path().join("worktree");
    std::fs::create_dir_all(worktree.join("design")).unwrap();
    for path in ["AGENTS.md", "design/constitution.md"] {
        std::fs::write(worktree.join(path), project(path).unwrap()).unwrap();
    }
    let make = || {
        let read = |path: &str| read_within(&worktree, path);
        of_line(&beside, &declaration, &filling, &flow, cell, "", read, nothing_under)
    };
    let at = kept_at(&dir.path().join("data"), Uuid::nil(), Begun::System);
    // The first try begins the session, and is cut off before the program runs.
    let began = of_session(&at, make).unwrap();
    // The work changes its guide; the round is tried again, the session begun again under its id, then gone on in.
    std::fs::write(worktree.join("AGENTS.md"), "# Working here\n\nChanged.\n").unwrap();
    assert_eq!(of_session(&at, make).unwrap(), began);
    assert!(!of_session(&at, make).unwrap().contains("Changed."));
}

/// A session of the engineer's line of a work, in a directory of its own: the work's worktree, with the project's
/// files, and the data directory its session's system prompt and form are kept in.
struct Line {
    dir: tempfile::TempDir,
    of: crate::Of,
    flow: Compiled,
}

impl Line {
    fn new() -> Line {
        let dir = tempfile::tempdir().expect("a directory");
        std::fs::create_dir_all(dir.path().join("worktree/design")).unwrap();
        for path in ["AGENTS.md", "design/constitution.md"] {
            std::fs::write(dir.path().join("worktree").join(path), project(path).unwrap()).unwrap();
        }
        let settings = settings();
        let project = settings.projects["example"].clone();
        let of = crate::Of::new(
            &settings,
            project,
            beside(),
            declaration(),
            "refs/heads/main".to_string(),
        );
        Line {
            dir,
            of,
            flow: engineer(),
        }
    }

    fn worktree(&self) -> PathBuf {
        self.dir.path().join("worktree")
    }

    /// Where the session of this id keeps what it began with.
    fn kept(&self, session: Uuid, what: Begun) -> PathBuf {
        kept_at(&self.dir.path().join("data"), session, what)
    }

    /// What a new session of the line begins with now, as a round makes it.
    fn now(&self, what: Begun) -> Result<String, String> {
        let cell = cell(&self.flow, "engineer");
        let permissions = Permissions::of(
            cell.reads_only,
            &[],
            std::path::Path::new("/x/W"),
            std::path::Path::new("/x/T"),
            &[],
        );
        self.of
            .begins_with(&self.flow, cell, &permissions, &self.worktree(), what)
    }

    /// The session of this id begins, as its first round begins it: what it begins with is made and kept.
    fn begin(&self, session: Uuid) {
        for what in [Begun::System, Begun::Form] {
            of_session(&self.kept(session, what), || self.now(what)).expect("it is made");
        }
    }

    /// Whether the session of this id would be given otherwise than a new one would begin with now.
    fn changed(&self, session: Uuid) -> bool {
        changed(&self.dir.path().join("data"), session, |what| self.now(what))
    }
}

// A round of a line begins its session with what its line says of the current directory: to a line whose work has a
// branch of its own, the worktree of that branch, then what the line may do there and the paths the project protects;
// to a line that follows main, main's latest commit on no branch, and, as it only reads main and judges no change, not
// the paths the project protects. Fails where the round's system prompt is made without the line's `follows_main`. The
// session is the line's, so what the line says decides it, whatever the cell's spec repeats of it.
#[test]
fn a_session_of_a_line_that_follows_main_is_told_the_directory_holds_main_and_not_the_protected_paths() {
    let line = Line::new();
    let directory = |flow: &Compiled, cell: &CellSpec| {
        let permissions = Permissions::of(
            cell.reads_only,
            &[],
            std::path::Path::new("/x/W"),
            std::path::Path::new("/x/T"),
            &[],
        );
        let made = line
            .of
            .begins_with(flow, cell, &permissions, &line.worktree(), Begun::System);
        let prompt = made.expect("it is made");
        let said = prompt
            .lines()
            .find(|l| l.starts_with("You work in the current directory."));
        said.expect("the prompt says where the agent works").to_string()
    };
    let reviewer = cell(&line.flow, "code_reviewer");
    assert!(reviewer.reads_only && !reviewer.follows_main);
    let branch = directory(&line.flow, reviewer);
    assert!(
        branch.starts_with(
            "You work in the current directory. It is the worktree of the work's own branch: never switch to another \
             branch. Read only. List branches with `git for-each-ref refs/heads`. The project protects `AGENTS.md`, "
        ),
        "{branch}"
    );
    let mut following = line.flow.clone();
    let reviewers = reviewer.line.as_deref().expect("the reviewer is on a line");
    following
        .lines
        .get_mut(reviewers)
        .expect("the line is the flow's")
        .follows_main = true;
    let follows = CellSpec {
        follows_main: true,
        ..reviewer.clone()
    };
    assert_eq!(
        directory(&following, &follows),
        "You work in the current directory. It holds the head of main as the engine knew it when it sent the message \
         that began what you are working on now, and is on no branch. Read only. List branches with \
         `git for-each-ref refs/heads`."
    );
}

// A session is given otherwise than a new one would begin with now where the system prompt or the form it began with,
// either alone, is not what is made now, byte for byte, as a change of the project's files in the worktree makes it;
// it is not where each is, as for a session just begun from the same worktree and flow, which two makings give alike;
// and one that began with neither kept, as one whose first round has not begun, is given nothing else. Runs on
// temporary files in milliseconds; only this test makes the check of real prompts and forms, whose bytes must not
// differ from one making to the next, or every round of a line would begin a new session.
#[test]
fn a_session_is_given_otherwise_than_a_new_one_would_be_where_what_it_began_with_differs_from_what_is_made_now() {
    let line = Line::new();
    let session = Uuid::nil();
    assert!(!line.changed(session), "a session that has not begun");
    line.begin(session);
    for what in [Begun::System, Begun::Form] {
        let (once, again) = (line.now(what), line.now(what));
        assert_eq!(once, again, "{what:?} is made alike twice");
    }
    assert!(!line.changed(session), "a session just begun");
    for what in [Begun::System, Begun::Form] {
        let began = std::fs::read_to_string(line.kept(session, what)).unwrap();
        std::fs::write(
            line.kept(session, what),
            format!("{began}\nAs an earlier flow made it."),
        )
        .unwrap();
        assert!(line.changed(session), "the kept {what:?} differs alone");
        std::fs::write(line.kept(session, what), &began).unwrap();
        assert!(!line.changed(session), "the kept {what:?} is what is made now again");
    }
    // A session that keeps only its system prompt, its form made as it is given, is compared by that alone.
    std::fs::remove_file(line.kept(session, Begun::Form)).unwrap();
    assert!(!line.changed(session));
    std::fs::write(
        line.worktree().join("AGENTS.md"),
        "# Working here\n\nChanged by the work.\n",
    )
    .unwrap();
    assert!(line.changed(session), "the work changed its guide");
    // A new session, begun after the change, begins with what a new one does.
    line.begin(Uuid::max());
    assert!(!line.changed(Uuid::max()));
}

// A session whose kept system prompt or form can be read, where a new one cannot be made now, as for a file of the
// project the worktree has lost, is given otherwise than a new one: its line begins a new session, whose first round
// fails to make it and says why. That new session keeps nothing, so it is given nothing else, and its line begins no
// other for it. A kept one that cannot be read is no reason for one: the round that reads it fails, saying why. Runs on
// temporary files in milliseconds; only this test holds the check to what a round does with each fault.
#[test]
fn a_session_whose_new_prompt_cannot_be_made_is_given_otherwise_and_one_whose_kept_prompt_cannot_be_read_is_not() {
    let line = Line::new();
    let (session, renewed) = (Uuid::nil(), Uuid::max());
    line.begin(session);
    std::fs::remove_file(line.worktree().join("design/constitution.md")).unwrap();
    assert!(line.now(Begun::System).is_err(), "no system prompt can be made");
    assert!(line.changed(session));
    assert!(!line.changed(renewed), "the new session keeps nothing");
    // What its first round finds: no system prompt is made, and nothing is kept for it.
    assert!(of_session(&line.kept(renewed, Begun::System), || line.now(Begun::System)).is_err());
    assert!(!line.changed(renewed));
    // The first session's kept system prompt cannot be read, here a directory in its place: though no new one can be
    // made, its line begins no new session for it.
    std::fs::remove_file(line.kept(session, Begun::System)).unwrap();
    std::fs::create_dir_all(line.kept(session, Begun::System)).unwrap();
    assert!(!line.changed(session));
}

// A line that takes the project's principles whole is given each Markdown file under the principles' directory of the
// project's tree as the work's worktree has it, under its path, in the byte order of the paths, after the constitution
// and before the tree's rules, read from the directory with no program started. A symbolic link among them makes no
// system prompt, and is said with its path, as a link that is a file of the project is.
#[test]
fn a_line_that_takes_the_principles_is_given_them_from_the_worktree_and_a_link_among_them_is_refused() {
    let (settings, beside, declaration) = (settings(), beside(), declaration());
    let flow = engineer_taking_principles();
    let filling = filling(&settings, &beside, &declaration);
    let dir = tempfile::tempdir().expect("a directory");
    let worktree = dir.path();
    std::fs::create_dir_all(worktree.join("design/principles/frontend")).unwrap();
    for path in ["AGENTS.md", "design/constitution.md"] {
        std::fs::write(worktree.join(path), project(path).unwrap()).unwrap();
    }
    for (path, text) in [
        ("design/principles/frontend/look.md", "# The look\n"),
        ("design/principles/frontend.md", "# The page\n"),
        ("design/principles/common.md", "# Common\n"),
        ("design/principles/notes.txt", "Not an entry.\n"),
    ] {
        std::fs::write(worktree.join(path), text).unwrap();
    }
    let cell = cell(&flow, "engineer");
    let made = || {
        let read = |path: &str| read_within(worktree, path);
        let under = |path: &str| files_within(worktree, path);
        of_line(&beside, &declaration, &filling, &flow, cell, "", read, under)
    };
    let told = made().expect("it is made");
    let at = |text: &str| (told.find(text)).unwrap_or_else(|| panic!("{text}:\n{}", test_support::cut(&told, 2_000)));
    let order = [
        "# `design/constitution.md`",
        "# `design/principles/common.md`\n\n# Common\n\n# `design/principles/frontend.md`\n\n# The page\n\n\
         # `design/principles/frontend/look.md`\n\n# The look",
        "# The design tree",
    ];
    let places: Vec<usize> = order.iter().map(|text| at(text)).collect();
    assert!(places.windows(2).all(|pair| pair[0] < pair[1]), "{places:?}");
    assert!(!told.contains("Not an entry."), "only the Markdown files hold entries");
    std::os::unix::fs::symlink(worktree.join("AGENTS.md"), worktree.join("design/principles/linked.md")).unwrap();
    let why = made().expect_err("a link is refused");
    assert!(
        why.contains("design/principles/linked.md is a symbolic link, which no file of the project is read through"),
        "{why}"
    );
}

// A project's file that is not in the worktree makes no system prompt: it is said, with its path.
#[test]
fn a_projects_file_the_worktree_lacks_is_said() {
    let (beside, declaration, flow) = (beside(), declaration(), engineer());
    let lacking = |path: &str| match path {
        "design/constitution.md" => Err(std::io::Error::from(std::io::ErrorKind::NotFound)),
        _ => project(path),
    };
    let cell = cell(&flow, "engineer");
    let filling = filling(&settings(), &beside, &declaration);
    let why =
        of_line(&beside, &declaration, &filling, &flow, cell, "", lacking, nothing_under).expect_err("no constitution");
    assert!(
        why.starts_with("design/constitution.md cannot be read in the work's worktree"),
        "{why}"
    );
}

// No file of the project is read through a symbolic link in the worktree: neither a link that is the file, nor one that
// is a directory above it; nor a path that leaves the worktree.
#[test]
fn a_projects_file_is_never_read_through_a_link() {
    let dir = tempfile::tempdir().expect("a directory");
    let (worktree, elsewhere) = (dir.path().join("worktree"), dir.path().join("elsewhere"));
    std::fs::create_dir_all(worktree.join("design")).unwrap();
    std::fs::create_dir_all(&elsewhere).unwrap();
    std::fs::write(elsewhere.join("README.md"), "Rules from elsewhere.\n").unwrap();
    std::fs::write(worktree.join("design/constitution.md"), "Article 1.\n").unwrap();
    assert_eq!(
        read_within(&worktree, "design/constitution.md").unwrap(),
        "Article 1.\n"
    );
    std::os::unix::fs::symlink(elsewhere.join("README.md"), worktree.join("AGENTS.md")).unwrap();
    let file = read_within(&worktree, "AGENTS.md").expect_err("a linked file");
    assert!(file.to_string().contains("AGENTS.md is a symbolic link"), "{file}");
    std::os::unix::fs::symlink(&elsewhere, worktree.join("tree")).unwrap();
    let above = read_within(&worktree, "tree/README.md").expect_err("a linked directory");
    assert!(above.to_string().starts_with("tree is a symbolic link"), "{above}");
    let out = read_within(&worktree, "../elsewhere/README.md").expect_err("out of the worktree");
    assert!(out.to_string().contains("no path within the repository"), "{out}");
}

// Every fault of every text the flow's agents are sent is said as the engine starts, all at once, each against the
// file or the thing of the flow that holds the text; none where every setting has a value. A setting of the project's
// that its declaration gives no value is the project's fault, and holds that project alone.
#[test]
fn every_text_sent_naming_a_setting_with_no_value_is_said_as_the_engine_starts() {
    let (mut beside, mut declaration, flow) = (beside(), declaration(), engineer());
    assert_eq!(faults(&settings(), &beside, &declaration, &flow), Faults::default());
    // A setting the rules and two tasks name has no value.
    declaration.project.remove("research");
    beside.installation.names.push("project.research".to_string());
    let lines = lines(&flow);
    assert_eq!(
        lines,
        [
            "engineer",
            "deep_researcher",
            "plan_reviewer",
            "code_reviewer",
            "tester"
        ]
    );
    let mut expected = Vec::new();
    for line in &lines {
        let line = format!("flow engineer: the system prompt of the line {line}");
        expected.push(format!(
            "{line}: flow/agents/rules/engineering.md: names the setting `project.research`, which has no value"
        ));
    }
    for cell in ["R1", "D1"] {
        expected.push(format!(
            "flow engineer: cell {cell}, its task: names the setting `project.research`, which has no value"
        ));
    }
    let found = faults(&settings(), &beside, &declaration, &flow);
    assert_eq!(found.of_project, expected);
    assert_eq!(found.of_flow, Vec::<String>::new(), "no fault of the flow's");
}

// The checks an agent may name to `run_tests` are said as the project declares its fast workflow: the checks it runs by
// name, or that it runs none by name; with none declared, that nothing is run alone. No way of declaring it keeps the
// engine from starting.
#[test]
fn the_checks_an_agent_may_name_are_said_as_the_project_declares_its_fast_workflow() {
    let (beside, flow, whole) = (beside(), engineer(), declaration());
    let ways = &beside.tools["run_tests"].places["named_checks"];
    let told = |declaration: &Declaration| {
        assert_eq!(faults(&settings(), &beside, declaration, &flow), Faults::default());
        let cell = cell(&flow, "engineer");
        let filling = filling(&settings(), &beside, declaration);
        of_line(&beside, declaration, &filling, &flow, cell, "", project, nothing_under).expect("it is made")
    };
    let declared = |checks: &[&str]| {
        let mut declared = whole.clone();
        let ci = declared.ci.as_mut().expect("the project declares its workflows");
        ci.fast.checks = checks.iter().map(|c| c.to_string()).collect();
        declared
    };
    let fast = told(&whole);
    assert!(
        fast.contains("Name checks among `lint`, `rust-workspace-lint`, `all-rust-tests`, `all-page-tests`, `oldest-git`, `flow-texts`;"),
        "{fast}"
    );
    assert!(told(&declared(&["lint", "page"])).contains("Name checks among `lint`, `page`;"));
    assert!(told(&declared(&[])).contains(&format!("Name checks among {};", ways["none_named"])));
    // A project that declares no workflows, on GitHub or on the local repository alike.
    let mut no_fast = whole.clone();
    no_fast.ci = None;
    let nothing = told(&no_fast);
    assert!(
        nothing.contains(&format!("Name checks among {};", ways["whole"])),
        "{nothing}"
    );
    assert!(!nothing.contains("{named_checks}"), "{nothing}");
    let mut local = settings();
    local.projects.get_mut("example").unwrap().github = None;
    assert_eq!(faults(&local, &beside, &whole, &flow), Faults::default());
}

// What `run_tests` says of measurements is said only where the project declares some, and names each: what it measures,
// its workflow and machine, the inputs an agent may set where it may set any, and each metric with its unit; a project
// that declares none is told nothing of them. Milliseconds alone, as the test above it.
#[test]
fn run_tests_is_told_of_measurements_only_where_the_project_declares_them_and_names_each() {
    let (beside, flow, whole) = (beside(), engineer(), declaration());
    let told = |declaration: &Declaration| {
        let cell = cell(&flow, "engineer");
        let filling = filling(&settings(), &beside, declaration);
        of_line(&beside, declaration, &filling, &flow, cell, "", project, nothing_under).expect("it is made")
    };
    let mut none = whole.clone();
    none.ci
        .as_mut()
        .expect("the project declares its workflows")
        .measure
        .clear();
    assert_eq!(faults(&settings(), &beside, &none, &flow), Faults::default());
    let silent = told(&none);
    assert!(
        !silent.contains("to run measurements this project declares"),
        "{silent}"
    );
    assert!(!silent.contains("{measure}"), "{silent}");
    let measurement = |open: &[&str]| flow::agents::Measurement {
        about: "the commit against where its change began".to_string(),
        workflow: "bench.yml".to_string(),
        runners: vec!["14900k".to_string()],
        too_long: "1h".to_string(),
        slice_rounds: None,
        sides: vec!["base".to_string(), "twin".to_string(), "head".to_string()],
        reference: "base".to_string(),
        twin: "twin".to_string(),
        resolution: BTreeMap::from([("rps".to_string(), flow::agents::Resolution(0.02))]),
        inputs: BTreeMap::from([("call".to_string(), "{call}".to_string())]),
        open: open.iter().map(|input| input.to_string()).collect(),
        artifact: "measurement".to_string(),
        file: "bench.csv".to_string(),
        metrics: BTreeMap::from([
            ("p99_ms".to_string(), "ms".to_string()),
            ("rps".to_string(), "requests/s".to_string()),
        ]),
        cores: None,
    };
    let mut measuring = none.clone();
    let declared = &mut measuring
        .ci
        .as_mut()
        .expect("the project declares its workflows")
        .measure;
    declared.insert("compare".to_string(), measurement(&["tests", "passes"]));
    declared.insert("startup".to_string(), measurement(&[]));
    assert_eq!(faults(&settings(), &beside, &measuring, &flow), Faults::default());
    let said = told(&measuring);
    assert!(
        said.contains("Add `\"measure\": [{\"name\": \"...\", \"inputs\": {...}}]`"),
        "{said}"
    );
    assert!(
        said.contains(
            "`compare`, the commit against where its change began (bench.yml on 14900k; you may set `tests`, `passes`; \
             metrics `p99_ms` in ms, `rps` in requests/s); `startup`, the commit against where its change began \
             (bench.yml on 14900k; metrics `p99_ms` in ms, `rps` in requests/s)."
        ),
        "{said}"
    );
    assert!(
        !said.contains("{measure}") && !said.contains("{measurements}"),
        "{said}"
    );
}

// A place the engine does not fill, in the heading a file of the project stands under or in the engine's words, and a
// set of rules or a tool nothing beside the flows defines, are said as the engine starts, every one of them.
#[test]
fn every_place_rule_set_and_tool_that_cannot_be_made_is_said_at_once() {
    let (mut beside, declaration, flow) = (beside(), declaration(), engineer());
    beside.session.heading = "# `{path}` {where}\n\n{text}".to_string();
    beside.rules.remove("engineering");
    beside.tools.remove("run_tests");
    let words = beside.words.values_mut().next().expect("the engine's words");
    words.push_str("\n{unknown}\n");
    let faults = said(&settings(), &beside, &declaration, &flow);
    let engineer: Vec<&String> = (faults.iter())
        .filter(|f| f.starts_with("flow engineer: the system prompt of the line engineer: "))
        .collect();
    let said: Vec<&str> = (engineer.iter())
        .map(|f| f.trim_start_matches("flow engineer: the system prompt of the line engineer: "))
        .collect();
    assert_eq!(
        said,
        [
            "agents/rules/rules.toml has no set `engineering`, which a line takes",
            "the flow names the tool `run_tests`, which agents/tools/ does not have",
            "flow/agents/session.toml: the engine fills no place `{where}`",
            "flow/agents/how_you_work_here.md: the engine fills no place `{unknown}`",
        ]
    );
    // Every line is said, not only the first.
    assert!(faults.iter().any(|f| f.contains("of the line tester: ")), "{faults:?}");
}

// A project is held where main, as the host last gave it, lacks a file every system prompt holds, holds it through a
// symbolic link, or where a file is not named within the repository; each said with its name in the declaration,
// `wf-agents.toml`.
#[test]
fn a_project_file_main_lacks_or_links_is_said() {
    let repo = crate::git::tests::Repo::new("true");
    let project = repo.project.clone();
    let (beside, mut declaration) = (beside(), declaration());
    let missing = project_files(&project, &beside, &declaration);
    assert_eq!(missing.len(), 2, "{missing:?}");
    assert_eq!(
        missing[0],
        "wf-agents.toml: the file guide, AGENTS.md, is not on main, refs/heads/main, where works branch from"
    );
    let dir = &project.repo;
    std::fs::create_dir_all(dir.join("design")).unwrap();
    crate::git::tests::commit(dir, "AGENTS.md", "The guide.\n");
    assert_eq!(
        project_files(&project, &beside, &declaration),
        [
            "wf-agents.toml: the file constitution, design/constitution.md, is not on main, refs/heads/main, where \
             works branch from"
        ]
    );
    // A file in the checkout that main does not hold is missing all the same.
    std::fs::write(dir.join("design/constitution.md"), "Not committed.\n").unwrap();
    assert_eq!(project_files(&project, &beside, &declaration).len(), 1);
    // A link on main, the file itself or a directory above it, is refused.
    std::fs::remove_file(dir.join("design/constitution.md")).unwrap();
    std::os::unix::fs::symlink("../AGENTS.md", dir.join("design/constitution.md")).unwrap();
    crate::git::tests::run(dir, &["add", "design/constitution.md"]);
    crate::git::tests::run(dir, &["commit", "-q", "-m", "Link the constitution"]);
    assert_eq!(
        project_files(&project, &beside, &declaration),
        [
            "wf-agents.toml: the file constitution, design/constitution.md: design/constitution.md is a symbolic link \
             on main, refs/heads/main, which no file of the project is read through"
        ]
    );
    std::fs::create_dir_all(dir.join("real")).unwrap();
    crate::git::tests::commit(dir, "real/rules.md", "The rules.\n");
    std::os::unix::fs::symlink("real", dir.join("linked")).unwrap();
    crate::git::tests::run(dir, &["add", "linked"]);
    crate::git::tests::run(dir, &["commit", "-q", "-m", "Link a directory"]);
    declaration.files.get_mut("constitution").unwrap().path = "linked/rules.md".to_string();
    assert_eq!(
        project_files(&project, &beside, &declaration),
        [
            "wf-agents.toml: the file constitution, linked/rules.md: linked is a symbolic link on main, \
             refs/heads/main, which no file of the project is read through"
        ]
    );
    // A file not named within the repository is refused before main is looked at.
    declaration.files.get_mut("constitution").unwrap().path = "../outside.md".to_string();
    assert_eq!(
        project_files(&project, &beside, &declaration),
        ["wf-agents.toml: the file constitution is named by its path within the repository, not \"../outside.md\""]
    );
}

// The files are looked for on main as the host last gave it: on GitHub, the reference main is fetched to, and not the
// local branch; where that reference is not there, that is said.
#[test]
fn the_project_files_are_looked_for_where_works_branch_from() {
    let repo = crate::git::tests::Repo::new("true");
    let mut project = repo.project.clone();
    let (beside, declaration) = (beside(), declaration());
    project.github = settings().projects["example"].github.clone();
    let dir = &project.repo;
    std::fs::create_dir_all(dir.join("design")).unwrap();
    for path in ["AGENTS.md", "design/constitution.md"] {
        crate::git::tests::commit(dir, path, "Some text.\n");
    }
    let remote = project.github.as_ref().unwrap().remote.clone();
    let fetched = format!("refs/remotes/{remote}/main");
    assert_eq!(
        project_files(&project, &beside, &declaration),
        [format!(
            "{fetched}, main's head where works branch from, is not in the project's repository: the files \
             wf-agents.toml names are not looked for there"
        )]
    );
    // Main as GitHub last gave it, before the files were committed on the local branch.
    let first = crate::git::tests::run(dir, &["rev-list", "--max-parents=0", "HEAD"]);
    crate::git::tests::run(dir, &["update-ref", &fetched, &first]);
    assert_eq!(project_files(&project, &beside, &declaration).len(), 2);
    crate::git::tests::run(dir, &["update-ref", &fetched, "HEAD"]);
    assert_eq!(project_files(&project, &beside, &declaration), Vec::<String>::new());
}

// The look at the project's files on main, as the engine reads the projects as it starts: main's head, then each step
// of each file's path, as `crate::git::tests::starts` counts the starts.
#[tokio::test]
async fn the_look_at_the_project_files_on_main_starts_git_this_often() {
    let repo = crate::git::tests::Repo::new("true");
    let project = repo.project.clone();
    let (beside, declaration) = (beside(), declaration());
    std::fs::create_dir_all(project.repo.join("design")).unwrap();
    for path in ["AGENTS.md", "design/constitution.md"] {
        crate::git::tests::commit(&project.repo, path, "Some text.\n");
    }
    let look = async { project_files(&project, &beside, &declaration) };
    let (wrong, starts) = crate::git::tests::starts::counted(&repo, look).await;
    assert_eq!(wrong, Vec::<String>::new());
    crate::git::tests::starts::made(&starts, &[("git read", 4)]);
}

// The place `{store}` in the words of `query` is filled by `crate::store`, which lists the store's tables with their
// columns as the schema does: what the filling holds reaches the prompt in that place, and no setting leaves the place
// unfilled.
#[test]
fn the_store_the_words_of_query_name_is_what_the_schema_says_of_it() {
    let (beside, declaration, flow) = (beside(), declaration(), engineer());
    let cell = cell(&flow, "engineer");
    let prompt = |filling: &Filling| {
        of_line(&beside, &declaration, filling, &flow, cell, "", project, nothing_under).expect("it is made")
    };
    let settings = settings();
    let made = filling(&settings, &beside, &declaration);
    assert_eq!(made.store, crate::store(&beside));
    let told = prompt(&made);
    assert!(told.contains(&made.store), "{told}");
    assert!(!told.contains("{store}"), "{told}");
    let mut other = made;
    other.store = "### `things`\n- `id` INTEGER".to_string();
    let told = prompt(&other);
    assert!(told.contains("### `things`\n- `id` INTEGER"), "{told}");
}

/// The six columns of the real schema that hold what agents may not read, each with its table.
const HIDDEN_COLUMNS: [(&str, &str); 6] = [
    ("ran", "directory"),
    ("backup_failures", "why"),
    ("results", "result"),
    ("back", "back"),
    ("halts", "what"),
    ("pinged", "failed"),
];

// With the real schema and the real words of `query`, the system prompt holds the schema's opening and, for each table
// the schema keeps, one line with its name and the names of the columns agents may read, none of those it hides; and it
// holds no table's comment, which is read from the table of descriptions.
#[test]
fn the_real_store_opened_to_agents_is_listed_in_the_system_prompt_by_its_tables_and_columns_alone() {
    let (beside, declaration, flow) = (beside(), declaration(), engineer());
    let open = settings();
    assert_eq!(faults(&open, &beside, &declaration, &flow), Faults::default());
    let cell = cell(&flow, "engineer");
    let filling = filling(&open, &beside, &declaration);
    let told = of_line(&beside, &declaration, &filling, &flow, cell, "", project, nothing_under).expect("it is made");
    let listed = crate::store(&beside);
    assert!(told.contains(&listed), "{told}");
    assert!(!told.contains("{store}") && !listed.contains('{'), "{told}");
    // The opening says what is true of every table, and reaches the prompt.
    assert!(
        listed.contains("Times are milliseconds since the start of 1970"),
        "{listed}"
    );
    let all = crate::tools::tables(store::SCHEMA);
    let lists = &beside.tools["query"].lists;
    assert!(!lists.is_empty());
    for name in lists {
        // A name the store does not have, or hides, would list nothing.
        let table = (all.iter().find(|t| t.name == *name && !t.hidden())).unwrap_or_else(|| panic!("no table {name}"));
        let line = listed
            .lines()
            .find(|l| l.starts_with(&format!("`{}`: ", table.name)))
            .unwrap_or_else(|| panic!("{}:\n{listed}", table.name));
        let columns: Vec<&str> = line.split_once(": ").unwrap().1.split(", ").collect();
        let open: Vec<&str> = (table.columns.iter().filter(|c| !c.hidden()))
            .map(|c| c.name.as_str())
            .collect();
        assert_eq!(columns, open, "{}", table.name);
        // The first words of a comment are in the table of descriptions, not in the prompt.
        let comment: String = table.comment.chars().take(40).collect();
        assert!(!comment.is_empty() && !listed.contains(&comment), "{}", table.name);
    }
    assert_eq!(
        listed.lines().filter(|l| l.starts_with('`')).count(),
        lists.len(),
        "{listed}"
    );
    for hidden in ["item_talk", "remarks"] {
        assert!(!listed.contains(hidden), "{listed}");
    }
    for (table, hidden) in HIDDEN_COLUMNS {
        if !lists.iter().any(|name| name == table) {
            continue;
        }
        let line = listed
            .lines()
            .find(|l| l.starts_with(&format!("`{table}`: ")))
            .unwrap_or_else(|| panic!("{table}:\n{listed}"));
        let columns: Vec<&str> = line.split_once(": ").unwrap().1.split(", ").collect();
        assert!(columns.len() > 1, "the table keeps its other columns: {line}");
        assert!(!columns.contains(&hidden), "{table}.{hidden}: {line}");
    }
}

// The words of what a cell returns are sent in a message, which gives each setting they name with its value: one with no
// value is refused as the engine starts, as in any other text sent.
#[test]
fn the_words_of_what_a_cell_returns_naming_a_setting_with_no_value_are_refused_as_the_engine_starts() {
    let (mut beside, mut declaration, flow) = (beside(), declaration(), engineer());
    beside.returns.outputs.none = "This cell writes no block; it reads `project.research`.".to_string();
    assert_eq!(faults(&settings(), &beside, &declaration, &flow), Faults::default());
    declaration.project.remove("research");
    beside.installation.names.push("project.research".to_string());
    let lacks = "flow engineer: flow/agents/return/return.toml, [outputs]: names the setting `project.research`, which \
                 has no value";
    let found = faults(&settings(), &beside, &declaration, &flow);
    assert!(
        found.of_project.iter().any(|f| f == lacks),
        "{}",
        test_support::short(&found)
    );
}
