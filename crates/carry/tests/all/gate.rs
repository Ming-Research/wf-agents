//! The gate that keeps a machine of self-hosted runners quiet while a measurement times on it (`runner/measure-gate.sh`),
//! run as a runner runs it, on a machine of the test's own: a job is a process named `Runner.Worker` that the test starts,
//! the runners' home is a directory of the test's, and a stand-in for `pgrep` lists the test's workers alone, since the
//! machine that runs the tests runs real ones. Each job holds until the test lets it end. Linux alone: the gate reads
//! `/proc`, as the machines it is installed on have it.
//!
//! No test waits for a time. The gate's wait of a second between two looks of a measurement is a stand-in for `sleep`
//! that says it waits and returns only once the test lets it, as a clock the test moves; and a job that waits at the
//! gate is seen waiting in the system's table of locks (`/proc/locks`), which lists each lock a process waits for with
//! the process. What a test waits for it waits for up to a minute, which costs nothing once it holds.
#![cfg(target_os = "linux")]

use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::MetadataExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

/// The gate as the repository holds it.
fn gate() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../runner/measure-gate.sh")
}

/// A worker runs its job and ends with it, as a runner's does; its job is given the fifo it holds on as its fd 3.
const WORKER: &str = "#!/bin/bash\nexec 3<> \"$1\"\nshift\n\"$@\"\n";

