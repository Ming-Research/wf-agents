//! The install, step by step, over a fake of what lies outside it; the data directory's lock and the files of the swap
//! are the real ones, and so are the system's `tar` and a shell script that stands for the program that is run.

use std::io::{BufRead, BufReader};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use super::outside::{check_with, sign, unpack, version_of};
use super::*;

/// What a test's fake outside does, and records what it was asked.
struct Fake {
    data: PathBuf,
    build: Result<Option<Build>, String>,
    says: Option<String>,
    check: Result<(), Vec<String>>,
    stop: Result<String, String>,
    /// How many requests to stop are refused before the engine answers them, as one just starting does not answer.
    stop_refusals: AtomicUsize,
    /// Whether putting the program in place fails.
    put_fails: bool,
    /// Whether staging the program fails, as a signature that cannot be made does, and the identity it is signed with.
    stage_fails: bool,
    signed: Option<String>,
    /// What each look at the rounds gives, in turn; the last is given again.
    rounds: Mutex<Vec<Vec<String>>>,
    /// What each look at the engine gives, in turn; the last is given again.
    started: Mutex<Vec<Result<Started, String>>>,
    calls: Mutex<Vec<String>>,
    /// How many times the rounds were looked at.
    looked: Arc<AtomicUsize>,
    /// Set by the engine that held the lock, as it lets it go, which the program is put in place after.
    released: Option<Arc<AtomicBool>>,
    /// As the program was put in place: whether the engine had let the lock go, and whether the install held it.
    at_put: Mutex<Option<(bool, bool)>>,
    /// As the engine was first asked after the program was put in place: whether the directory was free for it to hold.
    free_at_start: Mutex<Option<bool>>,
}

fn build(commit: &str, standing: Standing) -> Build {
    Build {
        run: 7,
        commit: commit.to_string(),
        url: "https://github.example/runs/7".to_string(),
        standing,
        took: Some(552),
    }
}

fn started(commit: &str, stopped: bool) -> Started {
    Started {
        commit: commit.to_string(),
        stopped,
    }
}

fn fake(data: &Path) -> Fake {
    Fake {
        data: data.to_path_buf(),
        build: Ok(Some(build("bbbbbbbbbbbb", Standing::Green))),
        says: None,
        check: Ok(()),
        stop: Ok("The engine is stopping.".to_string()),
        stop_refusals: AtomicUsize::new(0),
        put_fails: false,
        stage_fails: false,
        signed: Some("the identity".to_string()),
        rounds: Mutex::new(vec![Vec::new()]),
        started: Mutex::new(vec![Ok(started("bbbbbbbbbbbb", false))]),
        calls: Mutex::new(Vec::new()),
        looked: Arc::new(AtomicUsize::new(0)),
        released: None,
        at_put: Mutex::new(None),
        free_at_start: Mutex::new(None),
    }
}

impl Fake {
    fn called(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }

    fn did(&self, call: &str) -> bool {
        self.called()
            .iter()
            .any(|made| made == call || made.starts_with(&format!("{call}:")))
    }

    fn note(&self, call: impl Into<String>) {
        self.calls.lock().unwrap().push(call.into());
    }
}

/// Stages the program `new` beside `program` and puts it in place.
fn replace(program: &Path, new: &Path, own: &str) -> Result<PathBuf, String> {
    swap(program, &stage(program, new)?, own)
}

/// The next of a list of answers, the last given again.
fn next<T: Clone>(answers: &Mutex<Vec<T>>) -> T {
    let mut answers = answers.lock().unwrap();
    if answers.len() > 1 {
        answers.remove(0)
    } else {
        answers[0].clone()
    }
}

impl Outside for Fake {
    fn build(&self) -> Result<Option<Build>, String> {
        self.note("build");
        self.build.clone()
    }

    fn fetch(&self, _: &Build, into: &Path) -> Result<Fetched, String> {
        self.note("fetch");
        let program = into.join("wf-agents");
        std::fs::write(&program, "the new program").unwrap();
        Ok(Fetched {
            program,
            bytes: 38_500_000,
        })
    }

    fn version(&self, _: &Path) -> Result<String, String> {
        self.note("version");
        let commit = self.build.clone().unwrap().unwrap().commit;
        Ok(self
            .says
            .clone()
            .unwrap_or_else(|| format!("wf-agents 0.1.0 ({commit})")))
    }

    fn check(&self, _: &Path) -> Result<(), Vec<String>> {
        self.note("check");
        self.check.clone()
    }

    fn stop(&self) -> Result<String, String> {
        self.note("stop");
        let refused = self.stop_refusals.load(Ordering::SeqCst);
        if refused > 0 {
            self.stop_refusals.store(refused - 1, Ordering::SeqCst);
            return Err("no engine answers yet".to_string());
        }
        self.stop.clone()
    }

