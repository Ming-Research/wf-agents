//! Where a child's program is found, against directories made for each test, and the commands the engine starts by
//! the path found. Each test reads a few files and builds a command, starting nothing, in well under a second.
//!
//! In the tests, the entry records each start it makes here ([`record`]), with its purpose, so that the tests of
//! `crate::git::tests::starts` count each operation's starts by purpose.

use super::*;

/// A start the entry made: its purpose and its program, and, where its caller gives them, its directory and its
/// arguments.
pub(crate) struct Start {
    pub(crate) purpose: &'static str,
    pub(crate) program: String,
    pub(crate) dir: Option<PathBuf>,
    pub(crate) args: String,
}

/// Every start the entry made in this process, in order.
pub(crate) static STARTS: Mutex<Vec<Start>> = Mutex::new(Vec::new());

/// Records a start of the purpose, in the directory and with the arguments where the caller gives them.
pub(crate) fn record(purpose: Purpose<'_>, dir: Option<&Path>, args: &[&str]) {
    let program = purpose.name();
    let mut starts = STARTS.lock().unwrap_or_else(PoisonError::into_inner);
    starts.push(Start {
        purpose: name(purpose),
        program,
        dir: dir.map(Path::to_path_buf),
        // A line break in an argument, as in a commit's message, is shown escaped, so that each start is one line.
        args: args.join(" ").replace('\n', "\\n"),
    });
}

/// The name a start of the purpose is counted by.
pub(crate) fn name(purpose: Purpose<'_>) -> &'static str {
    match purpose {
        Purpose::Git { why: Git::Read } => "git read",
        Purpose::Git { why: Git::Change } => "git change",
        Purpose::Git { why: Git::Remote } => "git remote",
        Purpose::Git { why: Git::Settings } => "git settings",
        Purpose::GitHub(_) => "github",
        Purpose::AppToken(_) => "app token",
        Purpose::AppSigning => "app signing",
        Purpose::Round(_) => "round",
        Purpose::OutsideCheck(_) => "outside check",
        Purpose::Declared => "declared",
        Purpose::Overseer => "overseer",
        Purpose::ProcessTable(_) => "process table",
        Purpose::ProcessLook(_) => "process look",
        Purpose::WorkingDirectory(_) => "working directory",
        Purpose::Keychain(_) => "keychain",
        Purpose::ZoneOffset => "zone offset",
        Purpose::Unpack => "unpack",
        Purpose::Installed(_) => "installed",
    }
}

/// Makes a file of this name in the directory, which may be run or not.
fn file(dir: &Path, name: &str, runnable: bool) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, "#!/bin/sh\n").unwrap();
    let mode = if runnable { 0o755 } else { 0o644 };
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
    path
}

#[test]
fn a_program_is_found_in_the_first_directory_that_holds_it_as_a_file_that_may_be_run() {
    let dirs = tempfile::tempdir().unwrap();
    let [first, second, third] = ["first", "second", "third"].map(|name| {
        let dir = dirs.path().join(name);
        std::fs::create_dir(&dir).unwrap();
        dir
    });
    file(&first, "tool", false);
    std::fs::create_dir(second.join("other")).unwrap();
    let found = file(&third, "tool", true);
    file(&third, "other", true);
    let path = [&first, &second, &third].map(|dir| dir.to_str().unwrap()).join(":");
    assert_eq!(
        find("tool", Some(&path)),
        Some(found.clone()),
        "a file that may not be run is passed over"
    );
    assert_eq!(
        find("other", Some(&path)),
        Some(third.join("other")),
        "a directory of the name is no program"
    );
    assert_eq!(find("missing", Some(&path)), None);
    assert_eq!(find("tool", None), None, "no PATH");
    assert_eq!(
        find(&found.to_string_lossy(), Some(&path)),
        None,
        "a path is started as it is"
    );
    assert_eq!(find("", Some(&path)), None);
    // A directory read against the child's own directory comes first: the system looks the name up.
    for before in ["", "relative"] {
        let path = format!("{}:{before}:{}", first.display(), third.display());
        assert_eq!(find("tool", Some(&path)), None, "{path}");
    }
}

