//! `wf-agents settings check` on faults that lie in different kinds of file at once (a flow's file, a file beside the
//! flows, the settings, a project's declaration), on a settings path that cannot be read, and on what the check leaves
//! behind. Reference: the item's background (one command, every fault at once, nothing written, the engine not started)
//! and principle report-all-at-once.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn sample() -> String {
    let file = root().join("crates/carry/install.sample.toml");
    std::fs::read_to_string(file).expect("the sample reads")
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("a directory is made");
    for entry in std::fs::read_dir(from).expect("a directory reads") {
        let entry = entry.expect("an entry");
        let target = to.join(entry.file_name());
        if entry.file_type().expect("a type").is_dir() {
            copy(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).expect("a file is copied");
        }
    }
}

fn prepend(file: &Path, line: &str) {
    let text = std::fs::read_to_string(file).expect("the file reads");
    std::fs::write(file, format!("{line}\n{text}")).expect("the file is written");
}

fn names(dir: &Path) -> Vec<String> {
    let entries = std::fs::read_dir(dir).expect("reads");
    let mut names = Vec::new();
    for entry in entries {
        names.push(entry.expect("an entry").file_name().to_string_lossy().into_owned());
    }
    names.sort();
    names
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn check(data: &Path, settings: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_wf-agents"));
    command.args(["settings", "check", "--data"]);
    command.arg(data);
    command.arg("--settings");
    command.arg(settings);
    command
}

fn engineer() -> String {
    root().join("flow/engineer").display().to_string()
}

// A fault of a flow's own file, one of a file beside the flows and one of the settings are said by one run: the
// check's faults are not stopped by the first kind of file that has one. Fails where any of the three hides another,
// where a key is said more than once, or where the command panics.
#[test]
fn a_fault_of_a_flow_a_file_beside_it_and_the_settings_are_said_by_one_run() {
    let dir = tempfile::tempdir().expect("a directory");
    let flows = dir.path().join("flow");
    copy(&root().join("flow"), &flows);
    prepend(&flows.join("engineer/flow.toml"), "bogus_flow_key = 1");
    prepend(&flows.join("agents/refused.toml"), "bogus_beside_key = 1");
    let data = dir.path().join("data");
    std::fs::create_dir(&data).expect("the data directory");
    let settings = dir.path().join("install.toml");
    let retired = "main = \"main\"\ncheck = \"./test.sh\"";
    let text = sample().replacen("main = \"main\"", retired, 1);
    std::fs::write(&settings, text).expect("the settings are written");
    let flow = flows.join("engineer").display().to_string();
    let mut command = check(&data, &settings);
    let out = command.args(["--flow", &flow]).output().expect("the command runs");
    assert!(!out.status.success(), "{out:?}");
    let said = stderr(&out);
    assert!(!said.contains("panicked"), "{said}");
    for key in ["bogus_flow_key", "bogus_beside_key", "check"] {
        let named = format!("unknown field `{key}`");
        let count = said.matches(&named).count();
        assert_eq!(count, 1, "{named} is not said once:\n{said}");
    }
    assert_eq!(names(&data), Vec::<String>::new());
}

// A block an agent cell writes and is not given is told by `flow check` alone: over a copy of the engineer's flow whose
// research no longer reads its `deep_needed`, `flow check` tells it, and `settings check` says only the faults of the
// settings and of its project, with the flow compiled and no line of a reminder. Fails where `settings check` prints a
// reminder, where the flow does not compile there, or where the copy has no reminder for the check to leave out.
#[test]
fn the_check_of_the_settings_tells_no_reminder_of_the_flows_it_compiles() {
    let dir = tempfile::tempdir().expect("a directory");
    let flows = dir.path().join("flow");
    copy(&root().join("flow"), &flows);
    let research = flows.join("engineer/cells/R1.toml");
    let text = std::fs::read_to_string(&research).expect("the research's file is read");
    let reads = "reads = [\"tree\", \"tree_entries\", \"plan\", \"found\", \"deep_needed\", \"dependencies\", \"engineer_fyi_messages\"]";
    assert!(text.contains(reads), "R1 reads no deep_needed");
    let text = text
        .replacen(
            reads,
            "reads = [\"tree\", \"tree_entries\", \"plan\", \"found\", \"dependencies\", \"engineer_fyi_messages\"]",
            1,
        )
        .replacen("\ndeep_needed = \"latest\"", "", 1);
    std::fs::write(&research, text).expect("the research's file is written");
    let flow = flows.join("engineer").display().to_string();
    let told = Command::new(env!("CARGO_BIN_EXE_wf-agents"))
        .args(["flow", "check", &flow])
        .output()
        .expect("the command runs");
    let told = String::from_utf8_lossy(&told.stdout).into_owned();
    assert!(
        told.contains("the cell R1 writes deep_needed and neither reads nor watches it"),
        "{told}"
    );

    let data = dir.path().join("data");
    std::fs::create_dir(&data).expect("the data directory");
    let settings = dir.path().join("install.toml");
    let retired = "main = \"main\"\ncheck = \"./test.sh\"";
    std::fs::write(&settings, sample().replacen("main = \"main\"", retired, 1)).expect("the settings are written");
    let out = check(&data, &settings)
        .args(["--flow", &flow])
        .output()
        .expect("the command runs");
    assert!(!out.status.success(), "{out:?}");
    let said = stderr(&out);
    assert!(said.contains("unknown field `check`"), "{said}");
    // The flow's own file is no fault: a fault of it would name a file of its cells.
    assert!(!said.contains("cells/"), "{said}");
    let printed = String::from_utf8_lossy(&out.stdout);
    for text in [said.as_str(), &printed] {
        assert!(!text.contains("neither reads nor watches"), "{text}");
    }
}

// The program's own flows are taken out only into a directory the check makes and removes: the data directory gets
// no `flows/`, and the system's temporary directory holds nothing of the check's when it ends. Fails where the flows
// are taken out into the data directory or the directory made is left behind.
#[test]
fn the_flows_of_the_program_are_taken_out_where_the_check_leaves_nothing() {
    let dir = tempfile::tempdir().expect("a directory");
    let data = dir.path().join("data");
    let temp = dir.path().join("tmp");
    std::fs::create_dir(&data).expect("the data directory");
    std::fs::create_dir(&temp).expect("the temporary directory");
    let settings = dir.path().join("install.toml");
    std::fs::write(&settings, "some_key = 1\n").expect("the settings are written");
    let mut command = check(&data, &settings);
    let out = command.env("TMPDIR", &temp).output().expect("the command runs");
    assert!(!out.status.success(), "{out:?}");
    let said = stderr(&out);
    let read = said.contains("unknown field `some_key`");
    assert!(read, "the flows were not read:\n{said}");
    assert!(!said.contains(&temp.display().to_string()), "{said}");
    let in_data = names(&data);
    assert!(in_data.is_empty(), "the check made {in_data:?} in the data directory");
    let in_temp = names(&temp);
    assert!(
        in_temp.is_empty(),
        "the check left {in_temp:?} in the temporary directory"
    );
}

// A settings path that cannot be read as text (a directory, bytes that are no text) is a fault said by the path and
// not a panic, and nothing is made. Fails where the command panics or passes.
#[test]
fn a_settings_path_that_cannot_be_read_as_text_is_said_and_makes_nothing() {
    let dir = tempfile::tempdir().expect("a directory");
    let data = dir.path().join("data");
    std::fs::create_dir(&data).expect("the data directory");
    let as_directory = dir.path().join("a_directory.toml");
    std::fs::create_dir(&as_directory).expect("a directory");
    let as_bytes = dir.path().join("bytes.toml");
    std::fs::write(&as_bytes, [0xff_u8, 0xfe, 0x00, 0x80]).expect("bytes");
    for file in [as_directory, as_bytes] {
        let mut command = check(&data, &file);
        let out = command
            .args(["--flow", &engineer()])
            .output()
            .expect("the command runs");
        assert!(!out.status.success(), "{out:?}");
        let said = stderr(&out);
        assert!(!said.contains("panicked"), "{said}");
        let path = file.display().to_string();
        assert!(said.contains(&path), "the path is not said:\n{said}");
        assert_eq!(names(&data), Vec::<String>::new());
    }
}

fn git(dir: &Path, args: &[&str]) {
    let mut command = Command::new("git");
    command.args(["-c", "user.name=test", "-c", "user.email=test@example.invalid"]);
    let done = command.args(args).current_dir(dir).output().expect("git runs");
    assert!(done.status.success(), "git {args:?}: {done:?}");
}

// A project whose declaration on its main branch has two unknown keys is held and its line names both; the settings
// themselves are right. Fails where only the first key is said or the project is not held.
#[test]
fn a_declaration_with_two_unknown_keys_holds_its_project_and_both_are_named() {
    let dir = tempfile::tempdir().expect("a directory");
    let repo = dir.path().join("repo");
    std::fs::create_dir(&repo).expect("the repository directory");
    git(&repo, &["init", "-q", "-b", "main"]);
    let file = root().join("wf-agents.toml");
    let declaration = std::fs::read_to_string(file).expect("the declaration reads");
    let keys = "bogus_one = 1\nbogus_two = \"x\"\n";
    let target = repo.join("wf-agents.toml");
    std::fs::write(target, format!("{keys}{declaration}")).expect("written");
    git(&repo, &["add", "wf-agents.toml"]);
    git(&repo, &["commit", "-q", "-m", "declaration"]);
    let data = dir.path().join("data");
    std::fs::create_dir(&data).expect("the data directory");
    let settings = dir.path().join("install.toml");
    let text = sample().replace("/path/to/the/repository", &repo.display().to_string());
    std::fs::write(&settings, text).expect("the settings are written");
    let mut command = check(&data, &settings);
    let out = command
        .args(["--flow", &engineer()])
        .output()
        .expect("the command runs");
    assert!(!out.status.success(), "{out:?}");
    let said = stderr(&out);
    let mut held = Vec::new();
    for line in said.lines() {
        if line.starts_with("projects.example: held") {
            held.push(line);
        }
    }
    assert_eq!(held.len(), 1, "{said}");
    for key in ["bogus_one", "bogus_two"] {
        let named = format!("`{key}`");
        assert!(held[0].contains(&named), "{key} is not named:\n{said}");
    }
    assert_eq!(names(&data), Vec::<String>::new());
}

#[tokio::test]
async fn look_queue_reads_the_configured_scope_and_shows_a_held_repository() {
    use carry::projects::{ByProject, Table, queue_projects};
    use service::{HostRead, Rounds, Standing, Swap};
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct Hosted(Mutex<usize>);

    impl Rounds for Hosted {
        fn give(&self, _: service::Round, _: service::RoundReply) {}
        fn stop(&self, _: service::Round, _: service::RoundReply) {}

        fn queue_repository<'a>(
            &'a self,
            remaining: &'a mut usize,
        ) -> std::pin::Pin<Box<dyn std::future::Future<Output = service::QueueCounts> + Send + 'a>> {
            Box::pin(async move {
                *self.0.lock().unwrap() += 1;
                *remaining -= 1;
                service::QueueCounts {
                    observed: true,
                    self_hosted: 1,
                    ..service::QueueCounts::default()
                }
            })
        }
    }

    let programs = program::Registry::new(vec![Arc::new(claude::Claude)], claude::NAME).unwrap();
    let mut settings = carry::Settings::read(&sample(), &programs).unwrap();
    let template = settings.projects.remove("example").unwrap();
    let mut carriers = Table::<dyn Rounds>::new();
    let host = || Arc::new(Hosted::default());
    let (one, duplicate, different, other, local) = (host(), host(), host(), host(), host());
    for (name, remote, carrier) in [
        ("one", Some("Owner/One"), Some(one.clone())),
        ("same", Some("owner/one"), Some(duplicate.clone())),
        ("different", Some("different/one"), Some(different.clone())),
        ("other", Some("owner/two"), Some(other.clone())),
        ("held", Some("OWNER/held"), None),
        ("local", None, Some(local.clone())),
    ] {
        let mut project = template.clone();
        project.github = remote.map(|repository| toml::from_str(&format!("repository = {repository:?}")).unwrap());
        settings.projects.insert(name.to_string(), project);
        carriers.insert(
            name.to_string(),
            carrier
                .map(|host| host as Arc<dyn Rounds>)
                .ok_or_else(|| "missing declaration".to_string()),
        );
    }
    let scope = queue_projects(&settings, &carriers);
    assert!(!scope.contains_key("local"));
    let mut beside = repo_flows::beside();
    let rounds = ByProject {
        of: Swap::new(carriers),
        queue_projects: Some(Swap::new(scope)),
        said: flow::agents::NoProject {
            unnamed: String::new(),
            none: String::new(),
        },
        withdrawn: String::new(),
    };
    let (turn, queued, machine) = settings.wait.ms();
    let standing = Standing::cell(
        settings.levels().unwrap(),
        service::Projects::new(settings.projects.keys().cloned()),
        service::Times { turn, queued, machine },
    );
    let looking = Arc::new(
        web::look::Looking::live(beside.tools.remove("look").unwrap(), standing, Swap::new(Vec::new())).unwrap(),
    );
    let dir = tempfile::tempdir().unwrap();
    let now = work::Time(1);
    let (driver, _) = driver::Driver::open(
        Box::new(store::Store::open(dir.path().join("store.sqlite")).unwrap()),
        vec![],
        Default::default(),
        None,
        now,
        driver::Launch::new("test", &["claude"]),
    )
    .unwrap();

    let input = r#"[{"queue":0}]"#;
    for project in ["one", "local"] {
        let prepared = looking.clone().prepare(&driver, Some(project), input);
        assert!(prepared.reads.queue && !prepared.reads.pulls && prepared.reads.items.is_empty());
        let host = HostRead {
            project: project.to_string(),
            pulls: Ok(None),
            branches: Ok(None),
            queue: Some(rounds.queue(project).await),
        };
        let asking = (store::WorkNumber(1), Some(project));
        let halt = serde_json::from_value(serde_json::json!(1)).unwrap();
        let (view, _) = (prepared.render)(&driver, now, asking, halt, Some(&host));
        if project == "local" {
            assert!(view.contains("no configured GitHub repository"), "{view}");
        } else {
            assert!(view.contains("- Owner/One") && view.contains("- owner/two"), "{view}");
            assert!(
                view.contains("- OWNER/held\n  Incomplete. the configured repository has no usable host"),
                "{view}"
            );
            assert!(
                view.contains("Observed subtotal for incomplete coverage\n  2 queued jobs (2 with self-hosted"),
                "{view}"
            );
            assert!(
                !view.contains("- owner/one") && !view.contains("different/one"),
                "{view}"
            );
        }
    }
    assert_eq!(
        [one, duplicate, different, other, local].map(|host| *host.0.lock().unwrap()),
        [1, 0, 0, 1, 0]
    );
}