    fn rounds(&self) -> Result<Vec<String>, String> {
        self.note("rounds");
        self.looked.fetch_add(1, Ordering::SeqCst);
        Ok(next(&self.rounds))
    }

    fn stage(&self, program: &Path) -> Result<Staged, String> {
        self.note("stage");
        if self.stage_fails {
            return Err("the new program cannot be signed as the identity: no such identity".to_string());
        }
        Ok(Staged {
            program: program.to_path_buf(),
            signed: self.signed.clone(),
        })
    }

    fn put(&self, _: &Path) -> Result<PathBuf, String> {
        self.note("put");
        if self.put_fails {
            return Err("the new program cannot be copied there".to_string());
        }
        let released = self
            .released
            .as_ref()
            .is_none_or(|released| released.load(Ordering::SeqCst));
        // The install holds the lock as the program is put in place where an engine started now is refused.
        let refused = matches!(lock_file(&self.data).unwrap().try_lock(), Err(TryLockError::WouldBlock));
        *self.at_put.lock().unwrap() = Some((released, refused));
        Ok(PathBuf::from("/the/kept/program"))
    }

    fn started(&self) -> Result<Started, String> {
        self.note("started");
        let free = lock_file(&self.data).unwrap().try_lock().is_ok();
        self.free_at_start.lock().unwrap().get_or_insert(free);
        next(&self.started)
    }
}

/// An install's plan, with waits that take milliseconds.
fn plan(data: &Path) -> Plan<'_> {
    Plan {
        data,
        own: "aaaaaaaaaaaa",
        timing: Timing {
            ask_for: Duration::from_millis(40),
            ask_every: Duration::from_millis(2),
            round_every: Duration::from_millis(1),
            start_for: Duration::from_millis(40),
            start_every: Duration::from_millis(2),
        },
    }
}

/// An engine that holds the data directory for this long and then lets it go, setting the flag as it does.
fn engine_holding(data: &Path, time: Duration, released: &Arc<AtomicBool>) -> JoinHandle<()> {
    let file = lock_file(data).unwrap();
    file.try_lock().expect("the directory is free for the engine");
    let released = released.clone();
    std::thread::spawn(move || {
        std::thread::sleep(time);
        released.store(true, Ordering::SeqCst);
        drop(file);
    })
}

/// Runs an install on a fresh data directory with the engine the test makes, and gives the fake's record too.
fn run_with(
    mut fake: Fake,
    engine: impl FnOnce(&Path, &Arc<AtomicBool>) -> Option<JoinHandle<()>>,
) -> (Result<(), String>, Vec<String>, Fake) {
    let data = tempfile::tempdir().unwrap();
    let released = Arc::new(AtomicBool::new(false));
    fake.data = data.path().to_path_buf();
    fake.released = Some(released.clone());
    let held = engine(data.path(), &released);
    let mut said = Vec::new();
    let done = install(&fake, &plan(data.path()), &mut |line| said.push(line));
    if let Some(held) = held {
        held.join().unwrap();
    }
    (done, said, fake)
}

fn none(_: &Path, _: &Arc<AtomicBool>) -> Option<JoinHandle<()>> {
    None
}

/// An engine that holds the data directory until the rounds under way have been looked at this many times, which is as
/// long as the test needs it to, whatever the machine's speed.
fn engine_after(data: &Path, released: &Arc<AtomicBool>, looked: &Arc<AtomicUsize>, polls: usize) -> JoinHandle<()> {
    let file = lock_file(data).unwrap();
    file.try_lock().expect("the directory is free for the engine");
    let (released, looked) = (released.clone(), looked.clone());
    std::thread::spawn(move || {
        while looked.load(Ordering::SeqCst) < polls {
            std::thread::sleep(ms(1));
        }
        released.store(true, Ordering::SeqCst);
        drop(file);
    })
}

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

// No build to install is said, with where it stands, and nothing is downloaded, checked, stopped or changed: no run,
// one still going, one that failed or was cancelled. An earlier build is never installed in its place.
#[test]
fn a_build_that_is_absent_going_or_failed_changes_nothing() {
    let cases = [
        (Ok(None), "no run of the build workflow"),
        (Ok(Some(build("bbbbbbbbbbbb", Standing::Going))), "still going"),
        (
            Ok(Some(build("bbbbbbbbbbbb", Standing::Failed("failure".to_string())))),
            "ended failure",
        ),
        (
            Ok(Some(build("bbbbbbbbbbbb", Standing::Failed("cancelled".to_string())))),
            "was cancelled",
        ),
        (Err("GitHub refused".to_string()), "GitHub refused"),
    ];
    for (found, words) in cases {
        let mut outside = fake(Path::new("unused"));
        outside.build = found;
        let (done, _, outside) = run_with(outside, none);
        let why = done.expect_err("there is no build to install");
        assert!(why.contains(words), "{words}: {why}");
        // A run a later push cancelled has no cause to mend.
        assert_eq!(
            why.contains("mended"),
            words != "was cancelled" && words.starts_with("ended"),
            "{why}"
        );
        assert_eq!(outside.called(), ["build"], "{words}: nothing more was asked");
    }
}