#[test]
fn a_program_on_the_engines_path_is_started_by_its_path_and_said_by_its_name() {
    let started = command(Purpose::Declared);
    let program = Path::new(started.as_std().get_program());
    assert!(program.is_absolute(), "{}", program.display());
    assert_eq!(program.file_name(), Some(OsStr::new("sh")));
    assert!(runnable(program));
    assert_eq!(path("sh"), program, "found once and kept");
    assert_eq!(named(program.as_os_str()), "sh");
    // A name no directory holds is left to the system, and said as it is.
    let missing = "no-such-program-of-wf-agents";
    assert_eq!(path(missing), Path::new(missing));
    assert_eq!(named(OsStr::new(missing)), missing);
    assert_eq!(named(OsStr::new("/bin/no-such-program")), "/bin/no-such-program");
}

#[test]
fn a_child_is_given_of_the_engines_environment_only_what_is_kept() {
    let names: Vec<&str> = kept().iter().map(|(name, _)| name.as_str()).collect();
    assert!(
        (names.iter()).all(|name| cli::KEPT.contains(name) || name.starts_with("LC_")),
        "{names:?}"
    );
    let path = engine().iter().find(|(name, _)| name == "PATH");
    assert_eq!(kept().iter().find(|(name, _)| name == "PATH"), path);
    // The engine's own children are given the engine's home, which holds the owner's git configuration and the
    // toolchain's cache; only the agents' program is given another (decision agents-have-a-home-of-their-own).
    let home = engine().iter().find(|(name, _)| name == "HOME");
    assert!(home.is_some(), "the engine of the test has a home");
    assert_eq!(kept().iter().find(|(name, _)| name == "HOME"), home);
}

// Every git command the entry makes, whatever its purpose, is given the settings of `SAFE` before its own arguments, an
// environment cleared first and then given only what is kept, `GIT_TERMINAL_PROMPT=0`, and git by its path. The
// environment's clear is read from the command's alternate `Debug`, which shows the standard library's record of it:
// `get_envs` gives only what is set. It builds the commands and starts nothing.
#[test]
fn every_git_command_is_given_safe_and_only_what_is_kept_of_a_cleared_environment() {
    for purpose in [Git::Read, Git::Change, Git::Remote, Git::Settings] {
        let settings = ["core.quotepath=off".to_string()];
        let git = git(purpose, Path::new("/"), &settings, &["status"]);
        let program = Path::new(git.get_program());
        assert!(program.is_absolute(), "{purpose:?}: {}", program.display());
        assert_eq!(named(program.as_os_str()), "git");
        let args: Vec<String> = git.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
        let safe = crate::git::SAFE;
        assert_eq!(args[..safe.len()], safe, "{purpose:?}: {args:?}");
        let rest = &args[safe.len()..];
        assert_eq!(rest, ["-C", "/", "-c", "core.quotepath=off", "status"], "{purpose:?}");
        let shown = format!("{git:#?}");
        assert!(
            shown.contains("clear: true"),
            "{purpose:?}: the environment is not cleared first: {shown}"
        );
        let given: Vec<(String, Option<String>)> = (git.get_envs())
            .map(|(name, value)| {
                let value = value.map(|value| value.to_string_lossy().into_owned());
                (name.to_string_lossy().into_owned(), value)
            })
            .collect();
        let kept_given = kept().iter().map(|(name, value)| (name.clone(), Some(value.clone())));
        let mut wanted: Vec<(String, Option<String>)> = kept_given.collect();
        wanted.push(("GIT_TERMINAL_PROMPT".to_string(), Some("0".to_string())));
        wanted.sort();
        assert_eq!(given, wanted, "{purpose:?}");
    }
}