/// The test's own workers, as `pgrep -x Runner.Worker` lists a machine's: by their name, and by the file they run. A
/// name is read with the shell's own `read`, which starts no process: only a worker costs one.
const PGREP: &str = "#!/bin/bash
for d in /proc/[0-9]*; do
  { read -r name < \"$d/comm\"; } 2> /dev/null || continue
  [ \"$name\" = Runner.Worker ] || continue
  tr '\\0' '\\n' < \"$d/cmdline\" 2> /dev/null | grep -qxF \"$WORKER\" && echo \"${d#/proc/}\"
done
exit 0
";

/// The wait between two looks of a measurement, as the gate calls `sleep`: it says that the measurement waits, and
/// returns once the test lets the job of its name go on ([`Machine::tick`]).
const SLEEP: &str = "#!/bin/bash\necho waits\nread -r _ < \"$HOME/$JOB.tick\"\n";

/// What a job does: waits at the gate as a runner's hook, then holds; holds as a job that runs; or takes the gate for
/// a measurement and holds it.
const HOOK: &str = "bash \"$GATE\"; echo started; read -r _ <&3";
const RUNNING: &str = "echo running; read -r _ <&3";
const MEASUREMENT: &str = ". \"$GATE\"; wait_for_a_quiet_machine; echo quiet; read -r _ <&3";

/// A machine of the test's own, its jobs, and every line they printed, each with the job's name.
struct Machine {
    dir: tempfile::TempDir,
    jobs: Vec<(String, Child, PathBuf)>,
    to: Sender<(String, String)>,
    came: Receiver<(String, String)>,
    said: Vec<(String, String)>,
}

fn executable(path: &Path, text: &str) {
    std::fs::write(path, text).expect("written");
    let made = Command::new("chmod").arg("+x").arg(path).status().expect("chmod runs");
    assert!(made.success());
}

fn fifo(path: &Path) {
    let made = Command::new("mkfifo").arg(path).status().expect("mkfifo runs");
    assert!(made.success());
}

impl Machine {
    fn new() -> Machine {
        let dir = tempfile::tempdir().expect("a directory");
        let bin = dir.path().join("bin");
        std::fs::create_dir_all(&bin).expect("a directory");
        executable(&bin.join("Runner.Worker"), WORKER);
        executable(&bin.join("pgrep"), PGREP);
        executable(&bin.join("sleep"), SLEEP);
        let (to, came) = channel();
        Machine {
            dir,
            jobs: Vec::new(),
            to,
            came,
            said: Vec::new(),
        }
    }

    fn home(&self) -> &Path {
        self.dir.path()
    }

    /// Starts a job of this name that does `what`.
    fn start(&mut self, name: &str, what: &str) {
        let bin = self.home().join("bin");
        let hold = self.home().join(format!("{name}.hold"));
        fifo(&hold);
        fifo(&self.home().join(format!("{name}.tick")));
        let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap_or_default());
        let mut child = Command::new(bin.join("Runner.Worker"))
            .arg(&hold)
            .args(["bash", "-c", what])
            .env("HOME", self.home())
            .env("PATH", path)
            .env("WORKER", bin.join("Runner.Worker"))
            .env("GATE", gate())
            .env("JOB", name)
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            // A group of its own, so that the job and what it started end with it.
            .process_group(0)
            .spawn()
            .expect("the worker starts");
        let out = child.stdout.take().expect("its output is piped");
        let (to, name_of) = (self.to.clone(), name.to_string());
        std::thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                let _ = to.send((name_of.clone(), line));
            }
        });
        self.jobs.push((name.to_string(), child, hold));
    }

    fn job(&mut self, name: &str) -> &mut (String, Child, PathBuf) {
        (self.jobs.iter_mut())
            .find(|(n, ..)| n == name)
            .expect("a job of that name")
    }

    /// Lets the job of this name end what it holds.
    fn let_go(&mut self, name: &str) {
        let (_, _, hold) = self.job(name);
        let mut hold = std::fs::OpenOptions::new()
            .write(true)
            .open(hold)
            .expect("its fifo opens");
        hold.write_all(b"\n").expect("written");
    }

    /// Lets the job of this name end what it holds, and waits for its worker to end, so that no look of the gate
    /// finds it after.
    fn end(&mut self, name: &str) {
        self.let_go(name);
        let (_, child, _) = self.job(name);
        let began = Instant::now();
        while child.try_wait().expect("the worker's status").is_none() {
            assert!(began.elapsed() < SOON, "the job {name} does not end");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Lets the measurement of this name, which said it waits, look again: the gate's `sleep` returns.
    fn tick(&mut self, name: &str) {
        let tick = self.home().join(format!("{name}.tick"));
        let mut tick = std::fs::OpenOptions::new()
            .write(true)
            .open(tick)
            .expect("its fifo opens");
        tick.write_all(b"\n").expect("written");
    }

    /// Ends the job of this name at once, with every process of it, as a runner that dies or a job cancelled at the
    /// hook ends: its mark at the gate is left behind.
    fn kill(&mut self, name: &str) {
        let (_, child, _) = self.job(name);
        let group = format!("-{}", child.id());
        let _ = Command::new("kill").args(["-KILL", "--", &group]).status();
        let _ = child.wait();
    }

    /// Whether the job of this name printed this line within the time given, every line printed meanwhile kept.
    fn says(&mut self, name: &str, line: &str, within: Duration) -> bool {
        let end = Instant::now() + within;
        loop {
            if (self.said.iter()).any(|(n, l)| n == name && l == line) {
                return true;
            }
            let left = end.saturating_duration_since(Instant::now());
            match self.came.recv_timeout(left) {
                Ok(said) => self.said.push(said),
                Err(_) => return false,
            }
        }
    }

    /// Whether the job of this name has printed this line so far, every line printed so far kept.
    fn said(&mut self, name: &str, line: &str) -> bool {
        self.said.extend(self.came.try_iter());
        (self.said.iter()).any(|(n, l)| n == name && l == line)
    }

    /// Waits until a process of the job of this name waits for the gate's lock, as the system's table of locks says;
    /// fails where it does not within a minute. A line of the table for a lock a process waits for is marked `->`, and
    /// names the process and the file, its device and its inode: `1: -> FLOCK ADVISORY READ <pid> <maj>:<min>:<inode> 0
    /// EOF`. The process is the job's where it is in the job's group.
    fn waits_at_the_gate(&mut self, name: &str) {
        let gate = self.home().join(".wf-agents-runner/gate");
        let (_, child, _) = self.job(name);
        let group = child.id().to_string();
        let began = Instant::now();
        loop {
            let inode = std::fs::metadata(&gate).map(|gate| gate.ino().to_string());
            let locks = std::fs::read_to_string("/proc/locks").expect("the table of locks is read");
            let waiting = (locks.lines()).any(|line| {
                let words: Vec<&str> = line.split_whitespace().collect();
                let (Some(&"->"), Some(pid), Some(file)) = (words.get(1), words.get(5), words.get(6)) else {
                    return false;
                };
                let on_the_gate = inode.as_ref().is_ok_and(|inode| file.rsplit(':').next() == Some(inode));
                // The group is the third field after the name, which is in parentheses and may hold spaces.
                let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
                let of = stat
                    .rsplit_once(") ")
                    .and_then(|(_, rest)| rest.split_whitespace().nth(2));
                on_the_gate && of == Some(group.as_str())
            });
            if waiting {
                return;
            }
            assert!(began.elapsed() < SOON, "the job {name} does not wait at the gate");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

impl Drop for Machine {
    fn drop(&mut self) {
        let names: Vec<String> = self.jobs.iter().map(|(name, ..)| name.clone()).collect();
        for name in names {
            self.kill(&name);
        }
    }
}

/// How long a test waits for what must happen: a minute, which a slow machine does not reach and which costs nothing
/// once what is waited for has happened.
const SOON: Duration = Duration::from_secs(60);

// With no measurement a job passes the hook at once; while a measurement holds the gate, a job that starts waits in the
// hook, and starts once the measurement lets the gate go. The one test of the hook.
#[test]
fn a_job_starts_at_once_with_no_measurement_and_waits_in_the_hook_while_one_holds_the_gate() {
    let mut machine = Machine::new();
    machine.start("first", HOOK);
    assert!(machine.says("first", "started", SOON), "{:?}", machine.said);
    machine.end("first");
    machine.start("measurement", MEASUREMENT);
    assert!(machine.says("measurement", "quiet", SOON), "{:?}", machine.said);
    machine.start("job", HOOK);
    machine.waits_at_the_gate("job");
    assert!(!machine.said("job", "started"), "a job starts beside a measurement");
    machine.let_go("measurement");
    assert!(machine.says("job", "started", SOON), "{:?}", machine.said);
}

// A measurement takes the gate, then waits for each job that runs on the machine to end, and for nothing else: not for
// a job waiting in the hook, not for a second measurement waiting for the gate, and not for the mark of a worker that has
// ended, which it lets go of. The second measurement times only once the first lets the gate go. The one test of what a
// measurement waits for.
#[test]
fn a_measurement_waits_for_the_jobs_that_run_and_not_for_those_that_wait_at_the_gate() {
    let mut machine = Machine::new();
    let waiting = machine.home().join(".wf-agents-runner/waiting");
    std::fs::create_dir_all(&waiting).expect("a directory");
    // No process has this pid: it is the most a pid can be, and pids are below it.
    let ended = waiting.join("4194304");
    std::fs::write(&ended, "").expect("a mark");
    machine.start("running", RUNNING);
    assert!(machine.says("running", "running", SOON), "{:?}", machine.said);
    machine.start("first", MEASUREMENT);
    // The measurement has taken the gate, looked, found the job that runs, and waits to look again.
    assert!(machine.says("first", "waits", SOON), "{:?}", machine.said);
    assert!(
        !machine.said("first", "quiet"),
        "a measurement times beside a job that runs"
    );
    machine.start("second", MEASUREMENT);
    machine.start("job", HOOK);
    machine.waits_at_the_gate("second");
    machine.waits_at_the_gate("job");
    assert!(!machine.said("job", "started"), "a job starts beside a measurement");
    // The job that ran ends, and the measurement looks again: the job and the measurement at the gate have left their
    // marks, and it waits for neither.
    machine.end("running");
    machine.tick("first");
    assert!(machine.says("first", "quiet", SOON), "{:?}", machine.said);
    assert!(!ended.exists(), "the mark of a worker that has ended is let go of");
    // The job is cancelled while it waits in the hook, and leaves its mark, which holds nothing.
    machine.kill("job");
    machine.waits_at_the_gate("second");
    assert!(!machine.said("second", "quiet"), "two measurements time together");
    machine.end("first");
    assert!(machine.says("second", "quiet", SOON), "{:?}", machine.said);
}