// The program this is the build of is not installed over itself.
#[test]
fn a_build_that_is_this_program_is_not_installed() {
    let mut outside = fake(Path::new("unused"));
    outside.build = Ok(Some(build("aaaaaaaaaaaa", Standing::Green)));
    let (done, said, outside) = run_with(outside, none);
    done.expect("nothing to install is no fault");
    assert!(said.iter().any(|line| line.contains("already the build")), "{said:?}");
    assert_eq!(outside.called(), ["build"]);
}

// A download that says it is built from another commit is refused before anything is checked or stopped.
#[test]
fn a_program_that_names_another_commit_is_refused_before_the_check() {
    let mut outside = fake(Path::new("unused"));
    outside.says = Some("wf-agents 0.1.0 (cccccccccccc)".to_string());
    let (done, _, outside) = run_with(outside, none);
    let why = done.expect_err("the commit differs");
    assert!(
        why.contains("cccccccccccc") && why.contains("not the build of bbbbbbbbb"),
        "{why}"
    );
    assert!(!outside.did("check") && !outside.did("stop") && !outside.did("put"));
}

// A fault of the installation that the new program finds stops the install with every fault it said, before the engine
// is asked to stop or the program is touched, though the engine runs.
#[test]
fn a_fault_found_by_the_new_program_stops_the_install_before_the_engine_is_asked_to_stop() {
    let mut outside = fake(Path::new("unused"));
    outside.check = Err(vec!["first fault".to_string(), "second fault".to_string()]);
    let (done, _, outside) = run_with(outside, |data, released| Some(engine_holding(data, ms(20), released)));
    let why = done.expect_err("the installation is wrong");
    assert!(why.contains("first fault") && why.contains("second fault"), "{why}");
    assert!(why.contains("nothing was stopped or changed"), "{why}");
    assert!(
        outside.did("check") && !outside.did("stop") && !outside.did("put"),
        "{:?}",
        outside.called()
    );
}

// The engine has stopped when its process has ended and let go the data directory, not when the request to stop is
// answered, which it is at once while rounds go on: the program is put in place only after the engine let go, and the
// install holds the directory then, so that an engine started at that moment is refused.
#[test]
fn the_program_is_put_in_place_only_after_the_engine_let_go_of_the_directory_and_while_it_is_held() {
    let (done, said, outside) = run_with(fake(Path::new("unused")), |data, released| {
        Some(engine_holding(data, ms(60), released))
    });
    done.expect("the install goes through");
    assert_eq!(
        *outside.at_put.lock().unwrap(),
        Some((true, true)),
        "released, then held by the install"
    );
    let calls = outside.called();
    let at = |call: &str| calls.iter().position(|made| made.starts_with(call)).unwrap();
    assert!(at("stop") < at("put") && at("put") < at("started"), "{calls:?}");
    assert!(
        said.iter().any(|line| line.contains("the engine has ended")),
        "{said:?}"
    );
    // The directory is let go once the program is in place, so that the engine that starts can hold it.
    assert_eq!(*outside.free_at_start.lock().unwrap(), Some(true));
}

// With no engine on the data directory nothing is stopped: no request to stop is asked, and the install goes on.
#[test]
fn with_no_engine_on_the_directory_no_stop_is_asked() {
    let (done, said, outside) = run_with(fake(Path::new("unused")), none);
    done.expect("the install goes through");
    assert!(!outside.did("stop"), "{:?}", outside.called());
    assert!(said.iter().any(|line| line.contains("no engine runs")), "{said:?}");
}

// A process that holds the data directory and does not answer is no engine that can be asked to stop, which is said, and
// nothing is changed, the directory still held by it.
#[test]
fn a_process_that_holds_the_directory_and_does_not_answer_changes_nothing() {
    let mut outside = fake(Path::new("unused"));
    outside.stop = Err("no engine answers".to_string());
    let (done, _, outside) = run_with(outside, |data, released| Some(engine_holding(data, ms(90), released)));
    let why = done.expect_err("no engine answers to stop");
    assert!(why.contains("does not answer a request to stop"), "{why}");
    assert!(why.contains("Nothing was stopped or changed"), "{why}");
    assert!(outside.did("stop") && !outside.did("put"), "{:?}", outside.called());
}

// The install ends by the engine's own answer: it is the build installed, and it says that nothing runs until the owner
// starts it, where no item is open; one that answers as another build, or none that answers in time, is a fault that says where the program it
// replaced is.
#[test]
fn the_install_ends_by_the_answer_of_an_engine_that_is_the_build_installed() {
    let mut outside = fake(Path::new("unused"));
    outside.started = Mutex::new(vec![
        Err("no engine answers".to_string()),
        Err("no engine answers".to_string()),
        Ok(started("bbbbbbbbbbbb", true)),
    ]);
    let (done, said, outside) = run_with(outside, none);
    done.expect("the engine answers as the build installed");
    assert!(
        said.iter()
            .any(|line| line.contains("answers as the build of bbbbbbbbb")),
        "{said:?}"
    );
    assert!(
        said.iter()
            .any(|line| line.contains("nothing runs") && line.contains("open --all")),
        "{said:?}"
    );
    assert!(outside.called().iter().filter(|call| *call == "started").count() >= 3);

    let mut other = fake(Path::new("unused"));
    other.started = Mutex::new(vec![Ok(started("dddddddddddd", false))]);
    let (done, _, _) = run_with(other, none);
    let why = done.expect_err("another build answers");
    assert!(why.contains("not of bbbbbbbbb") && why.contains("ddddddddd"), "{why}");

    let mut none_answers = fake(Path::new("unused"));
    none_answers.started = Mutex::new(vec![Err("No engine answers".to_string())]);
    let (done, said, _) = run_with(none_answers, none);
    let why = done.expect_err("no engine answers in time");
    assert!(
        why.contains("installed, but no engine answers") && why.contains("kept beside"),
        "{why}"
    );
    assert!(said.iter().any(|line| line.contains("/the/kept/program")), "{said:?}");
}

// What the command says while it waits for the engine to end grows with the rounds that end, never with the time
// waited: a wait twelve times as long, counted in looks at the rounds, with the same rounds under way, says the same lines, and each round that ends
// adds one.
#[test]
fn the_wait_for_the_engine_says_only_what_changes() {
    let waited = |polls: usize, rounds: Vec<Vec<String>>| {
        let mut outside = fake(Path::new("unused"));
        outside.rounds = Mutex::new(rounds);
        let looked = outside.looked.clone();
        let (done, said, _) = run_with(outside, |data, released| {
            Some(engine_after(data, released, &looked, polls))
        });
        done.expect("the install goes through");
        said
    };
    let round = |name: &str| format!("W{name} of #1 at a cell");
    let same = vec![vec![round("1")]];
    let short = waited(4, same.clone());
    let long = waited(48, same);
    assert_eq!(short.len(), long.len(), "{short:?} against {long:?}");
    // The tick that sees a round gone says it, once, however long the wait is after it.
    let ending = vec![
        vec![round("1"), round("2")],
        vec![round("1"), round("2")],
        vec![round("1")],
    ];
    let ended = waited(8, ending);
    let said_ended: Vec<&String> = ended.iter().filter(|line| line.starts_with("ended:")).collect();
    assert_eq!(said_ended.len(), 1, "{ended:?}");
    assert!(
        said_ended[0].contains("W2 of #1") && said_ended[0].contains("1 still under way"),
        "{ended:?}"
    );
    assert_eq!(ended.len(), short.len() + 1, "{ended:?} against {short:?}");
}

// The build's time and the artifact's size are said, so that the limits the workflow is given are judged by what the
// builds take.
#[test]
fn the_time_and_size_of_the_build_are_said() {
    let (done, said, _) = run_with(fake(Path::new("unused")), none);
    done.expect("the install goes through");
    assert!(
        said.iter()
            .any(|line| line.contains("run 7 took 9m12s, artifact 38.5 MB")),
        "{said:?}"
    );
}

/// A directory with `wf-agents`, as the installed program, holding this.
fn installed_program(dir: &Path, content: &str) -> PathBuf {
    let program = dir.join("wf-agents");
    std::fs::write(&program, content).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    program
}

fn new_program(dir: &Path) -> PathBuf {
    let new = dir.join("downloaded");
    std::fs::write(&new, "new").unwrap();
    new
}

// The old program is kept as a link beside the new one, which is a new file, never the old one written over, and is
// executable; only the program kept last stays, and files of other names beside are left.
#[test]
fn the_new_program_is_a_new_file_and_the_old_one_is_kept_beside_it() {
    let dir = tempfile::tempdir().unwrap();
    let program = installed_program(dir.path(), "old");
    let before = std::fs::metadata(&program).unwrap().ino();
    std::fs::write(dir.path().join("wf-agents.before-older"), "older").unwrap();
    std::fs::write(dir.path().join("wf-agents-notes"), "mine").unwrap();
    let kept = replace(&program, &new_program(dir.path()), "aaaa").unwrap();
    assert_eq!(kept, dir.path().join("wf-agents.before-aaaa"));
    assert_eq!(std::fs::read_to_string(&kept).unwrap(), "old");
    assert_eq!(std::fs::read_to_string(&program).unwrap(), "new");
    assert_eq!(
        std::fs::metadata(&kept).unwrap().ino(),
        before,
        "the kept one is the old file"
    );
    assert_ne!(
        std::fs::metadata(&program).unwrap().ino(),
        before,
        "the program is a new file"
    );
    assert_ne!(std::fs::metadata(&program).unwrap().permissions().mode() & 0o111, 0);
    assert!(
        !dir.path().join("wf-agents.before-older").exists(),
        "an older kept program goes"
    );
    assert!(!dir.path().join("wf-agents.new").exists(), "no copy is left beside");
    assert_eq!(
        std::fs::read_to_string(dir.path().join("wf-agents-notes")).unwrap(),
        "mine"
    );
}

// A signature is made with the identity and the program's identifier and then checked, by `codesign`, here a script that
// keeps what it is asked; where either fails, why is said. Fails where a build is put in place unsigned or unchecked.
#[test]
fn a_program_is_signed_with_the_identity_and_the_identifier_and_the_signature_checked() {
    let dir = tempfile::tempdir().unwrap();
    let asked = dir.path().join("asked");
    let codesign = dir.path().join("codesign");
    let script = format!(
        "#!/bin/sh\necho \"$*\" >> '{0}'\nif [ -e '{1}' ]; then echo 'no identity found' >&2; exit 1; fi\n",
        asked.display(),
        dir.path().join("refuse").display()
    );
    std::fs::write(&codesign, script).unwrap();
    std::fs::set_permissions(&codesign, std::fs::Permissions::from_mode(0o755)).unwrap();
    let program = dir.path().join("wf-agents.new");
    std::fs::write(&program, "new").unwrap();
    sign(&codesign, "My identity", &program, Duration::from_secs(30)).expect("signed");
    let program_said = program.display();
    assert_eq!(
        std::fs::read_to_string(&asked).unwrap(),
        format!(
            "--force --sign My identity --identifier org.ming-research.wf-agents {program_said}\n\
             --verify --strict {program_said}\n"
        )
    );
    std::fs::write(dir.path().join("refuse"), "").unwrap();
    let why = sign(&codesign, "My identity", &program, Duration::from_secs(30)).expect_err("no identity");
    assert!(
        why.contains("My identity") && why.contains("no identity found"),
        "{why}"
    );
    assert!(!why.contains("Always Allow"), "only a signing that did not end: {why}");
}

// A `codesign` that does not end, as one waiting at the keychain's dialog, is said to be most likely waiting there, and
// where to allow it. Fails where only its not ending is said.
#[test]
fn a_signing_that_does_not_end_is_said_to_wait_most_likely_for_the_keychain_to_be_allowed() {
    let dir = tempfile::tempdir().unwrap();
    let codesign = script(dir.path(), "exec sleep 5");
    let program = dir.path().join("wf-agents.new");
    let why = sign(&codesign, "My identity", &program, ms(50)).expect_err("it did not end");
    assert!(why.contains("My identity") && why.contains("did not end"), "{why}");
    assert!(
        why.contains("most likely waiting") && why.contains("screen unlocked") && why.contains("Always Allow"),
        "{why}"
    );
}

// The identity the settings name signs the very copy that is then put in place, and a copy that cannot be signed is
// removed with the program as it was. `codesign` is a script that keeps what it is asked. Fails where a build is put in
// place unsigned while the settings name an identity, or a copy is left beside the program.
#[test]
fn the_identity_of_the_settings_signs_the_copy_that_is_put_in_place() {
    let dir = tempfile::tempdir().unwrap();
    let key = dir.path().join("app.pem");
    std::fs::write(&key, "a key").unwrap();
    std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o600)).unwrap();
    let settings = dir.path().join("install.toml");
    let text = format!(
        "[engine]\nproject = \"a\"\n[projects.a]\nmain = \"main\"\n[projects.a.github]\nrepository = \"o/a\"\n\
         [github_app]\napp_id = 1\ninstallation_id = 2\nprivate_key = \"{}\"\n\
         [install]\nsigning_identity = \"wf-agents signing\"\n",
        key.display()
    );
    std::fs::write(&settings, text).unwrap();
    let (asked, refuse) = (dir.path().join("asked"), dir.path().join("refuse"));
    let codesign = dir.path().join("codesign");
    let script = format!(
        "#!/bin/sh\necho \"$*\" >> '{}'\nif [ -e '{}' ]; then exit 1; fi\n",
        asked.display(),
        refuse.display()
    );
    std::fs::write(&codesign, script).unwrap();
    std::fs::set_permissions(&codesign, std::fs::Permissions::from_mode(0o755)).unwrap();
    let program = installed_program(dir.path(), "old");
    let outside = super::outside::Real::new(&dir.path().join("data"), &settings, &program, 1)
        .unwrap_or_else(|why| panic!("{why}"))
        .signing_with(&codesign);
    let new = new_program(dir.path());

    std::fs::write(&refuse, "").unwrap();
    outside.stage(&new).expect_err("it cannot be signed");
    assert_eq!(std::fs::read_to_string(&program).unwrap(), "old");
    assert!(!dir.path().join("wf-agents.new").exists());

    std::fs::remove_file(&refuse).unwrap();
    std::fs::remove_file(&asked).unwrap();
    let staged = outside.stage(&new).expect("signed");
    assert_eq!(staged.signed.as_deref(), Some("wf-agents signing"));
    let said = std::fs::read_to_string(&asked).unwrap();
    let signed = format!(
        "--force --sign wf-agents signing --identifier org.ming-research.wf-agents {}",
        staged.program.display()
    );
    assert_eq!(said.lines().next(), Some(signed.as_str()), "{said}");
    outside.put(&staged.program).expect("put in place");
    assert_eq!(std::fs::read_to_string(&program).unwrap(), "new");
}

// A build that cannot be signed stops the install before the engine is asked to stop, and the program is not replaced;
// one installed unsigned is said to be. Fails where the engine is stopped for a build that cannot be installed.
#[test]
fn a_build_that_cannot_be_signed_stops_nothing_and_an_unsigned_one_is_said_to_be() {
    let mut outside = fake(Path::new("unused"));
    outside.stage_fails = true;
    let (done, _, outside) = run_with(outside, |data, released| Some(engine_holding(data, ms(1), released)));
    let why = done.expect_err("it cannot be signed");
    assert!(
        why.contains("cannot be signed") && why.contains("nothing was stopped or changed"),
        "{why}"
    );
    assert!(!outside.did("stop") && !outside.did("put"), "{:?}", outside.called());

    let mut outside = fake(Path::new("unused"));
    outside.signed = None;
    let (done, said, _) = run_with(outside, none);
    done.expect("installed");
    assert!(said.iter().any(|line| line.contains("not signed")), "{said:?}");
}

// A swap that fails before the rename leaves the old program whole on its path and no copy beside; a copy left by an
// earlier failure and a program already kept for the commit are replaced.
#[test]
fn a_swap_that_fails_leaves_the_old_program_whole() {
    let dir = tempfile::tempdir().unwrap();
    let program = installed_program(dir.path(), "old");
    let why = replace(&program, &dir.path().join("missing"), "aaaa").expect_err("there is no new program");
    assert!(why.contains("cannot be copied"), "{why}");
    assert_eq!(std::fs::read_to_string(&program).unwrap(), "old");
    assert!(!dir.path().join("wf-agents.new").exists());
    assert!(!dir.path().join("wf-agents.before-aaaa").exists());

    // A program kept before that cannot be removed fails the swap before the program is replaced, not after.
    let stuck = dir.path().join("wf-agents.before-stuck");
    std::fs::create_dir(&stuck).unwrap();
    std::fs::write(stuck.join("inside"), "a directory is no program").unwrap();
    let why = replace(&program, &new_program(dir.path()), "aaaa").expect_err("a kept program is stuck");
    assert!(why.contains("an older kept program cannot be removed"), "{why}");
    assert_eq!(std::fs::read_to_string(&program).unwrap(), "old");
    assert!(!dir.path().join("wf-agents.new").exists());
    std::fs::remove_dir_all(&stuck).unwrap();
    std::fs::remove_file(dir.path().join("wf-agents.before-aaaa")).unwrap();

    std::fs::write(dir.path().join("wf-agents.new"), "half a program").unwrap();
    std::fs::write(dir.path().join("wf-agents.before-aaaa"), "kept before").unwrap();
    replace(&program, &new_program(dir.path()), "aaaa").unwrap();
    assert_eq!(std::fs::read_to_string(&program).unwrap(), "new");
    assert_eq!(
        std::fs::read_to_string(dir.path().join("wf-agents.before-aaaa")).unwrap(),
        "old"
    );
}

// The commit a program says is what its `--version` ends with in parentheses.
#[test]
fn the_commit_is_what_the_version_ends_with_in_parentheses() {
    assert_eq!(commit_of("wf-agents 0.1.0 (0123abc)"), Some("0123abc"));
    assert_eq!(commit_of("wf-agents 0.1.0 (unknown)\n"), Some("unknown"));
    assert_eq!(commit_of("wf-agents 0.1.0"), None);
    assert_eq!(commit_of("wf-agents (0.1.0) built"), None);
}

/// A shell script that stands for a program: executable, and run by its path.
fn script(dir: &Path, body: &str) -> PathBuf {
    let path = dir.join("program");
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

// The tar of the artifact is unpacked by the system's `tar` into the download's own directory, and says why where it
// cannot be or holds no program.
#[test]
fn the_tar_of_the_artifact_is_unpacked_into_the_directory_of_the_download() {
    let made = tempfile::tempdir().unwrap();
    std::fs::write(made.path().join("wf-agents"), "the program").unwrap();
    std::fs::write(made.path().join("other"), "other").unwrap();
    let tar = |names: &[&str]| {
        let ran = Command::new("tar")
            .arg("-cf")
            .arg(made.path().join("made.tar"))
            .arg("-C")
            .arg(made.path())
            .args(names)
            .status()
            .unwrap();
        assert!(ran.success());
        std::fs::read(made.path().join("made.tar")).unwrap()
    };
    let into = tempfile::tempdir().unwrap();
    let program = unpack(&tar(&["wf-agents"]), into.path()).unwrap();
    assert_eq!(program, into.path().join("wf-agents"));
    assert_eq!(std::fs::read_to_string(&program).unwrap(), "the program");
    let into = tempfile::tempdir().unwrap();
    let why = unpack(&tar(&["other"]), into.path()).expect_err("the tar holds no program");
    assert!(why.contains("holds no file wf-agents"), "{why}");
    let into = tempfile::tempdir().unwrap();
    let why = unpack(b"not a tar", into.path()).expect_err("not a tar");
    assert!(why.contains("cannot be unpacked"), "{why}");
}

// What a program says to `--version` is read, and a program that cannot be run or fails says so, in a bounded list of
// what it said: the first lines and how many were left out.
#[test]
fn the_version_is_what_the_program_says() {
    let dir = tempfile::tempdir().unwrap();
    let program = script(dir.path(), "echo 'wf-agents 0.1.0 (abc123)'");
    assert_eq!(version_of(&program).unwrap(), "wf-agents 0.1.0 (abc123)");
    let program = script(dir.path(), "echo 'no' >&2; exit 3");
    assert!(version_of(&program).unwrap_err().contains("`--version` failed: no"));
    let program = script(
        dir.path(),
        "for n in $(seq 1 500); do echo \"line $n\" >&2; done; exit 3",
    );
    let why = version_of(&program).unwrap_err();
    assert!(why.contains("line 20") && !why.contains("line 21"), "{why}");
    assert!(why.contains("and 480 more left out"), "{why}");
    assert!(
        version_of(&dir.path().join("none"))
            .unwrap_err()
            .contains("cannot be run")
    );
}

// The check is run as `settings check` with the data directory and the settings alone, so that the new program checks the
// flows it carries, and its faults, on its error stream, are given as they were said; where it passes, nothing is.
#[test]
fn the_new_program_is_run_to_check_the_settings_and_the_flows_it_carries() {
    let dir = tempfile::tempdir().unwrap();
    let program = script(dir.path(), "echo \"$@\" >&2; echo 'second line' >&2; exit 1");
    let faults = check_with(&program, Path::new("/data"), Path::new("/data/install.toml")).unwrap_err();
    assert_eq!(
        faults,
        [
            "settings check --data /data --settings /data/install.toml",
            "second line"
        ]
    );
    let program = script(dir.path(), "echo 'found nothing'; exit 0");
    assert_eq!(check_with(&program, Path::new("/data"), Path::new("/s")), Ok(()));
    let program = script(dir.path(), "exit 2");
    let faults = check_with(&program, Path::new("/data"), Path::new("/s")).unwrap_err();
    assert!(faults[0].contains("said nothing"), "{faults:?}");
}

// An engine that does not answer the first requests to stop, as one just starting does not, is asked again, and the
// install goes on once it answers, the stop asked once more than it was refused. Reference: the step's own words in
// `stop_the_engine` (asked again for a short time) and acceptance 4, which refuses only where no engine ever answers.
#[test]
fn an_engine_that_answers_the_request_to_stop_late_is_asked_again_and_the_install_goes_on() {
    let outside = fake(Path::new("unused"));
    outside.stop_refusals.store(3, Ordering::SeqCst);
    let (done, said, outside) = run_with(outside, |data, released| Some(engine_holding(data, ms(30), released)));
    done.expect("the install goes through");
    let calls = outside.called();
    let stops = calls.iter().filter(|call| *call == "stop").count();
    assert_eq!(stops, 4, "{calls:?}");
    assert_eq!(*outside.at_put.lock().unwrap(), Some((true, true)));
    assert!(
        said.iter().any(|line| line.contains("the engine has ended")),
        "{said:?}"
    );
}

// A process that held the data directory and let it go while the request to stop was being asked again is gone: the
// directory is free, so the install holds it and goes on, and does not refuse in words that say a process holds it.
// Reference: acceptance 3 and 4 (the engine's end is its lock; the refusal is for a lock held), and principle
// nothing-passes-for-normal (what is said is what is so). Fails where the install refuses after the time to ask has
// passed though the lock is free.
#[test]
fn a_process_that_lets_go_of_the_directory_while_the_stop_is_asked_again_no_longer_holds_it() {
    let mut outside = fake(Path::new("unused"));
    outside.stop = Err("no engine answers".to_string());
    let (done, said, outside) = run_with(outside, |data, released| Some(engine_holding(data, ms(5), released)));
    // Both the end of the 5 ms hold and the time to ask (40 ms) come before any other event of the test.
    assert!(
        done.is_ok(),
        "the directory was free when the install refused: {done:?}; said {said:?}"
    );
    assert_eq!(*outside.at_put.lock().unwrap(), Some((true, true)));
}

// A program in place that fails to be put leaves the data directory free, so that the system's restart starts the
// engine again on the program that is still whole: the lock is not kept by the command that failed.
#[test]
fn a_program_that_cannot_be_put_in_place_leaves_the_directory_free_for_the_engine_to_start() {
    let mut outside = fake(Path::new("unused"));
    outside.put_fails = true;
    let data = tempfile::tempdir().unwrap();
    outside.data = data.path().to_path_buf();
    let said_to = &mut |_: String| {};
    let done = install(&outside, &plan(data.path()), said_to);
    let why = done.expect_err("the program cannot be put in place");
    assert!(why.contains("cannot be copied"), "{why}");
    assert!(
        lock_file(data.path()).unwrap().try_lock().is_ok(),
        "the command still holds the data directory"
    );
    assert!(
        !outside.did("started"),
        "an engine was waited for though the program was not put in place"
    );
}

// The faults the new program finds are said as a bounded list that says how many it left out, as the list of the
// rounds a stop waits for is (talk/system.rs STOP_LISTED), and never as every one of any number. Reference: principle
// a-look-brings-back-little (every command's output has a bound that a test holds and says what it left out).
#[test]
fn a_great_many_faults_are_said_in_a_bounded_list_that_says_how_many_it_left_out() {
    let mut outside = fake(Path::new("unused"));
    outside.check = Err((1..=500).map(|n| format!("fault number {n}")).collect());
    let (done, _, _) = run_with(outside, none);
    let why = done.expect_err("the installation is wrong");
    let listed = why.matches("fault number").count();
    assert!((1..=50).contains(&listed), "{listed} of 500 faults were said: {why}");
    assert!(why.contains("fault number 1"), "{why}");
    assert!(
        why.contains(&(500 - listed).to_string()),
        "the count of the faults left out ({}) is not said: {why}",
        500 - listed
    );
}

// The program the command runs as is the one it replaces, so it is replaced while it runs: a program that is running
// cannot be opened for writing (ETXTBSY on Linux), which a copy over it would do, while a rename over it does not.
// Reference: execve(2) and open(2) of the system: ETXTBSY for a file being executed and opened for writing.
// The running program is a copy of the system's bash named `wf-agents`: it says `running` once it has started, waits on
// its input, and ends with 0 only if it is still running when the test closes that input after the swap. The test
// swaps only after it has read `running`, so it waits for an event it can see and not for a time. A copy of the
// system's `sleep` does not do: a coreutils built as one program (uutils on Ubuntu) picks its utility by the path it
// was run from and checks that path as it starts, so the copy ended by itself within about a millisecond whatever
// argv[0] said, and also when the swap came within that time (research/copied-program-swapped-while-running.md). It is
// `/bin/bash` and not `/bin/sh` because macOS's `/bin/sh` starts another shell, and the program running would not be
// the copy.
#[test]
fn a_program_that_is_running_is_replaced_and_goes_on_running() {
    let dir = tempfile::tempdir().unwrap();
    let program = dir.path().join("wf-agents");
    std::fs::copy("/bin/bash", &program).expect("the system's bash is copied");
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut running = Command::new(&program)
        .args(["-c", "echo running; read -r line; exit 0"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("the program runs");
    let mut said = String::new();
    BufReader::new(running.stdout.take().unwrap())
        .read_line(&mut said)
        .expect("what the program says is read");
    assert_eq!(said, "running\n", "the program did not say it had started");
    let done = replace(&program, &new_program(dir.path()), "aaaa");
    drop(running.stdin.take());
    let status = running.wait().expect("the program is waited for");
    done.expect("a running program is replaced");
    assert!(
        status.success(),
        "the running program was ended by the swap: {status:?}"
    );
    assert_eq!(std::fs::read_to_string(&program).unwrap(), "new");
}

// The install swaps one build after another: each keeps the one it replaced, under the commit it was built from, and
// only the last is kept.
#[test]
fn two_installs_in_a_row_keep_only_the_program_the_second_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let program = installed_program(dir.path(), "first");
    let new = new_program(dir.path());
    replace(&program, &new, "first-commit").unwrap();
    std::fs::write(&new, "third").unwrap();
    replace(&program, &new, "second-commit").unwrap();
    let mut names: Vec<String> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names, ["downloaded", "wf-agents", "wf-agents.before-second-commit"]);
    assert_eq!(std::fs::read_to_string(&program).unwrap(), "third");
    assert_eq!(
        std::fs::read_to_string(dir.path().join("wf-agents.before-second-commit")).unwrap(),
        "new"
    );
}
