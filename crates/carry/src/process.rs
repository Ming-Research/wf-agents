//! Running a program as a child in a process group of its own, so that it and everything it starts can be stopped
//! together: told to stop, the group is sent TERM, and KILL once [`STOP_WAIT`] has passed without its ending.
//!
//! However the process of the engine ends, killed, crashed or ending by itself, the programs it runs in a group of
//! their own end with it: each has a group stopper, a small shell that stops the program's group once a pipe only the
//! engine's process holds closes, and that is let go of only as the program ends with the engine there to see it
//! ([`GroupStopper`]); a program whose group stopper cannot be started is stopped at once, and its run fails. A
//! program's group may also be named in a file while it runs, with the start time of its first process, so that one
//! left running all the same, as where its group stopper was ended before the engine's process, is found and stopped
//! before the same thing is run again ([`stop_left`]), and a number the system has since given to another group is told
//! apart from it.
//!
//! A program run for what it prints, as git, `gh`, `curl` and the agents' program's short request are, runs the same
//! way ([`output_given`]): in a process group of its own, waited for until it ends, not until its pipes close, with what
//! it left in its group stopped as it ends, and its pipes read of what they hold at its end ([`Pipes::until`]). Only a
//! round's program has a group stopper and its descendants' groups noted. A place that waits for such a program in a
//! thread of its own, with no task to wait in, runs it by [`output_blocking`], which is the same run in a thread and a
//! runtime made for it, so that the program has a limit and a group there too. The engine, as it stops in order, drops
//! the run of a program waited for in a task, which kills its group; one waited for in a thread is waited for to its end
//! or its limit, since a runtime waits for the blocking task that holds it.
//!
//! A program may start what puts itself in a process group of its own, as a command line runs each command its model
//! asks for: such a group outlives a stop of the program's. So while the program runs, the groups its descendants lead
//! are noted ([`Noted`]), with the start time of each one's first process, and named in the program's file where it
//! has one; as the program ends, stopped or by itself, each noted group still there is stopped with its group, and
//! [`stop_left`] and the group stopper stop those the file names too.

use std::collections::BTreeMap;
use std::future::Future;
use std::os::fd::AsFd;
use std::path::{Path, PathBuf};
use std::process::{ExitStatus, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use rustix::io::Errno;
use rustix::process::{Pid, Signal};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWriteExt};
use tokio::process::Command;
use tokio::sync::{mpsc, oneshot};

use crate::held::Stop;
use crate::programs::Purpose;

/// How long a process group told to stop with TERM is given to end before it is killed.
pub const STOP_WAIT: Duration = Duration::from_secs(3);

/// How often the groups a running program's descendants lead are noted ([`Noted`]): reading the process table took
/// 0.02 s with 759 processes on the owner's machine (2026-11-29). The table is the whole machine's, so one listing
/// each time serves every program that runs ([`tables`]): the engine lists it about 1% of a processor, however many
/// programs run, and a group that lives two seconds or more while its program runs is noted.
const NOTE_EVERY: Duration = Duration::from_secs(2);

/// The times a run of a program keeps, and what lists the processes for it: how long a group told TERM is given before
/// it is killed, by the run and by the program's group stopper; how often the groups its descendants lead are noted;
/// how long the program's group is given, once the program has ended, to be gone before what is in it is counted as
/// left ([`ENDING`]); and the program that lists the processes as `ps` does, which notes them and counts what the
/// program left. Every run the engine makes keeps [`PACE`]; a test gives its own, so that it does not wait out the
/// engine's times, or so that a program counts its listings.
#[derive(Clone, Copy, Debug)]
struct Pace {
    stop_wait: Duration,
    note_every: Duration,
    ending: Duration,
    lister: &'static str,
}

/// The times every run the engine makes keeps, and the system's `ps`.
const PACE: Pace = Pace {
    stop_wait: STOP_WAIT,
    note_every: NOTE_EVERY,
    ending: ENDING,
    lister: "ps",
};

/// How much of the end of a command's output is kept to say what came of it, in bytes.
pub const TAIL: usize = 4000;

/// Why a run of the agents' program failed where it ended with this status and no result to read, in the words beside
/// the flows: with its command line and the end of what it said.
pub(crate) fn ended(words: &flow::agents::ProgramWords, command: &str, status: ExitStatus, said: &str) -> String {
    use std::os::unix::process::ExitStatusExt;
    match (status.code(), status.signal()) {
        (Some(code), _) => {
            let code = code.to_string();
            flow::agents::fill(
                &words.exited,
                &[("command", command), ("code", code.as_str()), ("said", said)],
            )
        }
        (None, signal) => {
            // default: a status with no exit code always carries a signal on Unix, so the empty signal text is never
            // reached.
            let signal = signal.map_or_else(String::new, |signal| signal.to_string());
            flow::agents::fill(
                &words.signal,
                &[("command", command), ("signal", signal.as_str()), ("said", said)],
            )
        }
    }
}

/// What came of running a program.
pub(crate) enum Ran {
    /// It ended by itself.
    Ended {
        status: ExitStatus,
        /// What it printed on its standard output, where its lines were not each given as they came.
        stdout: Vec<u8>,
        stderr: Vec<u8>,
        /// How many processes it left running in its group as it ended, which were stopped before its end was given.
        left: usize,
    },
    /// It was told to stop, and was stopped.
    Stopped,
}

#[derive(Debug)]
pub(crate) struct RunFailed {
    pub why: String,
    pub at: RunFailure,
}

#[derive(Debug)]
pub(crate) enum RunFailure {
    Spawn,
    Starting,
    Running,
}

/// What is done with each line of a program's standard output, without its newline, as it comes.
pub(crate) type Lines<'a> = &'a mut (dyn FnMut(&[u8]) + Send);

/// A complete input message, with the result of writing every byte returned to its sender.
pub(crate) struct Frame {
    pub bytes: Vec<u8>,
    pub written: oneshot::Sender<std::io::Result<()>>,
}

/// Runs the program, with this on its standard input where something is given, until it ends or is told to stop; or
/// says why it could not be started, or was stopped at once as no group stopper of it could be. Where `group_file` is
/// given, the program's process group is written there while it runs, and the file taken away once it has ended.
pub(crate) async fn run(
    command: Command,
    stdin: Option<Vec<u8>>,
    group_file: Option<&Path>,
    stop: &mut Stop,
) -> Result<Ran, String> {
    run_with(command, stdin.map(Given::Bytes), group_file, stop, None, None, PACE)
        .await
        .map_err(|failed| failed.why)
}

/// Runs the program as [`run`] does, each line of its standard output given to `lines` as it comes, and not kept; and
/// stops it as it is told to stop, or as `enough` is sent, which whatever reads its lines may do. An `enough` dropped
/// unsent stops nothing.
pub(crate) async fn streamed(
    command: Command,
    stdin: Option<Vec<u8>>,
    group_file: Option<&Path>,
    stop: &mut Stop,
    enough: Option<oneshot::Receiver<()>>,
    lines: Lines<'_>,
) -> Result<Ran, RunFailed> {
    run_with(
        command,
        stdin.map(Given::Bytes),
        group_file,
        stop,
        enough,
        Some(lines),
        PACE,
    )
    .await
}

pub(crate) async fn exchanging(
    command: Command,
    input: mpsc::Receiver<Frame>,
    stop: &mut Stop,
    enough: oneshot::Receiver<()>,
    lines: Lines<'_>,
) -> Result<Ran, RunFailed> {
    run_with(
        command,
        Some(Given::Frames(input)),
        None,
        stop,
        Some(enough),
        Some(lines),
        PACE,
    )
    .await
}

/// Runs the program as [`run`] and [`streamed`] do, keeping the times `pace` gives.
async fn run_with(
    mut command: Command,
    stdin: Option<Given>,
    group_file: Option<&Path>,
    stop: &mut Stop,
    enough: Option<oneshot::Receiver<()>>,
    lines: Option<Lines<'_>>,
    pace: Pace,
) -> Result<Ran, RunFailed> {
    command
        .process_group(0)
        .stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let program = crate::programs::named(command.as_std().get_program());
    let mut child = command.spawn().map_err(|e| RunFailed {
        why: format!("{program} cannot be started: {e}"),
        at: RunFailure::Spawn,
    })?;
    let group = child.id();
    // A program the engine's process could end under without stopping it is not run: it would spend and change its
    // worktree where nothing guards, counts or stops it.
    let stopper = match (group.map(|group| GroupStopper::of(group, group_file, pace.stop_wait))).transpose() {
        Ok(stopper) => stopper,
        Err(why) => {
            // The program and its group are killed by the system's calls, which need no program started, as none can
            // be where the process table is full.
            // default: a child that has ended already is no fault, and the run fails just below saying why.
            let _ = child.start_kill();
            if let Some(group) = group {
                signal(group, Signal::KILL).await;
            }
            // default: the child was stopped as it began, and its wait only reaps it; the run fails saying why.
            let _ = child.wait().await;
            return Err(RunFailed {
                why: format!("{program} was stopped as it began: {why}"),
                at: RunFailure::Starting,
            });
        }
    };
    let mut noted = Noted::default();
    if let (Some(file), Some(group)) = (group_file, group) {
        match written_down(file, group).await {
            Ok(head) => noted.file = Some((file.to_path_buf(), head)),
            Err(why) => {
                // A group not written down is not stopped after a stop of the engine (see [`stop_left`]), and nothing
                // counts or stops what the program starts: so it is not run on.
                signal(group, Signal::KILL).await;
                // default: the child is killed after the stop took too long, and the wait only reaps it; the run is
                // told as stopped.
                let _ = child.start_kill();
                // default: the child is killed after the stop took too long, and the wait only reaps it; the run is
                // told as stopped.
                let _ = child.wait().await;
                if let Some(stopper) = stopper {
                    stopper.let_go().await;
                }
                return Err(RunFailed {
                    why: format!(
                        "{program} was stopped as it began, as its group {group} could not be written down, which a stop of the engine would leave it running by: {why}"
                    ),
                    at: RunFailure::Starting,
                });
            }
        }
    }
    let noted = Mutex::new(noted);
    let ran = wait(
        child, stdin, group, stopper, &program, stop, enough, lines, &noted, pace,
    )
    .await;
    if let Some(file) = group_file {
        // default: the group file is taken away after the run, and one that is not there is what is wanted.
        let _ = tokio::fs::remove_file(file).await;
    }
    ran.map_err(|why| RunFailed {
        why,
        at: RunFailure::Running,
    })
}

/// Writes the group and the time its first process started into the file, which [`stop_left`] reads, and gives what it
/// wrote; or why it cannot be written.
async fn written_down(file: &Path, group: u32) -> Result<String, String> {
    let Some(started) = started(group).await? else {
        return Err(format!("`ps` knows no process {group}, so its start cannot be read"));
    };
    if let Some(dir) = file.parent() {
        tokio::fs::create_dir_all(dir)
            .await
            .map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let head = format!("{group}\n{started}\n");
    (tokio::fs::write(file, &head).await).map_err(|e| format!("{}: {e}", file.display()))?;
    Ok(head)
}

/// How much of a pipe is read at one time.
const CHUNK: usize = 8192;

/// The most a pipe is read of, once the program that wrote it has ended ([`Pipes::until`]): what the program wrote and
/// nobody had read is in the pipe's buffer, which holds no more than the system's largest pipe buffer (1 MiB by
/// default on Linux), so more than this is written by something other than the program.
const DRAIN_LIMIT: usize = 1 << 20;

/// What came of one pipe of a program, as it came: the bytes kept, or each line given on as it ended, and whether the
/// pipe ended or failed.
struct Taken<'a> {
    /// What was read, where no line is given on.
    kept: Vec<u8>,
    lines: Option<Lines<'a>>,
    /// The bytes after the last line break, where lines are given on: the line that is not yet whole.
    partial: Vec<u8>,
    /// Whether the pipe ended: nothing more will come of it.
    closed: bool,
    /// Why the pipe could not be read, where it could not.
    failed: Option<String>,
}

impl<'a> Taken<'a> {
    /// A pipe that is there, or one that is not, which has ended before it began.
    fn new(lines: Option<Lines<'a>>, there: bool) -> Self {
        Taken {
            kept: Vec::new(),
            lines,
            partial: Vec::new(),
            closed: !there,
            failed: None,
        }
    }

    /// Takes bytes that came: kept whole, or each line they end given on without its line break.
    fn take(&mut self, bytes: &[u8]) {
        let Some(lines) = &mut self.lines else {
            self.kept.extend_from_slice(bytes);
            return;
        };
        self.partial.extend_from_slice(bytes);
        let mut from = 0;
        while let Some(at) = self.partial[from..].iter().position(|byte| *byte == b'\n') {
            lines(&self.partial[from..from + at]);
            from += at + 1;
        }
        self.partial.drain(..from);
    }

    /// Gives on the last line, which a program may end without a line break, as the pipe will give no more.
    fn finish(&mut self) {
        if let Some(lines) = &mut self.lines
            && !self.partial.is_empty()
        {
            lines(&self.partial);
            self.partial.clear();
        }
    }
}

/// Reads the pipe, as it comes, until it ends or fails.
async fn pull(pipe: &mut (impl AsyncRead + Unpin), taken: &mut Taken<'_>) {
    let mut chunk = vec![0; CHUNK];
    loop {
        match pipe.read(&mut chunk).await {
            Ok(0) => {
                taken.closed = true;
                return;
            }
            Ok(read) => taken.take(&chunk[..read]),
            Err(why) => {
                taken.failed = Some(why.to_string());
                return;
            }
        }
    }
}

/// [`pull`] of the pipe where there is one.
async fn pull_from(pipe: &mut Option<impl AsyncRead + Unpin>, taken: &mut Taken<'_>) {
    if let Some(pipe) = pipe {
        pull(pipe, taken).await;
    }
}

/// Takes what the pipe holds now, by the system's non-blocking read of its descriptor, which tokio has set so: until
/// it would wait, it ended, or [`DRAIN_LIMIT`] is read. It does not depend on the runtime's driver having reported the
/// bytes, which it reports at its own turns, not as they are written.
fn drain(pipe: &impl AsFd, taken: &mut Taken<'_>) {
    if taken.closed || taken.failed.is_some() {
        return;
    }
    let mut file = match pipe.as_fd().try_clone_to_owned() {
        Ok(owned) => std::fs::File::from(owned),
        Err(why) => {
            taken.failed = Some(why.to_string());
            return;
        }
    };
    let mut chunk = vec![0; CHUNK];
    let mut read_all = 0;
    while read_all < DRAIN_LIMIT {
        match std::io::Read::read(&mut file, &mut chunk) {
            Ok(0) => {
                taken.closed = true;
                return;
            }
            Ok(read) => {
                read_all += read;
                taken.take(&chunk[..read]);
            }
            Err(why) if why.kind() == std::io::ErrorKind::WouldBlock => return,
            Err(why) if why.kind() == std::io::ErrorKind::Interrupted => {}
            Err(why) => {
                taken.failed = Some(why.to_string());
                return;
            }
        }
    }
}

/// What a program is given on its standard input: bytes the engine holds, or a file, which is copied to the pipe a
/// buffer at a time as the program reads, so that the engine holds no more of it than that.
enum Given {
    Bytes(Vec<u8>),
    File(tokio::fs::File),
    /// Messages that come one at a time while the program runs.
    Frames(mpsc::Receiver<Frame>),
}

/// Writes what the program is given on its standard input, and closes the pipe once written, which tells the program
/// it has all of it, unless it is to be kept open. A file that cannot be read to its end is said in `unread`: the program
/// has been given part of it, and no run that ends is to be taken for one that had all.
async fn push(stdin: &mut Option<(tokio::process::ChildStdin, Given)>, keep: bool, unreadable: &mut Option<String>) {
    if let Some((pipe, given)) = stdin.as_mut() {
        match given {
            // default: a program that ends before it reads all of its input closes the pipe, which is its own to do.
            Given::Bytes(bytes) => drop(pipe.write_all(&bytes[..]).await),
            Given::File(file) => {
                let mut buffer = vec![0u8; 64 << 10];
                loop {
                    match file.read(&mut buffer).await {
                        Ok(0) => break,
                        Ok(read) => {
                            // default: a program that ends before it reads all of its input closes the pipe, which is
                            // its own to do.
                            if pipe.write_all(&buffer[..read]).await.is_err() {
                                break;
                            }
                        }
                        Err(e) => {
                            *unreadable = Some(e.to_string());
                            break;
                        }
                    }
                }
            }
            Given::Frames(frames) => {
                while let Some(frame) = frames.recv().await {
                    let result = pipe.write_all(&frame.bytes).await;
                    let ended = result.is_err();
                    // The sender can already have stopped the exchange.
                    // default: A sender that stopped its exchange no longer waits for this report.
                    let _ = frame.written.send(result);
                    if ended {
                        break;
                    }
                }
            }
        }
    }
    if !keep {
        *stdin = None;
    }
}

/// The pipes of a program, and what came of them.
struct Pipes<'a> {
    stdin: Option<(tokio::process::ChildStdin, Given)>,
    /// Whether the pipe of the standard input is kept open once what the program is given is written.
    keep_input: bool,
    /// Why the file the program was given could not be read to its end, where it could not.
    unreadable: Option<String>,
    stdout: Option<tokio::process::ChildStdout>,
    stderr: Option<tokio::process::ChildStderr>,
    out: Taken<'a>,
    err: Taken<'static>,
}

impl<'a> Pipes<'a> {
    /// The pipes of the child, which is given `stdin` where there is some, and whose standard output is given on a line
    /// at a time to `lines` where they are given.
    fn of(child: &mut tokio::process::Child, stdin: Option<Given>, lines: Option<Lines<'a>>) -> Self {
        let (stdout, stderr) = (child.stdout.take(), child.stderr.take());
        Pipes {
            stdin: stdin.zip(child.stdin.take()).map(|(given, pipe)| (pipe, given)),
            keep_input: false,
            unreadable: None,
            out: Taken::new(lines, stdout.is_some()),
            err: Taken::new(None, stderr.is_some()),
            stdout,
            stderr,
        }
    }

    /// Waits for `ended`, which says the program has ended and what it left is stopped, writing its input and reading its
    /// output beside it, so that neither pipe fills while the program runs. Then takes of the pipes what they hold, and
    /// no more: the program has ended, so all it wrote is in them, and a process outside its group that holds a pipe
    /// open keeps it from ending for as long as it lives, which no wait for its end tells (it is said in the log).
    async fn until<E>(&mut self, program: &str, ended: impl Future<Output = Result<E, String>>) -> Result<E, String> {
        let Pipes {
            stdin,
            keep_input,
            unreadable,
            stdout,
            stderr,
            out,
            err,
        } = self;
        let ended = {
            let reading = async {
                tokio::join!(
                    push(stdin, *keep_input, unreadable),
                    pull_from(stdout, out),
                    pull_from(stderr, err)
                );
                std::future::pending::<()>().await;
            };
            tokio::select! {
                ended = ended => ended,
                () = reading => unreachable!("the reading goes on until the program has ended"),
            }
        }?;
        if let Some(pipe) = stdout.as_ref() {
            drain(pipe, out);
        }
        if let Some(pipe) = stderr.as_ref() {
            drain(pipe, err);
        }
        out.finish();
        err.finish();
        if !(out.closed && err.closed) {
            engine_log::say!(
                "{program} ended while a process outside its group holds its output open: its output was taken as it was at its end"
            );
        }
        Ok(ended)
    }

    /// What the program printed on its standard output and on its standard error. Where its standard output could not be
    /// read, why; where its standard error could not be read to its end, what was read, and why it is no more.
    fn into_kept(self, program: &str) -> Result<(Vec<u8>, Vec<u8>), String> {
        if let Some(why) = &self.unreadable {
            return Err(format!(
                "the file {program} was given could not be read to its end: {why}"
            ));
        }
        if let Some(why) = &self.out.failed {
            return Err(format!("{program}'s output could not be read: {why}"));
        }
        let mut err = self.err.kept;
        if let Some(why) = &self.err.failed {
            err.extend_from_slice(format!("\n(the standard error could not be read to its end: {why})").as_bytes());
        }
        Ok((self.out.kept, err))
    }
}

/// How many processes a program that has ended left in its group, which are stopped; where it has a group.
async fn left_in(group: Option<u32>, program: &str, pace: Pace) -> Result<usize, String> {
    match group {
        Some(group) => (stop_what_is_left(group, pace).await).map_err(|why| format!("{program}: {why}")),
        None => Ok(0),
    }
}

/// Waits for the child to end, writing its input and reading its output, each line of it given to `lines` where
/// they are given, or stops its group once told to. The child's end is waited for beside the reading of its output,
/// which what it left running in its group may hold open: once the child has ended, what it left is stopped, as a stop
/// does, and counted ([`stop_what_is_left`]), since nobody reads what that does once the program has ended. Then the
/// group stopper is let go of, and the pipes are read of what they hold, which is all the program wrote
/// ([`Pipes::until`]). The child is reaped as it ends, which leaves its group's number to what it left: the system
/// gives a group's number to no other process while the group has one, so what is stopped is what the program left.
/// Dropped with this before the group stopper is let go of, as when the runtime of a process of the engine that ends by
/// itself drops the round, the group stopper stops the group.
#[allow(clippy::too_many_arguments)]
async fn wait(
    mut child: tokio::process::Child,
    stdin: Option<Given>,
    group: Option<u32>,
    stopper: Option<GroupStopper>,
    program: &str,
    stop: &mut Stop,
    enough: Option<oneshot::Receiver<()>>,
    lines: Option<Lines<'_>>,
    noted: &Mutex<Noted>,
    pace: Pace,
) -> Result<Ran, String> {
    // An `enough` sent stops the program as a stop does; one dropped unsent, or none, never comes.
    let got_enough = async {
        let sent = match enough {
            Some(enough) => enough.await.is_ok(),
            None => false,
        };
        if !sent {
            std::future::pending::<()>().await;
        }
    };
    // The input is written beside the reading of the output, so that a child that writes before it has read all does
    // not wait on a pipe nobody empties; the standard error is read beside, so that neither pipe fills while the
    // other is read.
    let mut pipes = Pipes::of(&mut child, stdin, lines);
    // Once the program has ended and what it left is stopped, its group holds nothing, and its number may be another's:
    // a stop told then signals nothing.
    let left_stopped = AtomicBool::new(false);
    let ended = async {
        // The groups its descendants lead are noted while it runs, which nothing tells once it has ended: what it
        // started is then the system's child, no longer its.
        let noting = async {
            let Some(group) = group else {
                return std::future::pending::<()>().await;
            };
            // Where no thread can be started to list the processes, it is tried again at the next time.
            let mut listings = loop {
                match tables(pace) {
                    Ok(listings) => break listings,
                    Err(why) => {
                        noting_said(program, Err(why));
                        tokio::time::sleep(pace.note_every).await;
                    }
                }
            };
            // A listing is sent at each time, and taken here once: a program that misses one, its noting still under
            // way, takes the latest at the next.
            while listings.changed().await.is_ok() {
                let table = listings.borrow_and_update().clone();
                if let Some(table) = table {
                    noting_said(program, noted_in(group, noted, &table).await);
                }
            }
            std::future::pending::<()>().await
        };
        let status = tokio::select! {
            status = child.wait() => status,
            // default: the noting has no value to drop, as it goes on until the program ends.
            _ = noting => unreachable!("the noting goes on until the program ends"),
        };
        let status = status.map_err(|e| format!("{program} could not be waited for: {e}"))?;
        let mut left = left_in(group, program, pace).await?;
        let groups = locked(noted).groups.clone();
        left += (stop_noted(&groups, pace.stop_wait).await).map_err(|why| format!("{program}: {why}"))?;
        left_stopped.store(true, Ordering::Relaxed);
        if let Some(stopper) = stopper {
            stopper.let_go().await;
        }
        Ok::<_, String>((status, left))
    };
    let output = async {
        let (status, left) = pipes.until(program, ended).await?;
        if left > 0 {
            engine_log::say!("{program} left {left} processes running in its group as it ended, which were stopped");
        }
        let (stdout, stderr) = pipes.into_kept(program)?;
        Ok::<_, String>((status, stdout, stderr, left))
    };
    tokio::pin!(output);
    tokio::select! {
        output = &mut output => {
            let (status, stdout, stderr, left) = output?;
            Ok(Ran::Ended { status, stdout, stderr, left })
        }
        () = async { tokio::select! { () = stop.told() => {}, () = got_enough => {} } } => {
            if let Some(group) = group
                && !left_stopped.load(Ordering::Relaxed)
            {
                // What its descendants lead now is noted while it still runs, and stopped with it.
                noting_said(program, note(group, noted, pace.lister).await);
                let groups = locked(noted).groups.clone();
                for noted in groups.keys() {
                    signal(*noted, Signal::TERM).await;
                }
                signal(group, Signal::TERM).await;
                if tokio::time::timeout(pace.stop_wait, &mut output).await.is_err() {
                    if !left_stopped.load(Ordering::Relaxed) {
                        signal(group, Signal::KILL).await;
                    }
                    // default: the output is waited for after the kill so that nothing is left running, and the round
                    // ends by the stop.
                    let _ = output.await;
                }
            }
            Ok(Ran::Stopped)
        }
    }
}

/// What a program's group stopper runs, the group being `$1`, the wait `$2` and the program's file `$3`, where it has
/// one: it waits for its standard input to close, then stops the group as a stop does, TERM and then KILL, and with it
/// each group the file notes whose first process started when the file says ([`Noted`]).
const STOPPER_SCRIPT: &str = r#"read -r line
groups=$(tail -n +3 "$3" 2>/dev/null | while read -r group started; do
    [ "$(ps -o lstart= -p "$group" 2>/dev/null | xargs)" = "$started" ] && echo "$group"
done)
kill -s TERM -- "-$1"
for group in $groups; do kill -s TERM -- "-$group"; done
sleep "$2"
kill -s KILL -- "-$1"
for group in $groups; do kill -s KILL -- "-$group"; done"#;

/// The process groups a running program's descendants lead, other than its own, each by its number with the start time
/// of its first process as `ps -o lstart=` prints it: noted as often as the run's [`Pace`] says while the program runs,
/// and before a stop; and, where the program has a file, named there after its own group, one a line, as
/// `<group> <started>`.
#[derive(Default)]
struct Noted {
    /// The program's file, and what it holds of the program's own group.
    file: Option<(PathBuf, String)>,
    groups: BTreeMap<u32, String>,
}

/// What a lock holds, whole whatever panicked while it was held: each change is one insert.
fn locked<T>(lock: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    // default: a panic while the lock was held leaves what it holds whole, since each change of it is one insert.
    lock.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Says on the engine's standard error why the groups a program's descendants lead could not be noted, where they could
/// not: those noted before are stopped all the same, and a noting while the program still runs notes what this one
/// missed.
fn noting_said(program: &str, noted: Result<(), String>) {
    if let Err(why) = noted {
        engine_log::say!("{program}: the process groups its descendants lead could not be noted: {why}");
    }
}

/// The process table as `lister`, which prints as `ps` does, lists it: each process, its parent, its group and when it
/// started; or why it cannot be listed or read.
type Table = Result<Vec<(u32, u32, u32, String)>, String>;

/// The arguments the process table is listed with.
const TABLE: [&str; 3] = ["-A", "-o", "pid=,ppid=,pgid=,lstart="];

/// The process table as `listed`, the output of `lister` given [`TABLE`], says it.
fn table_of(lister: &str, listed: Option<String>) -> Table {
    let mut rows: Vec<(u32, u32, u32, String)> = Vec::new();
    // default: a lister that ends with 1 and prints nothing says no process, as `ps` does, and lists none.
    let listed = listed.unwrap_or_default();
    for line in listed.lines().filter(|line| !line.trim().is_empty()) {
        let mut words = line.split_whitespace();
        let numbers: Result<Vec<u32>, _> = words.by_ref().take(3).map(str::parse::<u32>).collect();
        let (Ok(Ok([pid, ppid, pgid])), started) = (numbers.map(<[u32; 3]>::try_from), words.collect::<Vec<_>>())
        else {
            return Err(format!(
                "`{lister}` said a line that is no process, its parent, its group and its start: {line}"
            ));
        };
        rows.push((pid, ppid, pgid, started.join(" ")));
    }
    Ok(rows)
}

/// The latest listing of the process table each running program of one pace is sent: none until the first is made.
type Listed = Option<std::sync::Arc<Table>>;

/// What sends each pace's listings, by the time between them and the program that lists, while a program of that pace
/// runs.
static LISTERS: Mutex<BTreeMap<(Duration, &'static str), tokio::sync::watch::Sender<Listed>>> =
    Mutex::new(BTreeMap::new());

/// The listings of the process table a running program of this pace is sent, one each [`Pace::note_every`]: one thread
/// lists the table at each time for every program of the pace that runs, since the table is the whole machine's, and
/// sends it to each. The thread is started with the first program and ends at the first time after the last has ended.
/// A program is sent its first listing at the next time, within a pace of its start, and each after a pace and the
/// listing's own time, as before; why, where no thread can be started to list them.
fn tables(pace: Pace) -> Result<tokio::sync::watch::Receiver<Listed>, String> {
    let key = (pace.note_every, pace.lister);
    let mut listers = locked(&LISTERS);
    if let Some(sender) = listers.get(&key) {
        return Ok(sender.subscribe());
    }
    let (sender, receiver) = tokio::sync::watch::channel(None);
    let sending = sender.clone();
    (std::thread::Builder::new().name("process table".to_string()))
        .spawn(move || list_each(key, sending))
        .map_err(|e| format!("no thread could be started to list the process table: {e}"))?;
    listers.insert(key, sender);
    Ok(receiver)
}

/// How long a listing of the process table is given before it is given up and its program killed: a listing takes tens
/// of milliseconds, so one that has not ended in this long will not, and the next time lists the table again.
const LIST_WAIT: Duration = Duration::from_secs(10);

/// Lists the process table each `every` with `lister`, and sends it, until no program of the pace runs. A listing that
/// fails, or does not end within [`LIST_WAIT`], is said once on the engine's standard error, for every program that
/// runs, and nothing is sent: each program's noting goes on from the next listing.
fn list_each((every, lister): (Duration, &'static str), sender: tokio::sync::watch::Sender<Listed>) {
    loop {
        std::thread::sleep(every);
        {
            let mut listers = locked(&LISTERS);
            if sender.receiver_count() == 0 {
                listers.remove(&(every, lister));
                return;
            }
        }
        match listed_within(lister, LIST_WAIT) {
            Ok(rows) => {
                sender.send_replace(Some(std::sync::Arc::new(Ok(rows))));
            }
            Err(why) => engine_log::say!("the process groups the programs' descendants lead could not be noted: {why}"),
        }
    }
}

/// The process table as `lister` lists it, within `limit`; why where it cannot be run or fails, or where it has not
/// ended once `limit` has passed, when it is killed.
fn listed_within(lister: &str, limit: Duration) -> Table {
    let mut child = (crate::programs::command_std(Purpose::ProcessTable(lister)).args(TABLE))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("{lister} could not be run: {e}"))?;
    let mut pipe = (child.stdout.take()).ok_or_else(|| format!("{lister}'s output could not be taken"))?;
    // Read beside the wait, so that a listing longer than a pipe holds does not wait on a pipe nobody empties.
    let reading = std::thread::spawn(move || {
        let mut out = Vec::new();
        std::io::Read::read_to_end(&mut pipe, &mut out).map(|_| out)
    });
    let until = std::time::Instant::now() + limit;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if std::time::Instant::now() < until => std::thread::sleep(Duration::from_millis(1)),
            Ok(None) => {
                // default: a listing given up is killed and reaped as well as can be, and its failure is said below.
                let _ = child.kill();
                // default: as above, the wait only reaps the listing given up.
                let _ = child.wait();
                return Err(format!(
                    "{lister} did not list the processes within {} seconds, and was killed",
                    limit.as_secs()
                ));
            }
            Err(e) => return Err(format!("{lister} could not be waited for: {e}")),
        }
    };
    let stdout = match reading.join() {
        Ok(Ok(out)) => out,
        Ok(Err(e)) => return Err(format!("{lister}'s output could not be read: {e}")),
        Err(_) => return Err(format!("the reading of {lister}'s output ended in a panic")),
    };
    let shown = std::process::Output {
        status,
        stdout,
        stderr: Vec::new(),
    };
    table_of(lister, ps_said(lister, &shown)?)
}

/// Notes each process group a descendant of the program, the first process of its group `program`, leads, other than
/// the program's own, as the process table now says, listed by `lister`: see [`noted_in`]. Why, where the process table
/// cannot be listed or read, or the file cannot be written.
async fn note(program: u32, noted: &Mutex<Noted>, lister: &str) -> Result<(), String> {
    let table = table_of(lister, ps_of(Purpose::ProcessTable(lister), &TABLE).await?);
    noted_in(program, noted, &table).await
}

/// Notes each process group a descendant of the program, the first process of its group `program`, leads, other than
/// the program's own, as this listing of the process table says; and writes them in the program's file where one is
/// new, whole or not at all. Why, where the table could not be listed or read, or the file cannot be written.
async fn noted_in(program: u32, noted: &Mutex<Noted>, table: &Table) -> Result<(), String> {
    let rows = table.as_ref().map_err(Clone::clone)?;
    let mut descendants = vec![program];
    let mut at = 0;
    while at < descendants.len() {
        let parent = descendants[at];
        descendants.extend(
            rows.iter()
                .filter(|row| row.1 == parent && row.0 != parent)
                .map(|row| row.0),
        );
        at += 1;
    }
    let led: Vec<(u32, String)> = (rows.iter())
        .filter(|(pid, _, pgid, _)| pid == pgid && *pgid != program && descendants.contains(pid))
        .map(|(pid, _, _, started)| (*pid, started.clone()))
        .collect();
    let written = {
        let mut noted = locked(noted);
        let mut new = false;
        for (group, started) in led {
            new |= noted.groups.insert(group, started).is_none();
        }
        let lines: String = (noted.groups.iter())
            .map(|(group, started)| format!("{group} {started}\n"))
            .collect();
        (noted.file.clone())
            .filter(|_| new)
            .map(|(file, head)| (file, format!("{head}{lines}")))
    };
    if let Some((file, text)) = written {
        let part = file.with_extension("part");
        (tokio::fs::write(&part, text).await).map_err(|e| format!("{}: {e}", part.display()))?;
        (tokio::fs::rename(&part, &file).await).map_err(|e| format!("{}: {e}", file.display()))?;
    }
    Ok(())
}

/// Stops each noted group that is still the one noted: TERM, then KILL once `stop_wait` has passed with any of them
/// left. Gives how many processes they held. A group is the one noted where its first process is alive and started
/// when noted, or where that process is gone and the group still has processes, whose number the system gives no
/// other group while it has. Why, where the system cannot tell of a group whether it is the one noted, which is then
/// left, or whether those stopped are gone: each group told to be the one noted is stopped all the same.
async fn stop_noted(groups: &BTreeMap<u32, String>, stop_wait: Duration) -> Result<usize, String> {
    let mut ours = Vec::new();
    let mut left = 0;
    let mut untold = None;
    for (group, noted) in groups {
        let told = async {
            let held = members(*group).await?.len();
            let same = match started(*group).await? {
                Some(started) => started == *noted,
                None => held > 0,
            };
            Ok::<_, String>((same && held > 0).then_some(held))
        };
        match told.await {
            Ok(Some(held)) => {
                ours.push(*group);
                left += held;
            }
            Ok(None) => {}
            Err(why) => {
                untold.get_or_insert_with(|| {
                    format!(
                        "whether the process group {group} is the one noted could not be told, so it is left: {why}"
                    )
                });
            }
        }
    }
    let unseen = stopped(&ours, stop_wait).await.err();
    match untold.or(unseen) {
        Some(why) => Err(why),
        None => Ok(left),
    }
}

/// What stops a program's process group as the process of the engine that runs it ends, however it ends. The group is
/// out of reach of the terminal's signals, and no handler of the engine's sees a crash or a `kill -9`: so a small shell
/// waits on a pipe that only the engine's process holds, which closes as that process ends, and then stops the group.
/// It is in a process group of its own, so that the terminal's signals do not end it first. Only let go of, as the
/// program has ended and what it left is stopped with the engine there to see it, does it end without touching the
/// group: dropped otherwise, as the rounds are when the runtime of a process of the engine that ends by itself is
/// dropped, it closes its pipe as well, and the shell stops the group; the runtime reaps it while the engine's process
/// runs, and the system once that process has ended.
struct GroupStopper(tokio::process::Child);

impl GroupStopper {
    /// The group stopper of the group, and of the groups the program's file notes where it has one, which gives a group
    /// it tells TERM `stop_wait` before it kills it; or why no shell could be started for it.
    fn of(group: u32, file: Option<&Path>, stop_wait: Duration) -> Result<GroupStopper, String> {
        let mut command = crate::programs::command(Purpose::GroupStopper);
        let wait = seconds(stop_wait);
        // default: a program with no file gives the shell an empty name, of which `tail` reads no groups, and it stops
        // the program's own group alone.
        let file = file.map(|file| file.display().to_string()).unwrap_or_default();
        (command.args(["-c", STOPPER_SCRIPT, "group-stopper", &group.to_string(), &wait, &file]))
            .process_group(0)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        (command.spawn())
            .map(GroupStopper)
            .map_err(|e| format!("no group stopper of its process group could be started: {e}"))
    }

    /// Lets the group stopper go: the shell is killed while its pipe is still open, since only the pipe closing makes
    /// it stop the group, and waited for.
    async fn let_go(mut self) {
        // default: killing a shell that has already ended is no fault and nothing more is to be done with it.
        let _ = self.0.kill().await;
    }
}

/// A time as `sleep` takes it, in seconds: whole seconds as a whole number, and a part of one as a decimal.
fn seconds(time: Duration) -> String {
    time.as_secs_f64().to_string()
}

/// Stops the process group the file names, where one was left running by a process of the engine that ended: TERM,
/// then KILL once [`STOP_WAIT`] has passed with any of it left; and takes the file away. The group is ours, and
/// signalled, only where its first process is alive and started when the file says, or where it is gone and a process
/// left in the group works in `dir`, the round's worktree: what a program started, a build or its tests, outlives it in
/// its group. Otherwise the number now names another group, after a restart of the machine or numbers that came
/// round again, and nothing is signalled; nor is the engine's own group ever. Each group the file notes after the
/// program's own, which a descendant of the program led ([`Noted`]), is stopped too where it is still the one noted.
/// Why, where the file cannot be read, or the system cannot tell whether a group is ours or whether it is gone: what the
/// file names is then left running, and the file stays but where it names no group at all, or notes a line that is no
/// group, which no look would mend.
pub(crate) async fn stop_left(file: &Path, dir: &Path) -> Result<(), String> {
    let text = match tokio::fs::read_to_string(file).await {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => {
            return Err(format!(
                "{} could not be read, so what it names is left running: {e}",
                file.display()
            ));
        }
    };
    let mut lines = text.lines();
    // default: a file that names no group is refused just below.
    let group = lines.next().and_then(|line| line.trim().parse::<u32>().ok());
    // default: a file with no second line wrote no start of the group, which is then compared as empty.
    let written = lines.next().unwrap_or_default().trim().to_string();
    let Some(group) = group else {
        // default: the file is taken away after the failure is said, and one that is not there is what is wanted.
        let _ = tokio::fs::remove_file(file).await;
        return Err(format!(
            "{} named no process group, so it stopped nothing, and it is taken away",
            file.display()
        ));
    };
    let engine = own_group();
    let mut noted = BTreeMap::new();
    let mut garbled = None;
    for line in lines.filter(|line| !line.trim().is_empty()) {
        match (line.trim().split_once(' ')).map(|(led, started)| (led.parse::<u32>(), started)) {
            Some((Ok(led), started)) => {
                if led != 0 && led != engine {
                    noted.insert(led, started.to_string());
                }
            }
            Some((Err(e), _)) => {
                garbled.get_or_insert_with(|| format!("{line}: {e}"));
            }
            None => {
                garbled.get_or_insert_with(|| line.to_string());
            }
        }
    }
    let descendants = stop_noted(&noted, STOP_WAIT).await;
    if ours(group, &written, dir).await? {
        stopped(&[group], STOP_WAIT).await?;
    }
    descendants?;
    // default: the group is stopped, so its file is taken away, and one that is not there is what is wanted.
    let _ = tokio::fs::remove_file(file).await;
    match garbled {
        Some(line) => Err(format!(
            "{} noted a line that is no process group and its start, which stopped nothing, and it is taken away: {line}",
            file.display()
        )),
        None => Ok(()),
    }
}

/// Stops what is left running in the group of a program that has ended and been reaped: TERM, then KILL once the
/// pace's stop's wait has passed with any of it left. Gives how many processes were left, or why that could not be
/// counted: what is left is stopped all the same, which finding out needs no listing of the system's processes. Whether
/// anything is left is asked first of the system ([`alive`]), and the processes are listed with the pace's lister
/// only where the group is still there once the pace's [`ENDING`] has passed: most programs leave nothing, a group
/// whose last processes ended with the program is gone within it, and the listing starts a program. Where both the
/// look and the listing fail, both are said.
async fn stop_what_is_left(group: u32, pace: Pace) -> Result<usize, String> {
    let any = alive(group).await;
    if any == Ok(false) || (any == Ok(true) && gone_within(pace.ending, || alive(group)).await == Ok(true)) {
        return Ok(0);
    }
    let counted = listing(pace.lister, group).await.map(|members| members.len());
    if counted == Ok(0) {
        return Ok(0);
    }
    if let (Err(look), Err(listed)) = (&any, &counted) {
        return Err(format!("{look}; and {listed}"));
    }
    stopped(&[group], pace.stop_wait).await?;
    counted
}

/// How long a program's group is given, once the program has ended and been reaped, to be gone before what is in it is
/// counted as left and stopped. A process of the group that ended with the program, and that the system has not yet
/// reaped, keeps the group there for a little while: such a group was gone within 0.4 ms of the program's end, at the
/// most, in 699 ends of programs measured, and this is more than ten times that. The look takes no program, where a
/// listing of the processes starts one. A process really left waits this much more for its stop.
const ENDING: Duration = Duration::from_millis(5);

/// How long after TERM a stopped group is first looked at: most groups end within a few milliseconds of it.
const FIRST_LOOK: Duration = Duration::from_millis(1);

/// The longest time between two looks at a stopped group: each look comes twice as long after the one before it, from
/// [`FIRST_LOOK`], up to this, so that a group that ends at once is seen within a few milliseconds, and one that takes
/// long is looked at no more often than this.
const LOOKS_APART: Duration = Duration::from_millis(100);

/// Stops the groups: TERM, then KILL to each where any of them is left once `stop_wait` has passed, or where whether any
/// is left cannot be told, which is then why. None given stops nothing.
async fn stopped(groups: &[u32], stop_wait: Duration) -> Result<(), String> {
    if groups.is_empty() {
        return Ok(());
    }
    for group in groups {
        if let Some(why) = signal(*group, Signal::TERM).await {
            engine_log::say!("{why}");
        }
    }
    let gone = gone_within(stop_wait, move || async move {
        let mut any = false;
        for group in groups {
            any |= alive(*group).await?;
        }
        Ok(any)
    })
    .await;
    if gone != Ok(true) {
        for group in groups {
            signal(*group, Signal::KILL).await;
        }
    }
    gone.map(|_| ())
}

/// Whether what `left` looks at is gone within `stop_wait`: it is looked at [`FIRST_LOOK`] from now, and then each time
/// twice as long after the look before, but never more than [`LOOKS_APART`] after it. False where the wait passed with
/// it left; why where a look failed.
async fn gone_within<F, Looked>(stop_wait: Duration, mut left: F) -> Result<bool, String>
where
    F: FnMut() -> Looked,
    Looked: std::future::Future<Output = Result<bool, String>>,
{
    let looking = async {
        let mut apart = FIRST_LOOK;
        loop {
            tokio::time::sleep(apart).await;
            if !left().await? {
                return Ok::<(), String>(());
            }
            apart = (apart * 2).min(LOOKS_APART);
        }
    };
    match tokio::time::timeout(stop_wait, looking).await {
        Ok(Ok(())) => Ok(true),
        Ok(Err(why)) => Err(why),
        // default: the `Err` is the time running out with what is looked at left, which the caller kills.
        Err(_) => Ok(false),
    }
}

/// Whether the group is the one a round of ours started: see [`stop_left`]; or why the system cannot tell.
async fn ours(group: u32, written: &str, dir: &Path) -> Result<bool, String> {
    if group == 0 || group == own_group() {
        return Ok(false);
    }
    if alive_process(group).await? {
        return Ok(!written.is_empty() && started(group).await?.as_deref() == Some(written));
    }
    let dir = match std::fs::canonicalize(dir) {
        Ok(dir) => Some(dir),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => {
            return Err(format!(
                "{} cannot be looked at, so whether the process group {group} is one of ours is not known: {e}",
                dir.display()
            ));
        }
    };
    let members = members(group).await.map_err(|why| {
        format!("whether the process group {group} is one of ours could not be told, so it is left: {why}")
    })?;
    for member in members {
        if let (Some(cwd), Some(dir)) = (cwd(member).await?, &dir)
            // default: a working directory that cannot be made canonical is not the directory asked for, so the member
            // is not ours.
            && std::fs::canonicalize(&cwd).ok().as_ref() == Some(dir)
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// What `ps` prints of a process, or none where it has no such process; why where `ps` cannot be run or fails.
async fn ps(args: &[&str]) -> Result<Option<String>, String> {
    ps_of(Purpose::ProcessLook("ps"), args).await
}

/// What the program of the purpose, which prints as `ps` does, prints of a process: none where it has no such process,
/// which `ps` says by ending with 1 and printing nothing; why where it cannot be run or ends otherwise than so.
#[expect(
    clippy::disallowed_methods,
    reason = "`ps` and `lsof` start no child that could hold their pipes open, and a stop of what a program left, which this is a part of, cannot run itself"
)]
async fn ps_of(purpose: Purpose<'_>, args: &[&str]) -> Result<Option<String>, String> {
    let program = purpose.name();
    let shown = crate::programs::command(purpose)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .await
        .map_err(|e| format!("{program} could not be run: {e}"))?;
    ps_said(&program, &shown)
}

/// What this program, which prints as `ps` does, said as it ended so: see [`ps_of`].
fn ps_said(program: &str, shown: &std::process::Output) -> Result<Option<String>, String> {
    let text = String::from_utf8_lossy(&shown.stdout).trim().to_string();
    match (shown.status.success(), text.is_empty()) {
        (true, false) => Ok(Some(text)),
        (true, true) => Ok(None),
        (false, true) if shown.status.code() == Some(1) => Ok(None),
        (false, _) => Err(format!("{program} failed: {}", shown.status)),
    }
}

/// When the process started, as `ps -o lstart=` prints it; none where it has no such process.
async fn started(process: u32) -> Result<Option<String>, String> {
    let started = ps(&["-o", "lstart=", "-p", &process.to_string()]).await?;
    Ok(started.map(|started| started.split_whitespace().collect::<Vec<_>>().join(" ")))
}

/// The engine's own process group, which the system gives without fail.
fn own_group() -> u32 {
    rustix::process::getpgrp().as_raw_nonzero().get().unsigned_abs()
}

/// The processes of the group, or why the system's `ps` could not list the processes, which is not that none is left.
async fn members(group: u32) -> Result<Vec<u32>, String> {
    listing("ps", group).await
}

/// The processes of the group, as this program, which lists every process as `ps -A -o pid=,pgid=` does, says them.
#[expect(
    clippy::disallowed_methods,
    reason = "`ps` and `lsof` start no child that could hold their pipes open, and a stop of what a program left, which this is a part of, cannot run itself"
)]
async fn listing(program: &str, group: u32) -> Result<Vec<u32>, String> {
    let shown = crate::programs::command(Purpose::ProcessLook(program))
        .args(["-A", "-o", "pid=,pgid="])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .await
        .map_err(|e| format!("{program} could not be run: {e}"))?;
    if !shown.status.success() {
        return Err(format!("{program} failed listing the processes: {}", shown.status));
    }
    let listed = String::from_utf8_lossy(&shown.stdout);
    let mut members = Vec::new();
    for line in listed.lines().filter(|line| !line.trim().is_empty()) {
        let mut numbers = line.split_whitespace().map(|n| n.parse::<u32>());
        match (numbers.next(), numbers.next()) {
            (Some(Ok(pid)), Some(Ok(of))) => {
                if of == group {
                    members.push(pid);
                }
            }
            _ => {
                return Err(format!(
                    "{program} said a line that is no process and its group: {line}"
                ));
            }
        }
    }
    Ok(members)
}

/// The directory the process works in: from `/proc` where the system has it, from `lsof` where it does not; none where
/// the process is gone, or `lsof` names no directory for it; why where neither can be read.
async fn cwd(process: u32) -> Result<Option<std::path::PathBuf>, String> {
    cwd_by(process, std::path::Path::new("/proc"), "lsof").await
}

/// [`cwd`], reading the directory of the system's process files from `proc` and running this program, which prints as
/// `lsof` does, where there is none.
#[expect(
    clippy::disallowed_methods,
    reason = "`ps` and `lsof` start no child that could hold their pipes open, and a stop of what a program left, which this is a part of, cannot run itself"
)]
async fn cwd_by(process: u32, proc: &Path, lsof: &str) -> Result<Option<std::path::PathBuf>, String> {
    if proc.is_dir() {
        let link = proc.join(process.to_string()).join("cwd");
        return match tokio::fs::read_link(&link).await {
            Ok(dir) => Ok(Some(dir)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("{} cannot be read: {e}", link.display())),
        };
    }
    let listed = crate::programs::command(Purpose::WorkingDirectory(lsof))
        .args(["-a", "-d", "cwd", "-p", &process.to_string(), "-Fn"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .await
        .map_err(|e| format!("{lsof} could not be run: {e}"))?;
    let text = String::from_utf8_lossy(&listed.stdout);
    Ok(text
        .lines()
        .find_map(|line| line.strip_prefix('n'))
        .map(std::path::PathBuf::from))
}

/// The process of this number as the system's calls take it; none where no process can have it: 0, which the calls
/// take for the engine's own group, or a number past what a process's number holds.
fn process_pid(number: u32) -> Option<Pid> {
    match i32::try_from(number) {
        Ok(number) => Pid::from_raw(number),
        // default: a number past what a process's number holds is no process the system can have.
        Err(_) => None,
    }
}

/// The process group of this number as the system's calls take it; none where no group of the engine's programs can
/// have it: 1 or less, which the calls take for every process the engine may signal (1) or for the engine's own group
/// (0), or a number past what a process's number holds.
fn group_pid(number: u32) -> Option<Pid> {
    if number <= 1 {
        return None;
    }
    process_pid(number)
}

/// Whether the process is alive, as a look by `kill(process, 0)` says: one the system has no such process for is not,
/// and neither is one the engine may not signal, which is no process of the engine's but a number the system has given
/// to another user's process. Why, where the system answers what it does not answer a look at a process.
async fn alive_process(process: u32) -> Result<bool, String> {
    match process_pid(process).map(rustix::process::test_kill_process) {
        None => Ok(false),
        Some(Ok(())) => Ok(true),
        Some(Err(errno)) if errno == Errno::SRCH || errno == Errno::PERM => Ok(false),
        Some(Err(errno)) => Err(format!(
            "the system could not say whether the process {process} is alive: {errno}"
        )),
    }
}

/// Whether any process of the group is left, as a look by `kill(-group, 0)` says: a group the system has no process of
/// is gone; one that holds a process the engine may not signal is there, which a stop of it says it could not stop
/// ([`signal`]). Why, where the system answers what it does not answer a look at a group.
async fn alive(group: u32) -> Result<bool, String> {
    match group_pid(group).map(rustix::process::test_kill_process_group) {
        None => Ok(false),
        Some(Ok(())) => Ok(true),
        Some(Err(errno)) if errno == Errno::SRCH => Ok(false),
        Some(Err(errno)) if errno == Errno::PERM => Ok(true),
        Some(Err(errno)) => Err(format!(
            "the system could not say whether the process group {group} is left: {errno}"
        )),
    }
}

/// Sends the signal to the process group, by the system's call. A group that has ended already is no fault; one that
/// holds a process the engine may not signal is: why, which the caller says.
async fn signal(group: u32, signal: Signal) -> Option<String> {
    match group_pid(group).map(|to| rustix::process::kill_process_group(to, signal)) {
        Some(Err(errno)) if errno == Errno::PERM => Some(format!(
            "the process group {group} holds processes the engine may not signal, which are left running"
        )),
        // default: a group that has ended already, or no group the engine's programs can have, takes no signal, and
        // the callers' looks and the KILL that follows show whether it ended.
        _ => None,
    }
}

/// A shell command run in a directory, its standard error written where its standard output is, so that the two
/// come in the order they were written. It is given of the engine's environment only what the agents are given of it
/// (`cli::KEPT`, every `LC_*`, and the variables named, which are the settings' `agents.env`), `HOME` as the engine's
/// own has it, not the agents' empty one: it runs the commands a project's declaration names, which are the owner's,
/// and a lock command needs the toolchain's cache. What it prints goes to an agent and into the records, and the
/// engine's credentials must reach neither.
pub(crate) fn shell(command: &str, dir: &std::path::Path, named: &[String]) -> Command {
    shell_given(command, dir, named, &[])
}

/// A shell command as [`shell`] runs it, given besides those variables the ones in `given`, by name and value: what a
/// project's declaration names for its toolchain and what every agent's program has beside the flows.
pub(crate) fn shell_given(
    command: &str,
    dir: &std::path::Path,
    named: &[String],
    given: &[(String, String)],
) -> Command {
    let kept =
        |name: &str| crate::cli::KEPT.contains(&name) || name.starts_with("LC_") || named.iter().any(|n| n == name);
    let mut shell = crate::programs::command(Purpose::Declared);
    shell
        .arg("-c")
        .arg("exec 2>&1; eval \"$1\"")
        .arg("sh")
        .arg(command)
        .current_dir(dir)
        .env_clear()
        .envs(
            (crate::programs::engine().iter())
                .filter(|(name, _)| kept(name))
                .cloned(),
        )
        .envs(given.iter().cloned());
    shell
}

/// Why a program run for what it prints gave none: the kind is the type, so that nothing reads the words to tell it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unrun {
    /// It could not be run, as the system says.
    Cannot(String),
    /// It did not end within the limit, and was stopped.
    Timeout(String),
}

impl From<Unrun> for String {
    fn from(unrun: Unrun) -> String {
        match unrun {
            Unrun::Cannot(why) | Unrun::Timeout(why) => why,
        }
    }
}

/// Runs the program to its end and gives what it printed; or, where it does not end within the limit, stops it and
/// what it started, and says so: a program the engine waits for, a network call above all, must not hold the engine for
/// ever.
pub(crate) async fn output(command: Command, limit: Duration) -> Result<std::process::Output, Unrun> {
    output_given(command, &[], limit).await
}

/// Runs the program to its end, given this on its standard input, and gives what it printed, as [`output`] does: with
/// nothing to give, its standard input is closed.
///
/// The program runs in a process group of its own, as a round's program does, so that what it started can be stopped
/// with it: the program's end is what is waited for, not the end of its pipes, which what it left may hold open. As it
/// ends, what it left in its group is stopped and said in the log, and its output is what its pipes held at its end
/// ([`Pipes::until`]). At its limit the whole group is killed. It has no group stopper, as a start of a shell for each
/// of the engine's many short commands is not worth it; where the engine drops this while the program runs, as it does
/// when it stops in order, the group is killed ([`GroupKill`]).
pub(crate) async fn output_given(
    command: Command,
    stdin: &[u8],
    limit: Duration,
) -> Result<std::process::Output, Unrun> {
    output_with(command, stdin, limit, PACE).await
}

/// Runs the program as [`output_given`] does, for a place that waits for it in a thread, not in a task: the same run,
/// by a runtime of its own made for the one run, in a thread of its own, so that it may be called in a task's thread
/// as well as in a plain one. The program is given a group of its own, a limit, its end waited for and not its pipes',
/// and what it left in its group stopped, as in a task. Why it cannot be run, or that it did not end within the limit
/// and was stopped, is given as [`Unrun`]. A runtime is made for each run, and not one kept for all, since the places that call it
/// run a program a few times as a page is saved or a project's declaration is read, which a shared runtime and the
/// state it would keep for them would not make cheaper.
///
/// A task that holds this call is waited for by the runtime that holds it as the engine stops in order, so what it runs
/// is waited for to its end or to `limit`, which a caller therefore gives as short as the program's own end needs.
pub fn output_blocking(
    command: std::process::Command,
    stdin: &[u8],
    limit: Duration,
) -> Result<std::process::Output, Unrun> {
    let program = crate::programs::named(command.get_program());
    let named = program.clone();
    std::thread::scope(|scope| -> Result<std::process::Output, Unrun> {
        let run = std::thread::Builder::new()
            .name("short command".to_string())
            .spawn_scoped(scope, move || -> Result<std::process::Output, Unrun> {
                let runtime = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .map_err(|e| {
                        Unrun::Cannot(format!("{named} cannot be run: no runtime could be made for it: {e}"))
                    })?;
                runtime.block_on(output_given(Command::from(command), stdin, limit))
            })
            .map_err(|e| {
                Unrun::Cannot(format!(
                    "{program} cannot be run: no thread could be started for it: {e}"
                ))
            })?;
        run.join()
            .map_err(|_| Unrun::Cannot(format!("the thread that ran {program} ended in a panic")))?
    })
}

/// Kills the process group it names where it is dropped before it is let go of: a short command whose run is dropped
/// with the program running in it.
struct GroupKill(Option<u32>);

impl GroupKill {
    /// Lets the group go: the program has ended and what it left is stopped, so its number may be another's.
    fn let_go(&mut self) {
        self.0 = None;
    }
}

impl Drop for GroupKill {
    fn drop(&mut self) {
        if let Some(group) = self.0
            && let Some(to) = group_pid(group)
        {
            // default: a group that has ended already takes no signal, and the program the drop is for is gone either
            // way.
            let _ = rustix::process::kill_process_group(to, Signal::KILL);
        }
    }
}

/// Runs the program as [`output_given`] does, keeping the times `pace` gives.
async fn output_with(
    command: Command,
    stdin: &[u8],
    limit: Duration,
    pace: Pace,
) -> Result<std::process::Output, Unrun> {
    output_ended_by(command, Input::Bytes(stdin), limit, pace, None, None, Stdio::piped()).await
}

/// Runs the program as [`output_given`] does, given the contents of a file on its standard input: they are copied to the
/// program a buffer at a time as it reads, so that an input as large as the pack of a merge is not held by the engine.
/// A file that cannot be opened, or cannot be read to its end, is an error and not a shorter input.
pub(crate) async fn output_given_file(
    command: Command,
    input: &Path,
    limit: Duration,
) -> Result<std::process::Output, Unrun> {
    let program = crate::programs::named(command.as_std().get_program());
    let file = tokio::fs::File::open(input).await.map_err(|e| {
        Unrun::Cannot(format!(
            "{} cannot be opened to be given to {program}: {e}",
            input.display()
        ))
    })?;
    output_ended_by(command, Input::File(file), limit, PACE, None, None, Stdio::piped()).await
}

/// What [`output_ended_by`] gives the program on its standard input.
enum Input<'a> {
    Open(&'a [u8]),
    Bytes(&'a [u8]),
    File(tokio::fs::File),
}

/// Keep the pipe open after writing the request. Its closing tells the far end to stop, even if the engine dies.
pub(crate) async fn output_open(
    command: Command,
    stdin: &[u8],
    limit: Duration,
) -> Result<std::process::Output, Unrun> {
    output_ended_by(command, Input::Open(stdin), limit, PACE, None, None, Stdio::piped()).await
}

/// Stream a binary answer straight to disk. As in output_open, the far end watches for a stop.
pub(crate) async fn output_open_file(
    command: Command,
    stdin: &[u8],
    file: std::fs::File,
    limit: Duration,
) -> Result<std::process::Output, Unrun> {
    output_ended_by(command, Input::Open(stdin), limit, PACE, None, None, Stdio::from(file)).await
}

/// Whether a line of a program's standard output, without its line break, is the answer a program is read until.
pub(crate) type Answered<'a> = &'a (dyn Fn(&[u8]) -> bool + Sync);

/// Runs the program, given this on its standard input, and keeps the input open until `answered` says a line of its
/// standard output is the answer it waits for, or until the program ends: a program that takes the closing of its input
/// for the end of what it was asked may leave before it answers. Then it stops the program and what it started, which
/// is given no more time, and gives what it printed up to there, each line with its line break. A program that does not
/// answer or end within the limit is stopped and said not to have. Run as [`output_given`] runs a program, in a group
/// of its own, which is stopped as the program ends. Its status says how it ended, which is not told where it answers
/// as it ends: it was stopped, or it ended by itself.
pub(crate) async fn output_until(
    command: Command,
    stdin: &[u8],
    limit: Duration,
    answered: Answered<'_>,
) -> Result<std::process::Output, Unrun> {
    output_ended_by(
        command,
        Input::Bytes(stdin),
        limit,
        PACE,
        Some(answered),
        None,
        Stdio::piped(),
    )
    .await
}

/// Runs a short command and gives its stdout lines to the reader without keeping a second copy of them.
pub(crate) async fn output_given_with_lines(
    command: Command,
    stdin: &[u8],
    limit: Duration,
    lines: Lines<'_>,
) -> Result<std::process::Output, Unrun> {
    output_ended_by(
        command,
        Input::Bytes(stdin),
        limit,
        PACE,
        None,
        Some(lines),
        Stdio::piped(),
    )
    .await
}

/// A program the engine talks with a line at a time over a stretch of time that holds other work: it is given lines on
/// its standard input and answers each with a line of its standard output, and its input stays open between the
/// exchanges until [`Dialogue::end`] closes it. Git's `update-ref --stdin` is such a program: a transaction it prepared
/// stays prepared for as long as its input is open, and is committed or abandoned by what it is given next.
///
/// It runs as every short command does: in a process group of its own, with its standard error read beside, and with
/// one time limit for the whole dialogue, at which the group is killed. Dropped while it runs, as when the engine stops
/// in order, the group is killed. A program that ends or goes silent where an answer is waited for is an error that
/// says so, with what it printed on its standard error, so that no caller goes on as if it had answered.
pub(crate) struct Dialogue {
    child: tokio::process::Child,
    input: Option<tokio::process::ChildStdin>,
    output: tokio::io::BufReader<tokio::process::ChildStdout>,
    /// What the program printed on its standard error, as far as it was read.
    errors: std::sync::Arc<Mutex<Vec<u8>>>,
    reading_errors: tokio::task::JoinHandle<()>,
    kill: GroupKill,
    group: Option<u32>,
    program: String,
    limit: Duration,
    deadline: tokio::time::Instant,
}

impl Dialogue {
    /// Starts the program, which has this long in all to be given its lines, answer them and end. Must be called where a
    /// runtime runs, which reads its standard error beside.
    pub(crate) fn begin(mut command: Command, limit: Duration) -> Result<Dialogue, Unrun> {
        let program = crate::programs::named(command.as_std().get_program());
        command
            .process_group(0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        let mut child = command
            .spawn()
            .map_err(|e| Unrun::Cannot(format!("{program} cannot be run: {e}")))?;
        let group = child.id();
        let kill = GroupKill(group);
        let (Some(input), Some(output), Some(mut stderr)) =
            (child.stdin.take(), child.stdout.take(), child.stderr.take())
        else {
            return Err(Unrun::Cannot(format!("{program} was given no pipes")));
        };
        let errors = std::sync::Arc::new(Mutex::new(Vec::new()));
        let kept = std::sync::Arc::clone(&errors);
        // What the program says on its standard error is read as it comes, so that it never waits on a full pipe, and
        // kept up to the most a pipe's buffer holds.
        let reading_errors = tokio::spawn(async move {
            let mut chunk = vec![0; CHUNK];
            loop {
                match stderr.read(&mut chunk).await {
                    // default: a pipe that ended or broke has no more to say, and what was read stands.
                    Ok(0) | Err(_) => return,
                    Ok(read) => {
                        let mut said = locked(&kept);
                        let room = DRAIN_LIMIT.saturating_sub(said.len()).min(read);
                        said.extend_from_slice(&chunk[..room]);
                    }
                }
            }
        });
        Ok(Dialogue {
            child,
            input: Some(input),
            output: tokio::io::BufReader::new(output),
            errors,
            reading_errors,
            kill,
            group,
            program,
            limit,
            deadline: tokio::time::Instant::now() + limit,
        })
    }

    /// What the program printed on its standard error so far, as text.
    fn said(&self) -> String {
        String::from_utf8_lossy(&locked(&self.errors)).trim_end().to_string()
    }

    /// Stops the program and what it started, waits for it, and says why the dialogue cannot go on, with what the program
    /// printed on its standard error.
    async fn broken(&mut self, what: String) -> Unrun {
        if let Some(group) = self.group {
            signal(group, Signal::KILL).await;
        }
        // default: a program that has ended already is no fault, and its wait only reaps it.
        let _ = self.child.start_kill();
        // default: the program was killed just above, and the wait only reaps it.
        let _ = self.child.wait().await;
        self.kill.let_go();
        // What it printed is read once its pipe has ended, which the kill brings about at once.
        // default: a pipe held open by a process that ignored the kill is not waited for, and what was read stands.
        let _ = tokio::time::timeout(Duration::from_secs(1), &mut self.reading_errors).await;
        self.input = None;
        match self.said() {
            said if said.is_empty() => Unrun::Cannot(what),
            said => Unrun::Cannot(format!("{what}: {said}")),
        }
    }

    /// Stops the dialogue that did not go on within its limit.
    async fn timed_out(&mut self, wait: &str) -> Unrun {
        if let Some(group) = self.group {
            signal(group, Signal::KILL).await;
        }
        // default: a program that has ended already is no fault, and its wait only reaps it.
        let _ = self.child.start_kill();
        // default: the program was killed just above, and the wait only reaps it; the dialogue is given up.
        let _ = self.child.wait().await;
        self.kill.let_go();
        self.input = None;
        Unrun::Timeout(format!(
            "{} did not {wait} within {} seconds, and was stopped",
            self.program,
            self.limit.as_secs()
        ))
    }

    /// Gives the program these lines, each ending with its line break, and has them written out.
    pub(crate) async fn say(&mut self, lines: &str) -> Result<(), Unrun> {
        let Some(input) = self.input.as_mut() else {
            return Err(Unrun::Cannot(format!(
                "{} was given no more lines: its input is closed",
                self.program
            )));
        };
        let written = tokio::time::timeout_at(self.deadline, async {
            input.write_all(lines.as_bytes()).await?;
            input.flush().await
        })
        .await;
        match written {
            Ok(Ok(())) => Ok(()),
            Ok(Err(e)) => {
                let what = format!("{} could not be given its input: {e}", self.program);
                Err(self.broken(what).await)
            }
            Err(_) => Err(self.timed_out("take its input").await),
        }
    }

    /// The line the program answers with, without its line break. A program that ends, or breaks off its line, where an
    /// answer is waited for has not answered.
    pub(crate) async fn hear(&mut self) -> Result<String, Unrun> {
        let mut line = Vec::new();
        let read = tokio::time::timeout_at(self.deadline, self.output.read_until(b'\n', &mut line)).await;
        match read {
            Ok(Ok(_)) if line.ends_with(b"\n") => {
                line.pop();
                Ok(String::from_utf8_lossy(&line).into_owned())
            }
            Ok(Ok(_)) => {
                let what = format!("{} ended where its answer was waited for", self.program);
                Err(self.broken(what).await)
            }
            Ok(Err(e)) => {
                let what = format!("{}'s answer could not be read: {e}", self.program);
                Err(self.broken(what).await)
            }
            Err(_) => Err(self.timed_out("answer").await),
        }
    }

    /// Closes the program's input, which tells it it has been given all, waits for it to end, and gives how it ended and
    /// what it printed on its standard error. What it left running in its group is stopped. A program that does not end
    /// within the limit is stopped and said not to have.
    pub(crate) async fn end(mut self) -> Result<(ExitStatus, String), Unrun> {
        self.input = None;
        let waited = tokio::time::timeout_at(self.deadline, self.child.wait()).await;
        match waited {
            Ok(Ok(status)) => {
                let program = self.program.clone();
                let left = left_in(self.group, &program, PACE).await.map_err(Unrun::Cannot)?;
                if left > 0 {
                    engine_log::say!(
                        "{program} left {left} processes running in its group as it ended, which were stopped"
                    );
                }
                self.kill.let_go();
                // default: a pipe held open by a process that was stopped just above ends at once; what was read stands.
                let _ = tokio::time::timeout(Duration::from_secs(1), &mut self.reading_errors).await;
                Ok((status, self.said()))
            }
            Ok(Err(e)) => {
                let what = format!("{} could not be waited for: {e}", self.program);
                Err(self.broken(what).await)
            }
            Err(_) => Err(self.timed_out("end").await),
        }
    }
}

impl Drop for Dialogue {
    fn drop(&mut self) {
        self.reading_errors.abort();
    }
}

/// Runs the program, to its end or, where `answered` is given, until a line of its output is the answer, as
/// [`output_given`] and [`output_until`] say, keeping the times `pace` gives.
async fn output_ended_by(
    mut command: Command,
    input: Input<'_>,
    limit: Duration,
    pace: Pace,
    answered: Option<Answered<'_>>,
    mut lines: Option<Lines<'_>>,
    stdout: Stdio,
) -> Result<std::process::Output, Unrun> {
    let program = crate::programs::named(command.as_std().get_program());
    let piped = match &input {
        Input::Open(_) => true,
        Input::Bytes(bytes) => !bytes.is_empty(),
        Input::File(_) => true,
    } || answered.is_some();
    command
        .process_group(0)
        .stdin(if piped { Stdio::piped() } else { Stdio::null() })
        .stdout(stdout)
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let mut child = command
        .spawn()
        .map_err(|e| Unrun::Cannot(format!("{program} cannot be run: {e}")))?;
    let group = child.id();
    let mut kill = GroupKill(group);
    // What a program that is asked for an answer printed, a line at a time up to its answer, which is then told.
    let told = tokio::sync::Notify::new();
    let mut printed = Vec::new();
    let mut answer_seen = false;
    let stream = lines.is_some() || answered.is_some();
    let mut each = |line: &[u8]| {
        if answer_seen {
            return;
        }
        if let Some(lines) = &mut lines {
            lines(line);
        }
        if answered.is_some() {
            printed.extend_from_slice(line);
            printed.push(b'\n');
        }
        if answered.is_some_and(|answered| answered(line.trim_ascii_end())) {
            answer_seen = true;
            told.notify_one();
        }
    };
    let keep = matches!(input, Input::Open(_));
    let mut pipes = Pipes::of(
        &mut child,
        piped.then(|| match input {
            Input::Bytes(bytes) | Input::Open(bytes) => Given::Bytes(bytes.to_vec()),
            Input::File(file) => Given::File(file),
        }),
        stream.then_some(&mut each as Lines<'_>),
    );
    pipes.keep_input = keep || answered.is_some();
    let ended = async {
        let by_itself = tokio::select! {
            status = child.wait() => Some(status),
            () = told.notified(), if answered.is_some() => None,
        };
        let status = match by_itself {
            Some(status) => {
                let status = status.map_err(|e| format!("{program} could not be waited for: {e}"))?;
                let left = left_in(group, &program, pace).await?;
                if left > 0 {
                    engine_log::say!(
                        "{program} left {left} processes running in its group as it ended, which were stopped"
                    );
                }
                status
            }
            None => {
                // It has answered: it and what it started are given no more time.
                if let Some(group) = group {
                    signal(group, Signal::KILL).await;
                }
                // default: a program that has ended already is no fault, and its wait only reaps it.
                let _ = child.start_kill();
                (child.wait().await).map_err(|e| format!("{program} could not be waited for: {e}"))?
            }
        };
        Ok::<_, String>(status)
    };
    let waited = tokio::time::timeout(limit, pipes.until(&program, ended)).await;
    match waited {
        Ok(Ok(status)) => {
            kill.let_go();
            let (kept, stderr) = pipes.into_kept(&program).map_err(Unrun::Cannot)?;
            let stdout = if answered.is_some() { printed } else { kept };
            Ok(std::process::Output { status, stdout, stderr })
        }
        Ok(Err(why)) => Err(Unrun::Cannot(why)),
        Err(_) => {
            // The program and what it started are killed by the system's calls, and the program is reaped.
            if let Some(group) = group {
                signal(group, Signal::KILL).await;
            }
            // default: a program that has ended already is no fault, and its wait only reaps it.
            let _ = child.start_kill();
            // default: the program was killed just above, and the wait only reaps it; the run is given up.
            let _ = child.wait().await;
            kill.let_go();
            let word = if answered.is_some() { "answer" } else { "end" };
            Err(Unrun::Timeout(format!(
                "{program} did not {word} within {} seconds, and was stopped",
                limit.as_secs()
            )))
        }
    }
}

/// The last [`TAIL`] bytes of an output, as text, beginning at a whole character.
pub(crate) fn tail(output: &[u8]) -> String {
    let mut from = output.len().saturating_sub(TAIL);
    while from < output.len() && (output[from] & 0b1100_0000) == 0b1000_0000 {
        from += 1;
    }
    String::from_utf8_lossy(&output[from..]).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pipe that gives these bytes and then fails.
    struct Breaks(Option<&'static [u8]>);

    impl tokio::io::AsyncRead for Breaks {
        fn poll_read(
            mut self: std::pin::Pin<&mut Self>,
            _: &mut std::task::Context<'_>,
            buf: &mut tokio::io::ReadBuf<'_>,
        ) -> std::task::Poll<std::io::Result<()>> {
            match self.0.take() {
                Some(bytes) => {
                    buf.put_slice(bytes);
                    std::task::Poll::Ready(Ok(()))
                }
                None => std::task::Poll::Ready(Err(std::io::Error::other("the pipe broke"))),
            }
        }
    }

    /// The pipes of a program with no pipe of its own, and what came of its standard output and its standard error.
    fn with_taken(out: Taken<'static>, err: Taken<'static>) -> Pipes<'static> {
        Pipes {
            stdin: None,
            keep_input: false,
            unreadable: None,
            stdout: None,
            stderr: None,
            out,
            err,
        }
    }

    // What a program printed on its standard error is kept with why the rest of it was not read, where its pipe breaks,
    // and not as what it printed alone; a standard output that breaks is a failure that says why. Fails where either is
    // taken for a pipe that ended well. A few milliseconds; no other test reads a pipe that fails.
    #[tokio::test]
    async fn a_pipe_that_cannot_be_read_to_its_end_is_kept_with_why() {
        let mut err = Taken::new(None, true);
        pull(&mut Breaks(Some(b"half a line")), &mut err).await;
        assert!(!err.closed);
        let (_, stderr) = with_taken(Taken::new(None, false), err).into_kept("it").unwrap();
        let said = String::from_utf8(stderr).unwrap();
        assert!(said.starts_with("half a line"), "{said}");
        assert!(said.contains("could not be read to its end: the pipe broke"), "{said}");
        let mut out = Taken::new(None, true);
        pull(&mut Breaks(None), &mut out).await;
        let why = with_taken(out, Taken::new(None, false)).into_kept("it").unwrap_err();
        assert!(why.contains("it's output could not be read: the pipe broke"), "{why}");
    }

    // The tests ask about processes of the machine they run on, where `ps` runs and the system answers: a failure of
    // either stops the test, as it would be no answer.
    async fn ps(args: &[&str]) -> Option<String> {
        super::ps(args).await.expect("ps runs")
    }

    async fn started(process: u32) -> Option<String> {
        super::started(process).await.expect("ps runs")
    }

    async fn alive_process(process: u32) -> bool {
        super::alive_process(process).await.expect("the system answers")
    }

    async fn alive(group: u32) -> bool {
        super::alive(group).await.expect("the system answers")
    }

    /// Holds the runtime's stopped clock until the file holds a whole line: while this yields, the runtime always has
    /// something to do, and the clock moves on only once it ends. A file that is there and holds no line yet is one a
    /// shell has opened and not yet written. For ten seconds of real time at most.
    async fn held_until(file: &Path) {
        let began = std::time::Instant::now();
        while !std::fs::read_to_string(file).is_ok_and(|text| text.ends_with('\n')) {
            assert!(
                began.elapsed() < Duration::from_secs(10),
                "{} did not appear",
                file.display()
            );
            tokio::task::yield_now().await;
        }
    }

    /// A process number no process has: above what a system gives, and below what a signed number holds.
    const NO_SUCH: u32 = 2_000_000_000;

    /// The times the tests' runs keep where a test waits for a stop's wait or a noting: a stop's wait of a twentieth of
    /// a second, past the few milliseconds a group killed at once lives after its TERM and the five the tests look at a
    /// group in, so that the two are told apart; a noting each fiftieth of a second; and the engine's own short time
    /// for a group to be gone once its program has ended. The group stopper keeps the stop's wait by `sleep`, a program
    /// of the system, which no clock of the tests moves.
    const QUICK: Pace = Pace {
        stop_wait: Duration::from_millis(50),
        note_every: Duration::from_millis(20),
        ending: ENDING,
        lister: "ps",
    };

    /// The variable that has the test binary, run again, play a process of the engine running a program, its group
    /// named in the directory the variable gives.
    const AN_ENGINE: &str = "WF_AGENTS_TEST_AN_ENGINE";

    /// The file in that directory that names the program's group.
    const NAMED: &str = "program.pgid";

    /// The file in that directory that the program writes `ready` in once it goes on when told TERM, and a line `TERM`
    /// each time it is told it.
    const TOLD: &str = "term.told";

    // Played by the test binary run again, and only so: runs a program that does not end, and goes on when told TERM,
    // writing that it was, as a process of the engine runs an agent's program, until the process is ended; with the
    // tests' stop's wait. Its standard error goes nowhere: the shell says there that TERM ended its `sleep`, and said
    // into the pipe of an engine that has ended, that would end the shell by SIGPIPE before its trap ran. Its standard
    // output stays the pipe, unwritten, as the engine lets the group stopper go once that closes.
    #[tokio::test]
    #[ignore = "run only by the test that ends it"]
    async fn an_engine_running_a_program_until_it_is_ended() {
        let Ok(dir) = std::env::var(AN_ENGINE) else {
            return;
        };
        let (file, told) = (Path::new(&dir).join(NAMED), Path::new(&dir).join(TOLD));
        let mut command = Command::new("sh");
        let program =
            r#"exec 2>/dev/null; trap 'echo TERM >> "$1"' TERM; echo ready >> "$1"; while :; do sleep 1; done"#;
        command.args(["-c", program, "program"]).arg(&told);
        let _ = run_with(command, None, Some(&file), &mut Stop::never(), None, None, QUICK).await;
    }

    // Played by the test binary run again, and only so: runs a program that does not end as a round of its own, as a
    // process of the engine does, and ends by itself once the program's group is named, its runtime dropping the round
    // as that of a process of the engine does whose loop has stopped.
    #[tokio::test]
    #[ignore = "run only by the test that waits for it to end"]
    async fn an_engine_ending_by_itself_while_a_program_runs() {
        let Ok(dir) = std::env::var(AN_ENGINE) else {
            return;
        };
        let file = Path::new(&dir).join(NAMED);
        let named = file.clone();
        tokio::spawn(async move {
            let mut command = Command::new("sh");
            command.args(["-c", "sleep 120 & wait"]);
            let _ = run(command, None, Some(&named), &mut Stop::never()).await;
        });
        while group_named(&file).is_none() {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    }

    // However the process of the engine ends, a program it runs ends with it: killed, as by `kill -9` or a crash, or
    // ended by a signal a terminal sends the engine's process group, Ctrl-C's INT or a closed terminal's HUP. The
    // process runs nothing as it ends, and the program's group is told TERM first and killed once the wait the stop
    // gives it has passed, so that one that goes on when told TERM lives that long. Each engine is in a group of its
    // own, which the signal is sent to as a terminal sends it, so that a group stopper in the engine's group would end
    // with it. The engines run with the tests' stop's wait, and the time a program lived is counted from before the
    // signal, so that it is at least that wait however slow the machine. Under half a second alone, the three engines
    // side by side, most of it the test binary starting three times and the wait; no other test ends an engine from
    // outside it under its program.
    #[tokio::test]
    async fn a_program_ends_with_the_process_of_the_engine_that_runs_it_when_that_is_killed_or_its_terminal_ends_it() {
        let ending = ["KILL", "INT", "HUP"];
        let dirs: Vec<_> = ending.iter().map(|_| tempfile::tempdir().unwrap()).collect();
        let mut engines: Vec<Engine> = (dirs.iter())
            .map(|dir| Engine::of("an_engine_running_a_program_until_it_is_ended", dir.path()))
            .collect();
        let mut groups = Vec::new();
        for dir in &dirs {
            groups.push(named_in(&dir.path().join(NAMED)).await);
            // Ended before it traps TERM, the program would end at TERM, and could not show it was told it first.
            let told = dir.path().join(TOLD);
            let began = std::time::Instant::now();
            while !std::fs::read_to_string(&told).is_ok_and(|told| told.lines().any(|line| line == "ready")) {
                assert!(began.elapsed() < Duration::from_secs(20), "the program never went on");
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
        }
        let began = std::time::Instant::now();
        for (engine, name) in engines.iter_mut().zip(ending) {
            engine.signalled(name).await;
        }
        let lived = ends_all(&groups, began).await;
        let mut wrong = Vec::new();
        for ((name, dir), lived) in ending.iter().zip(&dirs).zip(lived) {
            let told = std::fs::read_to_string(dir.path().join(TOLD)).unwrap_or_default();
            match lived {
                None => wrong.push(format!("the program outlived the engine that ran it, ended by {name}")),
                Some(_) if !told.lines().any(|line| line == "TERM") => wrong.push(format!(
                    "the program was not told TERM before it was killed, the engine ended by {name}"
                )),
                Some(lived) if lived < QUICK.stop_wait => wrong.push(format!(
                    "the program was killed {lived:?} after the engine was ended by {name}, before the stop's wait"
                )),
                Some(_) => {}
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("; "));
    }

    // Played by the test binary run again, and only so, with no program on its path: runs a program named by where it
    // is, whose group stopper, named by the path alone, cannot be started, as where the process table is full; and
    // writes in the directory the variable gives how long the run took and what came of it.
    #[tokio::test]
    #[ignore = "run only by the test that runs it with nothing on its path"]
    async fn an_engine_that_can_start_no_shell() {
        let Ok(dir) = std::env::var(AN_ENGINE) else {
            return;
        };
        let dir = Path::new(&dir);
        let mut command = Command::new("/bin/sh");
        (command.args(["-c", r#"echo $$ > "$1"; exec /bin/sleep 120"#, "program"])).arg(dir.join(PROGRAM));
        let began = std::time::Instant::now();
        let ran = run(command, None, None, &mut Stop::never()).await;
        let said = match ran {
            Ok(_) => "it ran".to_string(),
            Err(why) => why,
        };
        let _ = std::fs::write(dir.join(CAME), format!("{}\n{said}\n", began.elapsed().as_millis()));
    }

    /// The file in that directory that each counting stand-in writes a line to as it is started, and the engine played
    /// below a line `== <case>` to as each case begins.
    const STARTED: &str = "started";

    // Played by the test binary run again, and only so, with nothing on its path but stand-ins that count their starts:
    // runs a program as the engine runs one, with a file for its group, in each case a run comes to, and then stops
    // what a file names, saying in the file of starts where each case begins. The programs are named by where they are,
    // so that only what the engine starts by name is counted.
    #[tokio::test]
    #[ignore = "run only by the test that counts what it starts"]
    async fn an_engine_counting_what_it_starts() {
        let Ok(dir) = std::env::var(AN_ENGINE) else {
            return;
        };
        let dir = Path::new(&dir);
        let case = |name: &str| {
            use std::io::Write;
            let mut file = (std::fs::OpenOptions::new().create(true).append(true))
                .open(dir.join(STARTED))
                .unwrap();
            writeln!(file, "== {name}").unwrap();
        };
        let pace = Pace {
            stop_wait: Duration::from_millis(50),
            note_every: Duration::from_secs(3600),
            ending: Duration::from_millis(50),
            lister: "ps",
        };
        let program = |text: &str| {
            let mut command = Command::new("/bin/sh");
            command.args(["-c", text]);
            command
        };
        let file = dir.join(NAMED);
        case("ends");
        let ran = run_with(program("true"), None, Some(&file), &mut Stop::never(), None, None, pace).await;
        assert!(matches!(ran, Ok(Ran::Ended { left: 0, .. })), "{:?}", ran.err());
        case("leaves");
        let leaving = program("/bin/sleep 30 >/dev/null 2>&1 &");
        let ran = run_with(leaving, None, Some(&file), &mut Stop::never(), None, None, pace).await;
        assert!(matches!(ran, Ok(Ran::Ended { left: 1, .. })), "{:?}", ran.err());
        case("stopped");
        let (enough, got_enough) = oneshot::channel();
        let mut enough = Some(enough);
        let mut each = |_: &[u8]| {
            if let Some(enough) = enough.take() {
                // default: the run waits for the `enough`, so it is there to take it.
                let _ = enough.send(());
            }
        };
        let running = program("echo ready; exec /bin/sleep 30");
        let lines: Lines = &mut each;
        let ran = run_with(
            running,
            None,
            Some(&file),
            &mut Stop::never(),
            Some(got_enough),
            Some(lines),
            pace,
        )
        .await;
        assert!(matches!(ran, Ok(Ran::Stopped)), "{:?}", ran.err());
        case("left by an engine");
        std::fs::write(&file, format!("{}\nMon Jan  1 00:00:00 2001\n", own_group())).unwrap();
        stop_left(&file, dir)
            .await
            .expect("nothing of the engine's own is stopped");
        case("end");
    }

    // A run of a program starts, besides the program, its group stopper's shell and one `ps` to write down when its
    // group began: one that ends leaving nothing starts nothing more; one that leaves a process starts one listing of
    // the processes to count it; one that is stopped starts one listing to note its descendants' groups before the
    // stop; and none starts `kill`. A look at a file a process of the engine left, naming the engine's own group,
    // starts nothing. The engine is the test binary run again with only counting stand-ins on its path. Fails where any
    // of them starts a program more or less, as a listing at every end, a `kill` for each signal, or a `ps` asked for
    // the engine's own group. The case that leaves a process waits the pace's ending out, 50 ms: more than a hundred
    // times what a group whose last members ended with the program takes to be gone, 0.4 ms at the most in 699 ends.
    #[tokio::test]
    async fn a_run_of_a_program_starts_the_programs_counted_and_no_more() {
        let dir = tempfile::tempdir().unwrap();
        let stand_ins = dir.path().join("bin");
        std::fs::create_dir(&stand_ins).unwrap();
        let log = dir.path().join(STARTED);
        for name in ["sh", "ps", "kill", "lsof", "sleep", "tail", "xargs"] {
            let real = crate::programs::path(name);
            let text = format!(
                "#!/bin/sh\necho \"${{0##*/}}\" >> '{}'\nexec '{}' \"$@\"\n",
                log.display(),
                real.display()
            );
            let script = stand_ins.join(name);
            std::fs::write(&script, text).unwrap();
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let path = stand_ins.display().to_string();
        let mut engine = Engine::of_with(
            "an_engine_counting_what_it_starts",
            dir.path(),
            &[("PATH", path.as_str())],
        );
        assert!(
            engine.ended_within(Duration::from_secs(30)).await,
            "the engine did not end"
        );
        let started = std::fs::read_to_string(&log).unwrap();
        assert!(
            started.ends_with("== end\n"),
            "the engine did not go through every case: {started}"
        );
        let mut cases: Vec<(String, BTreeMap<String, usize>)> = Vec::new();
        for line in started.lines() {
            match line.strip_prefix("== ") {
                Some(name) => cases.push((name.to_string(), BTreeMap::new())),
                None => {
                    *cases
                        .last_mut()
                        .expect("a case begins first")
                        .1
                        .entry(line.to_string())
                        .or_default() += 1
                }
            }
        }
        let counted = |pairs: &[(&str, usize)]| -> BTreeMap<String, usize> {
            pairs.iter().map(|(name, count)| (name.to_string(), *count)).collect()
        };
        let wanted = vec![
            ("ends".to_string(), counted(&[("sh", 1), ("ps", 1)])),
            ("leaves".to_string(), counted(&[("sh", 1), ("ps", 2)])),
            ("stopped".to_string(), counted(&[("sh", 1), ("ps", 2)])),
            ("left by an engine".to_string(), counted(&[])),
            ("end".to_string(), counted(&[])),
        ];
        assert_eq!(cases, wanted, "{started}");
    }

    /// The file in that directory that the program writes its process in.
    const PROGRAM: &str = "program.pid";

    /// The file in that directory that says what came of the run: how many milliseconds it took, and what it said.
    const CAME: &str = "came";

    // A program whose group stopper cannot be started is stopped at once and its run fails, even where no other program
    // can be started either, as where the process table is full: the engine run with nothing on its path, the program
    // named by where it is. Under a second alone; no other test holds a program whose group stopper cannot start.
    #[tokio::test]
    async fn a_program_whose_group_stopper_cannot_be_started_is_stopped_at_once_and_its_run_fails() {
        let dir = tempfile::tempdir().unwrap();
        let mut engine = Engine::of_with(
            "an_engine_that_can_start_no_shell",
            dir.path(),
            &[("PATH", "/nonexistent")],
        );
        let ended = engine.ended_within(Duration::from_secs(20)).await;
        let program = std::fs::read_to_string(dir.path().join(PROGRAM)).ok();
        let program = program.and_then(|pid| pid.trim().parse::<u32>().ok());
        let running = match program {
            Some(pid) => alive_process(pid).await,
            None => false,
        };
        if let (true, Some(pid)) = (running, program) {
            let _ = std::process::Command::new("kill")
                .args(["-s", "KILL", &pid.to_string()])
                .status();
        }
        assert!(ended, "the run did not end");
        let came = std::fs::read_to_string(dir.path().join(CAME)).unwrap_or_default();
        let mut came = came.lines();
        let took: u64 = came
            .next()
            .and_then(|ms| ms.parse().ok())
            .expect("how long the run took");
        let said = came.next().unwrap_or_default();
        assert!(said.contains("was stopped as it began"), "{said}");
        assert!(took < 5_000, "the run took {took} ms");
        assert!(!running, "the program runs on");
    }

    // Ending by itself, as when its loop or the server of its pages stops, the process of the engine drops the rounds
    // it runs, and the program's group is stopped as it is when the process is killed. Under a second alone; no other
    // test has an engine end by itself under its program.
    #[tokio::test]
    async fn a_program_ends_with_the_process_of_the_engine_that_runs_it_when_that_ends_by_itself() {
        let dir = tempfile::tempdir().unwrap();
        let mut engine = Engine::of("an_engine_ending_by_itself_while_a_program_runs", dir.path());
        let group = named_in(&dir.path().join(NAMED)).await;
        assert!(
            engine.ended_within(Duration::from_secs(20)).await,
            "the engine did not end by itself"
        );
        assert!(
            ends(group).await,
            "the program outlived the process of the engine that ran it"
        );
    }

    /// The test binary run again as a process of the engine, playing a test, in a process group of its own as a
    /// terminal's job is; killed with its group where a test leaves it, so that the group stopper of its program, in a
    /// group of its own, stops that as well.
    struct Engine(std::process::Child);

    impl Engine {
        /// The engine playing the test of this name, in the directory given.
        fn of(test: &str, dir: &Path) -> Engine {
            Engine::of_with(test, dir, &[])
        }

        /// The engine playing the test of this name, in the directory given, with these variables of its
        /// environment set.
        fn of_with(test: &str, dir: &Path, set: &[(&str, &str)]) -> Engine {
            let exe = std::env::current_exe().expect("the test binary");
            let test = format!("process::tests::{test}");
            let mut command = std::process::Command::new(exe);
            (command.args(["--exact", &test, "--ignored", "--test-threads=1"]))
                .env(AN_ENGINE, dir)
                .envs(set.iter().copied())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            std::os::unix::process::CommandExt::process_group(&mut command, 0);
            Engine(command.spawn().expect("the test binary runs again"))
        }

        /// Whether the engine ends within the limit.
        async fn ended_within(&mut self, limit: Duration) -> bool {
            let began = std::time::Instant::now();
            while self.0.try_wait().expect("the engine's status").is_none() {
                if began.elapsed() > limit {
                    return false;
                }
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
            true
        }

        /// Sends the engine's process group the signal of this name, as a terminal sends it to its job, and waits for
        /// the engine to end.
        async fn signalled(&mut self, name: &str) {
            let sent = match name {
                "KILL" => Signal::KILL,
                "INT" => Signal::INT,
                "HUP" => Signal::HUP,
                other => panic!("no signal of the tests is named {other}"),
            };
            signal(self.0.id(), sent).await;
            assert!(
                self.ended_within(Duration::from_secs(10)).await,
                "the engine did not end on {name}"
            );
        }
    }

    impl Drop for Engine {
        fn drop(&mut self) {
            if self.0.try_wait().ok().flatten().is_none() {
                let group = format!("-{}", self.0.id());
                let _ = std::process::Command::new("kill")
                    .args(["-s", "KILL", "--", &group])
                    .status();
                let _ = self.0.wait();
            }
        }
    }

    /// The group the file names, where it names one.
    fn group_named(file: &Path) -> Option<u32> {
        let text = std::fs::read_to_string(file).ok()?;
        text.lines().next()?.trim().parse().ok()
    }

    /// The group of the program named in the file, once it is named.
    async fn named_in(file: &Path) -> u32 {
        let began = std::time::Instant::now();
        loop {
            if let Some(group) = group_named(file) {
                return group;
            }
            assert!(began.elapsed() < Duration::from_secs(20), "no program was run");
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    }

    /// How long after `from` each group was seen to have ended, within fifteen seconds of it; one that has not by then
    /// is killed, and has none.
    async fn ends_all(groups: &[u32], from: std::time::Instant) -> Vec<Option<Duration>> {
        let mut ended = vec![None; groups.len()];
        loop {
            for (group, ended) in groups.iter().zip(ended.iter_mut()) {
                if ended.is_none() && !alive(*group).await {
                    *ended = Some(from.elapsed());
                }
            }
            if ended.iter().all(Option::is_some) {
                return ended;
            }
            if from.elapsed() > Duration::from_secs(15) {
                for (group, ended) in groups.iter().zip(&ended) {
                    if ended.is_none() {
                        signal(*group, Signal::KILL).await;
                    }
                }
                return ended;
            }
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    }

    /// Whether the group ends within fifteen seconds; one that does not is killed.
    async fn ends(group: u32) -> bool {
        ends_all(&[group], std::time::Instant::now()).await[0].is_some()
    }

    /// The process of the group stopper of the group, found by what it runs as `ps` lists it: its group and its wait,
    /// then the program's file, empty where it has none.
    async fn stopper_of(group: u32, stop_wait: Duration) -> Option<u32> {
        let listed = ps(&["-A", "-o", "pid=,args="]).await?;
        let runs = format!("group-stopper {group} {} ", seconds(stop_wait));
        let line = (listed.lines()).find(|line| format!("{} ", line.trim_end()).contains(&runs))?;
        line.split_whitespace().next()?.parse().ok()
    }

    // A round dropped while the process of the engine runs on, as a panic within it drops it, has its program's group
    // stopped by the group stopper, whose shell, once it has ended after the stop's wait, the runtime reaps: none is
    // left behind as a zombie of the engine's, which `kill -0` finds as it finds a process that runs. The round runs
    // with the tests' stop's wait, and the test waits for the shell to be gone, for at most twenty seconds. Under half
    // a second alone; no other test drops a round while the engine runs on.
    #[tokio::test]
    async fn a_round_dropped_while_the_engine_runs_on_has_its_program_stopped_and_leaves_no_shell_behind() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(NAMED);
        let named = file.clone();
        let round = tokio::spawn(async move {
            let mut command = Command::new("sh");
            command.args(["-c", "sleep 120 & wait"]);
            let _ = run_with(command, None, Some(&named), &mut Stop::never(), None, None, QUICK).await;
        });
        let group = named_in(&file).await;
        let shell = stopper_of(group, QUICK.stop_wait).await;
        round.abort();
        let _ = round.await;
        let ended = ends(group).await;
        let shell = shell.expect("the program's group stopper runs");
        let began = std::time::Instant::now();
        let mut behind = alive_process(shell).await;
        while behind && began.elapsed() < Duration::from_secs(20) {
            tokio::time::sleep(Duration::from_millis(1)).await;
            behind = alive_process(shell).await;
        }
        if behind {
            let _ = std::process::Command::new("kill")
                .args(["-s", "KILL", &shell.to_string()])
                .status();
        }
        assert!(ended, "the program outlived its round");
        assert!(!behind, "the group stopper's shell was left behind");
    }

    // A group stopper let go of, as its program ends with the engine there to see it, is gone and has left the group
    // alone: it signals no group the number is given to after the program is reaped. Letting it go kills its shell and
    // waits for it, so that the shell is gone before the group is looked at: a shell let go of by closing its pipe
    // would stop the group at once and live on for the stop's wait. The tests of an engine that ends hold only group
    // stoppers that are not let go of.
    #[tokio::test]
    async fn a_group_stopper_let_go_of_is_gone_and_has_left_its_group_alone() {
        let mut command = std::process::Command::new("sh");
        command.args(["-c", "sleep 120 & wait"]);
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        let mut first = command.spawn().expect("the group starts");
        let group = first.id();
        let stopper = GroupStopper::of(group, None, STOP_WAIT).expect("a group stopper");
        let shell = stopper_of(group, STOP_WAIT).await.expect("the group stopper runs");
        stopper.let_go().await;
        let gone = !alive_process(shell).await;
        let left = first.try_wait().expect("the group's first process").is_none();
        signal(group, Signal::KILL).await;
        let _ = first.wait();
        assert!(left, "a group stopper let go of stopped the group");
        assert!(gone, "a group stopper let go of still runs");
    }

    // A program run here that ends by itself has what it left running in its group stopped before its end is given,
    // and counted: nobody reads what that does once the program has ended. That holds where what it left holds its
    // output open, whose last lines are kept. One that leaves nothing is counted as leaving nothing. Under half a
    // second alone, most of it the leftovers' ending on TERM; no other test holds a program that ends leaving something
    // in its group without a carrier around it, nor says what a leftover writes as it is stopped.
    #[tokio::test]
    async fn what_a_program_that_ends_by_itself_left_in_its_group_is_stopped() {
        let mut command = Command::new("sh");
        command.args(["-c", "sleep 30 >/dev/null 2>&1 & echo $!"]);
        let ran = run(command, None, None, &mut Stop::never())
            .await
            .expect("the program runs");
        let Ran::Ended {
            stdout, left: count, ..
        } = ran
        else {
            panic!("the program was stopped");
        };
        let left: u32 = (String::from_utf8_lossy(&stdout).trim().parse()).expect("what the program left");
        let running = runs(left).await;
        let _ = std::process::Command::new("kill")
            .args(["-s", "KILL", &left.to_string()])
            .status();
        assert!(
            !running,
            "what the program left in its group runs on after its end was given"
        );
        assert_eq!(count, 1, "what the program left is counted");

        // What it left holding its output and its error, which says a line on each as it is stopped: the program's end
        // is given once that is stopped, not once it ends by itself 30 s later, with every line it wrote.
        let mut command = Command::new("sh");
        command.args([
            "-c",
            "(trap 'echo stopped; echo stopped >&2; exit 0' TERM; sleep 30 & wait) & echo $!",
        ]);
        let from = std::time::Instant::now();
        let ran = run(command, None, None, &mut Stop::never())
            .await
            .expect("the program runs");
        let took = from.elapsed();
        let Ran::Ended {
            stdout,
            stderr,
            left: count,
            ..
        } = ran
        else {
            panic!("the program was stopped");
        };
        let stdout = String::from_utf8_lossy(&stdout);
        let mut said = stdout.lines();
        let left: u32 = (said.next().and_then(|line| line.trim().parse().ok())).expect("what the program left");
        let running = runs(left).await;
        let _ = std::process::Command::new("kill")
            .args(["-s", "KILL", &left.to_string()])
            .status();
        assert!(
            took < Duration::from_secs(10),
            "the program's end waited {took:?} for what it left holding its output"
        );
        assert!(!running, "what the program left holding its output runs on");
        assert!(count >= 1, "what the program left holding its output is counted");
        assert_eq!(
            said.collect::<Vec<_>>(),
            ["stopped"],
            "what was left wrote on the program's output as it was stopped, and was lost"
        );
        assert_eq!(
            String::from_utf8_lossy(&stderr).trim(),
            "stopped",
            "what was left wrote on the program's error as it was stopped, and was lost"
        );

        let mut command = Command::new("sh");
        command.args(["-c", "echo alone"]);
        let ran = run(command, None, None, &mut Stop::never())
            .await
            .expect("the program runs");
        let Ran::Ended { left, .. } = ran else {
            panic!("the program was stopped");
        };
        assert_eq!(left, 0, "a program that leaves nothing is counted as leaving nothing");
    }

    // What a program that ends by itself left in its group and that ignores TERM is killed once the stop's wait has
    // passed, and counted, before the program's end is given: the reference is the owner's answer to
    // `leftovers-are-stopped` (TERM, then KILL after the wait) and acceptance condition 9. Fails where only TERM is
    // sent, or where the end is given before the KILL. The run keeps the tests' stop's wait, and the time is counted
    // from before the program started, on the runtime's stopped clock, which moves on to the end of the wait as soon as
    // nothing else is to be done: the wait passes at once, and an end given before the KILL is given before the wait has
    // passed on that clock. The test before holds only what ends on TERM.
    #[tokio::test(start_paused = true)]
    async fn what_a_program_left_in_its_group_that_ignores_term_is_killed_once_the_stop_s_wait_has_passed() {
        let mut command = Command::new("sh");
        command.args(["-c", "(trap '' TERM; exec sleep 30) >/dev/null 2>&1 & echo $!"]);
        let from = tokio::time::Instant::now();
        let ran = run_with(command, None, None, &mut Stop::never(), None, None, QUICK)
            .await
            .expect("the program runs");
        let took = from.elapsed();
        tokio::time::resume();
        let Ran::Ended {
            stdout, left: count, ..
        } = ran
        else {
            panic!("the program was stopped");
        };
        let left: u32 = (String::from_utf8_lossy(&stdout).trim().parse()).expect("what the program left");
        let running = runs(left).await;
        let _ = std::process::Command::new("kill")
            .args(["-s", "KILL", &left.to_string()])
            .status();
        assert!(
            !running,
            "what the program left, ignoring TERM, runs on after its end was given"
        );
        assert_eq!(count, 1, "what the program left is counted");
        assert!(
            took >= QUICK.stop_wait,
            "the end was given {took:?} after the program began, before the KILL was due"
        );
    }

    // A group told TERM is looked at soon and then ever less often: first a millisecond after TERM, each look twice as long
    // after the one before up to a tenth of a second, and never further apart, until the stop's wait has passed, which
    // is as long as ever. On the runtime's stopped clock, which moves on at once to each look. Fails where the looks
    // begin at a tenth of a second or keep to one interval, or where the wait in all is longer or shorter.
    #[tokio::test(start_paused = true)]
    async fn a_stopped_group_is_looked_at_ever_less_often_up_to_a_tenth_of_a_second_until_the_stop_s_wait_has_passed() {
        let ms = Duration::from_millis;
        let began = tokio::time::Instant::now();
        let mut looks = Vec::new();
        let gone = super::gone_within(STOP_WAIT, || {
            looks.push(began.elapsed());
            async { Ok(true) }
        })
        .await;
        assert_eq!(gone, Ok(false), "a group left all the while is not gone");
        assert_eq!(began.elapsed(), STOP_WAIT, "the stop's wait in all");
        let mut wanted = vec![ms(1), ms(3), ms(7), ms(15), ms(31), ms(63), ms(127)];
        while let Some(next) = wanted
            .last()
            .map(|last| *last + ms(100))
            .filter(|next| *next <= STOP_WAIT)
        {
            wanted.push(next);
        }
        assert_eq!(looks, wanted);
        // A group gone at the third look is seen gone then, and not waited for.
        let began = tokio::time::Instant::now();
        let mut count = 0;
        let gone = super::gone_within(STOP_WAIT, || {
            count += 1;
            let left = count < 3;
            async move { Ok(left) }
        })
        .await;
        assert_eq!((gone, began.elapsed()), (Ok(true), ms(7)));
        // A look that fails is why, at once.
        let gone = super::gone_within(STOP_WAIT, || async { Err("no look".to_string()) }).await;
        assert_eq!(gone, Err("no look".to_string()));
    }

    /// Whether the process runs: it is there, and not a zombie waiting to be reaped.
    async fn runs(process: u32) -> bool {
        (ps(&["-o", "stat=", "-p", &process.to_string()]).await).is_some_and(|stat| !stat.starts_with('Z'))
    }

    /// A command that starts what makes a process group of its own and says its number, as a command line's command
    /// does, then does `then`: perl puts itself in a group of its own before it says its number, so that the number
    /// said is that of a group made.
    fn making_a_group(then: &str) -> Command {
        let mut command = Command::new("sh");
        let made = r#"perl -e 'setpgrp; print "$$\n"; exec "sleep", "1000"' &"#;
        command.args(["-c", &format!("{made} {then}")]);
        command
    }

    /// Whether the process is gone within ten seconds, as one sent TERM ends and is reaped.
    async fn gone(process: u32) -> bool {
        let began = std::time::Instant::now();
        while runs(process).await {
            if began.elapsed() > Duration::from_secs(10) {
                let _ = std::process::Command::new("kill")
                    .args(["-s", "KILL", &process.to_string()])
                    .status();
                return false;
            }
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        true
    }

    // What a program started in a process group of its own, as Codex's command line runs its model's commands, is
    // stopped with the program when the program is told to stop: the stop of the program's group alone does not reach
    // it. Fails where only the program's own group is stopped. Well under a second: the stop comes as soon as the
    // group is made.
    #[tokio::test]
    async fn a_group_a_descendant_made_is_stopped_with_its_program() {
        let (enough, got_enough) = oneshot::channel();
        let mut enough = Some(enough);
        let mut made = None;
        let mut each = |line: &[u8]| {
            made = String::from_utf8_lossy(line).trim().parse::<u32>().ok();
            if let Some(enough) = enough.take() {
                let _ = enough.send(());
            }
        };
        let ran = streamed(
            making_a_group("wait"),
            None,
            None,
            &mut Stop::never(),
            Some(got_enough),
            &mut each,
        )
        .await;
        assert!(matches!(ran, Ok(Ran::Stopped)), "the program was stopped");
        let made = made.expect("the group's number was said");
        assert!(
            gone(made).await,
            "what the program made a group for runs on after its stop"
        );
    }

    // What a program started in a process group of its own is stopped as the program ends by itself, and counted with
    // what it left: once the program has ended, nothing tells what it started from any other group. Fails where only
    // what is left in the program's own group is stopped. The program runs until a noting of what its descendants lead,
    // at the tests' pace, has named the group in the program's file, and then ends. Under half a second alone.
    #[tokio::test]
    async fn a_group_a_descendant_made_is_stopped_as_its_program_ends_by_itself() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(NAMED);
        let noted = format!(
            r#"while ! grep -q "^$! " '{}' 2>/dev/null; do sleep 0.001; done"#,
            file.display()
        );
        let ran = run_with(
            making_a_group(&noted),
            None,
            Some(&file),
            &mut Stop::never(),
            None,
            None,
            QUICK,
        )
        .await
        .expect("the program runs");
        let Ran::Ended { stdout, left, .. } = ran else {
            panic!("the program was stopped");
        };
        let made: u32 = (String::from_utf8_lossy(&stdout).trim().parse()).expect("the group's number was said");
        assert!(
            gone(made).await,
            "what the program made a group for runs on after its end"
        );
        assert!(
            left >= 1,
            "what it made a group for is counted with what the program left"
        );
    }

    /// A program in the directory that writes a line to its file `listed` each time it is run and lists no process, at
    /// once: a lister for a test's pace that counts its listings and takes no time of its own.
    fn counting(dir: &Path) -> &'static str {
        let script = dir.join("ps");
        let text = format!("#!/bin/sh\necho x >> '{}'\n", dir.join("listed").display());
        std::fs::write(&script, text).unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        Box::leak(script.display().to_string().into_boxed_str())
    }

    /// How many times the lister of [`counting`] in the directory was run.
    fn listings(dir: &Path) -> usize {
        // default: a lister never run has written no file.
        std::fs::read_to_string(dir.join("listed")).map_or(0, |listed| listed.lines().count())
    }

    // One listing of the process table at each time serves every program that runs, since the table is the whole
    // machine's: three programs that run together for a tenth of a second, at a fiftieth of a second between listings,
    // have the table listed no more often than the times that passed, and at least once. The lister answers at once, so
    // the times are the pace's alone. Fails where each program lists the table at each time as well, which lists it
    // four times as often with three programs. Under a fifth of a second.
    #[tokio::test]
    async fn one_listing_of_the_process_table_at_each_time_serves_every_program_that_runs() {
        let dir = tempfile::tempdir().unwrap();
        let pace = Pace {
            lister: counting(dir.path()),
            ..QUICK
        };
        async fn run(pace: Pace, stop: &mut Stop) -> Result<Ran, RunFailed> {
            let mut command = Command::new("sh");
            command.args(["-c", "sleep 0.1"]);
            run_with(command, None, None, stop, None, None, pace).await
        }
        let (mut first, mut second, mut third) = (Stop::never(), Stop::never(), Stop::never());
        let began = std::time::Instant::now();
        let ran = tokio::join!(run(pace, &mut first), run(pace, &mut second), run(pace, &mut third));
        let took = began.elapsed();
        for ran in [ran.0, ran.1, ran.2] {
            assert!(
                matches!(ran, Ok(Ran::Ended { left: 0, .. })),
                "each program ends by itself"
            );
        }
        let (listed, times) = (listings(dir.path()), took.as_millis() / pace.note_every.as_millis() + 2);
        assert!(listed >= 1, "the table was not listed in {took:?}");
        assert!(
            listed as u128 <= times,
            "the table was listed {listed} times in {took:?}, at most {times} times"
        );
    }

    // A listing of the process table that does not end within its limit is given up, its program killed, and it is a
    // failure that says so, which the thread that lists for every program says once and lists again at the next
    // time; one whose program fails is a failure too, and one that lists is the table. Fails where a listing that
    // hangs holds the listing for ever. A twentieth of a second alone.
    #[tokio::test]
    async fn a_listing_of_the_processes_that_hangs_is_given_up_within_its_limit() {
        let dir = tempfile::tempdir().unwrap();
        let hanging = dir.path().join("ps");
        std::fs::write(&hanging, "#!/bin/sh\nexec sleep 30\n").unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&hanging, std::fs::Permissions::from_mode(0o755)).unwrap();
        let lister = hanging.display().to_string();
        let given_up = tokio::task::spawn_blocking(move || listed_within(&lister, Duration::from_millis(50)));
        let given_up = (tokio::time::timeout(Duration::from_secs(10), given_up).await)
            .expect("the listing was not given up")
            .expect("the listing ends");
        let why = given_up.expect_err("a listing that hangs");
        assert!(why.contains("did not list the processes within"), "{why}");
        let fails = dir.path().join("fails");
        std::fs::write(&fails, "#!/bin/sh\nexit 2\n").unwrap();
        std::fs::set_permissions(&fails, std::fs::Permissions::from_mode(0o755)).unwrap();
        let failing =
            listed_within(&fails.display().to_string(), Duration::from_secs(10)).expect_err("a lister that fails");
        assert!(failing.contains("failed"), "{failing}");
        let listed = listed_within("ps", Duration::from_secs(10)).expect("the system's ps lists the processes");
        assert!(listed.iter().any(|(pid, ..)| *pid == std::process::id()), "{listed:?}");
    }

    // A program that leaves nothing in its group as it ends is followed by no listing of the process table: a look
    // says the group holds nothing, and only a group that holds something once the time it is given to end has passed
    // has its processes listed and counted. That time is long here, and a group gone sooner is not waited for. Fails
    // where the table is listed to count what is left whatever is left. A few milliseconds.
    #[tokio::test]
    async fn a_program_that_leaves_nothing_is_followed_by_no_listing_of_the_processes() {
        let dir = tempfile::tempdir().unwrap();
        let pace = Pace {
            note_every: Duration::from_secs(3600),
            ending: Duration::from_secs(10),
            lister: counting(dir.path()),
            ..QUICK
        };
        let mut command = Command::new("sh");
        command.args(["-c", "true"]);
        let ran = run_with(command, None, None, &mut Stop::never(), None, None, pace).await;
        assert!(
            matches!(ran, Ok(Ran::Ended { left: 0, .. })),
            "the program ends by itself"
        );
        assert_eq!(listings(dir.path()), 0);
    }

    // A process of the program's group that ends soon after the program, within the time the group is given to be
    // gone once its program has ended, is no process left: it is not counted, and the processes are not listed. The
    // time is long here, and the group is not waited for once it is gone. One that lives on is counted as left, as the
    // tests of what a program leaves hold. Fails where the group is listed, and what is in it counted, as soon as the
    // program has ended. A fiftieth of a second alone.
    #[tokio::test]
    async fn a_process_that_ends_soon_after_its_program_is_not_left_and_lists_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let pace = Pace {
            note_every: Duration::from_secs(3600),
            ending: Duration::from_secs(10),
            lister: counting(dir.path()),
            ..QUICK
        };
        let mut command = Command::new("sh");
        command.args(["-c", "sleep 0.02 >/dev/null 2>&1 &"]);
        let ran = run_with(command, None, None, &mut Stop::never(), None, None, pace).await;
        assert!(matches!(ran, Ok(Ran::Ended { left: 0, .. })), "nothing was left");
        assert_eq!(listings(dir.path()), 0);
    }

    // The engine's own process group is the one the system says it is, as `ps` says it too. Fails where it is another
    // process's or group's number. A few milliseconds.
    #[test]
    fn the_engines_own_group_is_the_one_the_system_says() {
        assert_eq!(own_group(), group_of(std::process::id()));
    }

    // A group that a file of a program left running by a process of the engine that ended notes after the program's
    // own, which a descendant of the program led, is stopped where it is still the one noted, and one noted with
    // another start time is let be. Fails where only the program's own group is stopped. Under a second.
    #[tokio::test]
    async fn a_group_a_descendant_led_that_the_file_notes_is_stopped_as_the_next_engine_starts() {
        let dir = tempfile::tempdir().unwrap();
        let spawn = || {
            let mut made = std::process::Command::new("sleep");
            made.arg("30");
            std::os::unix::process::CommandExt::process_group(&mut made, 0);
            made.spawn().expect("it runs")
        };
        let (mut noted, mut other) = (spawn(), spawn());
        let (noted_id, other_id) = (noted.id(), other.id());
        let at = started(noted_id).await.expect("it started");
        // Reaped as it ends: unreaped, the stopped process would be a zombie of this test's, which `kill -0` takes as
        // alive until the stop's wait has passed.
        let waited = std::thread::spawn(move || noted.wait());
        let file = dir.path().join("left.pgid");
        let text = format!("0\nMon Jan  1 00:00:00 2001\n{noted_id} {at}\n{other_id} Mon Jan  1 00:00:00 2001\n");
        std::fs::write(&file, text).unwrap();
        stop_left(&file, dir.path())
            .await
            .expect("the noted groups are stopped");
        assert!(!file.exists());
        let stopped = (waited.join().expect("the wait ends")).expect("it is waited for");
        assert!(!stopped.success(), "the noted group was stopped");
        assert!(
            alive(other.id()).await,
            "a group noted with another start time was let be"
        );
        other.kill().unwrap();
        other.wait().unwrap();
    }

    #[tokio::test]
    async fn a_left_group_is_stopped_though_its_first_process_has_ended() {
        let dir = tempfile::tempdir().unwrap();
        // The first process starts one that outlives it in its group, and ends.
        let mut first = std::process::Command::new("sh");
        first.current_dir(dir.path());
        std::os::unix::process::CommandExt::process_group(&mut first, 0);
        let output = (first.args(["-c", "sleep 30 >/dev/null 2>&1 & echo $!"]))
            .output()
            .expect("it runs");
        let child: u32 = String::from_utf8_lossy(&output.stdout)
            .trim()
            .parse()
            .expect("the child's number");
        let leader = group_of(child);
        let file = dir.path().join("left.pgid");
        std::fs::write(&file, format!("{leader}\nMon Jan  1 00:00:00 2001\n")).unwrap();
        assert!(alive(leader).await, "the child is alive in the group");
        stop_left(&file, dir.path()).await.expect("the left group is stopped");
        assert!(!file.exists());
        let began = std::time::Instant::now();
        while alive(leader).await {
            assert!(began.elapsed() < Duration::from_secs(10), "the group was not stopped");
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    }

    // A listing of the processes that cannot be made is not a group with none left: it is why, which a program that is not
    // there, one that fails and one that says what is no process each give, and the system's own `ps` gives the group's
    // processes where it is there.
    #[tokio::test]
    async fn a_listing_of_the_processes_that_cannot_be_made_is_why_and_not_a_group_with_none_left() {
        let own = group_of(std::process::id());
        let listed = listing("ps", own).await.expect("the system's ps lists the processes");
        assert!(listed.contains(&std::process::id()), "{listed:?}");
        // The largest process number, which no process has. Not u32::MAX: while processes end, `ps` has printed a
        // process's group as 4294967295, beside parent 0 and session -1, so a listing can find one in that group
        // (process-listing-test-flake.md in research/).
        let none = i32::MAX.cast_unsigned();
        assert_eq!(listing("ps", none).await, Ok(Vec::new()), "a group with none in it");
        let not_there = listing("/nonexistent/ps", own).await.expect_err("no such program");
        assert!(not_there.contains("could not be run"), "{not_there}");
        let failing = listing("false", own).await.expect_err("a program that fails");
        assert!(failing.contains("failed listing the processes"), "{failing}");
        let echoing = listing("echo", own)
            .await
            .expect_err("a program that says no processes");
        assert!(echoing.contains("no process and its group"), "{echoing}");
    }

    /// A process group led by a process of another user's than the tests', other than the first process's.
    fn others_group() -> u32 {
        let own = rustix::process::geteuid().as_raw();
        let shown = (std::process::Command::new("ps").args(["-A", "-o", "pid=,pgid=,uid="]))
            .output()
            .expect("ps runs");
        let listed = String::from_utf8_lossy(&shown.stdout).into_owned();
        (listed.lines())
            .filter_map(|line| {
                let words: Vec<u32> = line.split_whitespace().filter_map(|word| word.parse().ok()).collect();
                match words[..] {
                    [pid, pgid, uid] if pid == pgid && pid > 1 && uid != own => Some(pid),
                    _ => None,
                }
            })
            .next()
            .expect("a process of another user's leads a group of its own")
    }

    // A signal goes to the whole process group named, and a look says whether the group, or the one process, is there,
    // by the system's calls: TERM sent to a group ends both its processes, the leader and one it started; with the
    // leader gone and the other left, the group is there and the leader is not; once both are gone neither is; a number
    // no process has is not there, nor are 0 and 1, which the calls take for the engine's own group and for every
    // process. A group led by a process of another user's is there, and a signal to it is refused, saying
    // so, where the tests do not run as root; its leader alone is no process of the engine's, and is taken as not
    // there. Fails where a signal is not sent, goes to the leader alone, or a look asks of the group what it should of
    // the process, or the other way, or where a group the engine may not signal is taken as gone. A few milliseconds.
    #[tokio::test]
    async fn a_signal_goes_to_the_whole_group_and_a_look_tells_a_group_from_a_process() {
        let mut command = std::process::Command::new("sh");
        command.args(["-c", "sleep 30 & echo $!; wait"]);
        command.stdout(Stdio::piped());
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        let mut leader = command.spawn().expect("the group starts");
        let group = leader.id();
        let mut said = String::new();
        let mut out = leader.stdout.take().expect("its output");
        while !said.ends_with('\n') {
            let mut byte = [0u8];
            std::io::Read::read_exact(&mut out, &mut byte).expect("it says the other's number");
            said.push(byte[0] as char);
        }
        let other: u32 = said.trim().parse().expect("the other's number");
        assert_eq!(super::alive(group).await, Ok(true));
        assert_eq!(super::alive_process(group).await, Ok(true));
        assert_eq!(super::alive_process(other).await, Ok(true));
        signal(group, Signal::TERM).await;
        leader.wait().expect("the leader ends");
        assert!(gone(other).await, "the process the leader started was not told TERM");
        // Ended, the process the leader started is the system's to reap, and a look counts it until then.
        let began = std::time::Instant::now();
        while super::alive(group).await == Ok(true) && began.elapsed() < Duration::from_secs(10) {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert_eq!(super::alive(group).await, Ok(false), "a group with none left");
        assert_eq!(super::alive_process(group).await, Ok(false), "a process reaped");
        assert_eq!(super::alive(NO_SUCH).await, Ok(false));
        assert_eq!(super::alive_process(NO_SUCH).await, Ok(false));
        assert_eq!(
            super::alive(0).await,
            Ok(false),
            "0 names no group, though the call takes it for the engine's"
        );
        assert_eq!(
            super::alive(1).await,
            Ok(false),
            "1 names no group, though the call takes it for every process"
        );
        assert_eq!(super::alive(u32::MAX).await, Ok(false));
        let root = rustix::process::geteuid().as_raw() == 0;
        let others = others_group();
        assert_eq!(super::alive(others).await, Ok(true), "another user's group is there");
        assert_eq!(
            super::alive_process(others).await,
            Ok(root),
            "another user's process is no process of the engine's"
        );
        // CONT does nothing to a process that runs, so the other user's group is not disturbed where it is taken.
        let refused = signal(others, Signal::CONT).await;
        assert_eq!(refused.is_some(), !root, "{refused:?}");
        // With the leader gone and the process it started left, the group is there and the leader is not.
        let mut command = std::process::Command::new("sh");
        command.args(["-c", "sleep 30 >/dev/null 2>&1 & echo $!"]);
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        let output = command.output().expect("it runs");
        let left: u32 = String::from_utf8_lossy(&output.stdout)
            .trim()
            .parse()
            .expect("its number");
        let group = group_of(left);
        assert_eq!(super::alive(group).await, Ok(true), "the group holds the one left");
        assert_eq!(super::alive_process(group).await, Ok(false), "its leader is gone");
        signal(group, Signal::KILL).await;
        assert!(gone(left).await, "the group was not told KILL");
    }

    // What `ps` and `lsof` cannot say is why, and is not that there is no such process: a program that cannot be
    // run and one that ends in a way of its own are each a failure, while `ps` ending with 1 and printing nothing is its
    // way of saying there is no such process. Fails where a failure to ask is read as a process that is not there.
    #[tokio::test]
    async fn a_process_that_cannot_be_asked_about_is_why_and_not_a_process_that_is_not_there() {
        let not_there = ps_of(Purpose::ProcessLook("/nonexistent/ps"), &["-p", "1"])
            .await
            .expect_err("no such program");
        assert!(not_there.contains("could not be run"), "{not_there}");
        let other = ps_of(Purpose::ProcessLook("sh"), &["-c", "exit 2"])
            .await
            .expect_err("a program that ends with 2");
        assert!(other.contains("failed"), "{other}");
        assert_eq!(
            ps_of(Purpose::ProcessLook("sh"), &["-c", "exit 1"]).await,
            Ok(None),
            "ps's own word for no such process"
        );
        assert_eq!(
            ps_of(Purpose::ProcessLook("echo"), &["  a b  "]).await,
            Ok(Some("a b".to_string())),
            "what ps prints, without the blanks around it"
        );
        assert!(super::started(std::process::id()).await.expect("ps runs").is_some());
        let dir = tempfile::tempdir().unwrap();
        let none = dir.path().join("no-proc");
        let no_lsof = cwd_by(1, &none, "/nonexistent/lsof")
            .await
            .expect_err("no /proc and no lsof");
        assert!(no_lsof.contains("could not be run"), "{no_lsof}");
        assert_eq!(
            cwd_by(1, dir.path(), "/nonexistent/lsof").await,
            Ok(None),
            "no such process in /proc"
        );
        std::fs::create_dir_all(dir.path().join("7")).unwrap();
        std::os::unix::fs::symlink("/somewhere", dir.path().join("7").join("cwd")).unwrap();
        assert_eq!(
            cwd_by(7, dir.path(), "/nonexistent/lsof").await,
            Ok(Some(std::path::PathBuf::from("/somewhere")))
        );
        let own = super::cwd(std::process::id()).await.expect("the directory is read");
        assert_eq!(
            own.map(|own| std::fs::canonicalize(own).unwrap()),
            Some(std::fs::canonicalize(std::env::current_dir().unwrap()).unwrap())
        );
    }

    // A group file the engine cannot write is a group nothing would stop after a stop of the engine: the program is stopped
    // as it begins and the run fails saying so, where it was only said on the engine's standard error.
    #[tokio::test]
    async fn a_group_that_cannot_be_written_down_is_stopped_as_its_program_begins_and_the_run_fails() {
        let dir = tempfile::tempdir().unwrap();
        let pid = dir.path().join("pid");
        let under_a_file = dir.path().join("a-file");
        std::fs::write(&under_a_file, b"").unwrap();
        let mut command = Command::new("sh");
        command.args(["-c", &format!("echo $$ > '{}'; exec sleep 30", pid.display())]);
        let ran = run(
            command,
            None,
            Some(&under_a_file.join("group.pgid")),
            &mut Stop::never(),
        )
        .await;
        let Err(why) = ran else {
            panic!("the run did not fail");
        };
        assert!(why.contains("could not be written down"), "{why}");
        let began = std::time::Instant::now();
        if let Ok(text) = std::fs::read_to_string(&pid) {
            let pid: u32 = text.trim().parse().expect("the program's number");
            while runs(pid).await {
                assert!(
                    began.elapsed() < Duration::from_secs(10),
                    "the program was left running"
                );
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
        }
    }

    // A file that names the group is read or it is why: one that cannot be read leaves what it names running and says so,
    // and one that names no group, or notes a line that is no group after the program's, is taken away and says that
    // nothing was stopped by it.
    #[tokio::test]
    async fn a_file_of_a_left_group_that_cannot_be_read_or_names_no_group_fails_saying_so() {
        let dir = tempfile::tempdir().unwrap();
        let unreadable = dir.path().join("unreadable.pgid");
        std::fs::create_dir(&unreadable).unwrap();
        let why = stop_left(&unreadable, dir.path())
            .await
            .expect_err("a directory is no file to read");
        assert!(
            why.contains("could not be read, so what it names is left running"),
            "{why}"
        );
        assert!(unreadable.exists(), "the file is left where it cannot be read");
        let garbled = dir.path().join("garbled.pgid");
        std::fs::write(&garbled, "not a number\n").unwrap();
        let why = stop_left(&garbled, dir.path()).await.expect_err("it names no group");
        assert!(why.contains("named no process group"), "{why}");
        assert!(!garbled.exists(), "a file no look would mend is taken away");
        let noted = dir.path().join("noted.pgid");
        std::fs::write(&noted, "0\nMon Jan  1 00:00:00 2001\nnot a group\n").unwrap();
        let why = stop_left(&noted, dir.path())
            .await
            .expect_err("it notes a line that is no group");
        assert!(why.contains("noted a line that is no process group"), "{why}");
        assert!(!noted.exists(), "a file no look would mend is taken away");
        assert_eq!(stop_left(&dir.path().join("none.pgid"), dir.path()).await, Ok(()));
    }

    #[tokio::test]
    async fn a_file_naming_a_group_that_is_not_ours_is_taken_away_and_nothing_signalled() {
        let dir = tempfile::tempdir().unwrap();
        let mut other = std::process::Command::new("sleep");
        other.arg("30");
        std::os::unix::process::CommandExt::process_group(&mut other, 0);
        let mut other = other.spawn().expect("it runs");
        let group = other.id();
        let file = dir.path().join("stale.pgid");
        // Its number, with a start time it does not have: the number came round to another group.
        std::fs::write(&file, format!("{group}\nMon Jan  1 00:00:00 2001\n")).unwrap();
        stop_left(&file, dir.path())
            .await
            .expect("a group that is not ours is let be");
        assert!(!file.exists(), "the stale file is taken away");
        assert!(alive(group).await, "the other group was let be");
        // Nor is the engine's own group signalled, whatever the file says.
        let own = group_of(std::process::id());
        let started = started(std::process::id()).await.unwrap_or_default();
        std::fs::write(&file, format!("{own}\n{started}\n")).unwrap();
        stop_left(&file, dir.path()).await.expect("our own group is let be");
        assert!(alive(own).await);
        other.kill().unwrap();
        other.wait().unwrap();
    }

    /// The process group of the process, as `ps` gives it.
    fn group_of(process: u32) -> u32 {
        let shown = std::process::Command::new("ps")
            .args(["-o", "pgid=", "-p", &process.to_string()])
            .output()
            .expect("ps runs");
        String::from_utf8_lossy(&shown.stdout).trim().parse().expect("a group")
    }

    // A program that does not end within its limit is given up at its limit, and killed. The runtime's clock is stopped,
    // and is held until the program has said its number: then it moves on to the limit as soon as nothing else is to be
    // done, so that the limit passes at once, and a run given up at another time is told by that clock.
    #[tokio::test(start_paused = true)]
    async fn a_program_that_does_not_end_within_its_limit_is_given_up_and_killed() {
        let dir = tempfile::tempdir().unwrap();
        let pid = dir.path().join("pid");
        let mut command = Command::new("sh");
        command.args(["-c", &format!("echo $$ > '{}'; exec sleep 30", pid.display())]);
        let began = std::time::Instant::now();
        let clock = tokio::time::Instant::now();
        let (given_up, ()) = tokio::join!(output(command, Duration::from_millis(500)), held_until(&pid));
        let waited = clock.elapsed();
        tokio::time::resume();
        let given_up = given_up.expect_err("given up");
        assert!(matches!(given_up, Unrun::Timeout(_)), "{given_up:?}");
        assert!(
            Duration::from_millis(500) <= waited && waited < Duration::from_secs(1),
            "given up {waited:?} after it began, not at its limit of half a second"
        );
        assert!(began.elapsed() < Duration::from_secs(10));
        let pid: u32 = std::fs::read_to_string(&pid).unwrap().trim().parse().unwrap();
        let gone = std::time::Instant::now();
        while alive_process(pid).await {
            assert!(gone.elapsed() < Duration::from_secs(10), "the program was not killed");
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        let mut quick = Command::new("sh");
        quick.args(["-c", "echo done"]);
        let ended = output(quick, Duration::from_secs(10)).await.expect("it ends");
        assert_eq!(String::from_utf8_lossy(&ended.stdout), "done\n");
    }

    // A program that has ended and left a process in its group holding its output and its error is given at its end,
    // with all it printed, and what it left is stopped: not at the limit, which the program's end is no cause for. The
    // limit is ten seconds of the real clock; a run that waits for what the program left lasts that long and fails.
    #[tokio::test]
    async fn a_program_that_ended_leaving_a_process_holding_its_pipes_is_given_at_its_end() {
        let dir = tempfile::tempdir().unwrap();
        let left = dir.path().join("left");
        let mut command = Command::new("sh");
        command.args([
            "-c",
            &format!(
                "sleep 1000 & echo $! > '{}'; echo printed; echo said >&2",
                left.display()
            ),
        ]);
        let began = std::time::Instant::now();
        let given = output(command, Duration::from_secs(10)).await;
        let took = began.elapsed();
        let left: u32 = std::fs::read_to_string(&left).unwrap().trim().parse().unwrap();
        let still = runs(left).await;
        let _ = std::process::Command::new("kill")
            .args(["-s", "KILL", &left.to_string()])
            .status();
        let given = given.expect("the program's end is given");
        assert_eq!(String::from_utf8_lossy(&given.stdout), "printed\n");
        assert_eq!(String::from_utf8_lossy(&given.stderr), "said\n");
        assert!(took < Duration::from_secs(5), "the end was given after {took:?}");
        assert!(!still, "what the program left runs on after its end was given");
    }

    /// A command that starts what makes a process group of its own, writes the number of that group into the file, and
    /// goes on holding the command's output and error, and then ends, once the file says the group is made: what a
    /// program that is gone leaves holding its pipes, out of the program's own group.
    fn leaving_a_group_of_its_own(file: &Path) -> Command {
        let mut command = Command::new("sh");
        let made = format!(
            r#"perl -e 'setpgrp; open F, ">", $ARGV[0]; print F "$$\n"; close F; exec "sleep", "1000"' '{file}' &
while [ ! -s '{file}' ]; do sleep 0.001; done"#,
            file = file.display()
        );
        command.args(["-c", &format!("{made}\necho printed")]);
        command
    }

    /// Kills the group the file names, once the file says it, and says whether it was still there.
    async fn killed_left(file: &Path) -> bool {
        held_until(file).await;
        let group: u32 = std::fs::read_to_string(file).unwrap().trim().parse().unwrap();
        let there = alive(group).await;
        let _ = std::process::Command::new("kill")
            .args(["-s", "KILL", &format!("-{group}")])
            .status();
        there
    }

    // What a program left holding its pipes in a process group of its own is not waited for once the program has ended:
    // its output is all that is in the pipes at its end, as a program run for its output is given it. The limit is ten
    // seconds of the real clock; a run that waits for what was left lasts that long and fails.
    #[tokio::test]
    async fn a_program_that_ended_leaving_a_process_in_a_group_of_its_own_holding_its_pipes_is_given_at_its_end() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("left");
        let began = std::time::Instant::now();
        let given = output(leaving_a_group_of_its_own(&file), Duration::from_secs(10)).await;
        let took = began.elapsed();
        killed_left(&file).await;
        let given = given.expect("the program's end is given");
        assert_eq!(String::from_utf8_lossy(&given.stdout), "printed\n");
        assert!(took < Duration::from_secs(1), "the end was given after {took:?}");
    }

    // The same for a round of the agents' program: the end of a program whose descendant made a group of its own and
    // holds its pipes is given at the end of the program, though no noting of the groups has named that group. Fails
    // where the output is read to its end alone. Ten seconds of the real clock at most.
    #[tokio::test]
    async fn a_round_that_ended_leaving_a_process_in_a_group_of_its_own_holding_its_pipes_is_given_at_its_end() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("left");
        let ran = tokio::time::timeout(
            Duration::from_secs(10),
            run_with(
                leaving_a_group_of_its_own(&file),
                None,
                None,
                &mut Stop::never(),
                None,
                None,
                QUICK,
            ),
        )
        .await;
        killed_left(&file).await;
        let ran = ran.expect("the end of the program is given within ten seconds");
        let Ok(Ran::Ended { stdout, .. }) = ran else {
            panic!("the program did not end by itself");
        };
        assert_eq!(String::from_utf8_lossy(&stdout), "printed\n");
    }

    // A program given up at its limit is stopped with what it started in its group, not alone: a process of its group
    // that holds nothing of the engine's is left running by a kill of the program alone. The runtime's clock is stopped
    // and is held until the program has said its number, as in the test above, so that the limit passes at once.
    #[tokio::test(start_paused = true)]
    async fn a_program_given_up_at_its_limit_is_stopped_with_what_it_started() {
        let dir = tempfile::tempdir().unwrap();
        let started = dir.path().join("started");
        let mut command = Command::new("sh");
        command.args([
            "-c",
            &format!("sleep 1000 >/dev/null 2>&1 & echo $! > '{}'; wait", started.display()),
        ]);
        let (given_up, ()) = tokio::join!(output(command, Duration::from_secs(30)), held_until(&started));
        tokio::time::resume();
        let given_up = given_up.expect_err("given up");
        assert!(matches!(given_up, Unrun::Timeout(_)), "{given_up:?}");
        let started: u32 = std::fs::read_to_string(&started).unwrap().trim().parse().unwrap();
        assert!(
            gone(started).await,
            "what the program started runs on after it was given up"
        );
    }

    // What a pipe holds as its program has ended is taken whole, with its end, though the runtime looked at the pipe
    // while it held nothing, and its driver has not run since the program wrote and ended. Fails where what the pipe held
    // is not all taken, or its end not seen. A few milliseconds; the runtime has one thread, so its driver cannot run in
    // between. In this runtime a look by the runtime's own reading takes the bytes too, so this test cannot tell the two.
    #[tokio::test]
    async fn a_pipe_is_taken_of_what_it_holds_though_the_runtime_has_not_been_told_of_it() {
        use std::io::Write;
        let mut program = std::process::Command::new("sh")
            .args(["-c", "read line; printf 'all of it'"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("sh starts");
        let mut pipe = tokio::process::ChildStdout::from_std(program.stdout.take().unwrap()).unwrap();
        let mut taken = Taken::new(None, true);
        assert!(
            tokio::time::timeout(Duration::ZERO, pull(&mut pipe, &mut taken))
                .await
                .is_err(),
            "the pipe holds nothing yet"
        );
        program.stdin.take().unwrap().write_all(b"go\n").unwrap();
        program.wait().expect("sh ends");
        drain(&pipe, &mut taken);
        assert_eq!(String::from_utf8_lossy(&taken.kept), "all of it");
        assert!(taken.closed, "its writer has ended, and so has the pipe");
    }

    // The step that waits for a program's end takes of its pipes what they hold, whichever it looks at first, the
    // reading of the pipes or the end of the program: pipes that already hold what a program wrote and its end, which
    // nothing has read, with an end that is there at once, give all of it every time. The two are looked at in an order
    // that changes at each time, so it is run many times. Fails where the step does not take what the pipes hold once the
    // program has ended: it then gives nothing about half the times. No program is started.
    #[tokio::test]
    async fn the_step_takes_of_the_pipes_what_they_hold_as_the_program_ends() {
        use std::io::Write;
        use std::os::fd::OwnedFd;
        for _ in 0..64 {
            let ((out_read, mut out_write), (err_read, mut err_write)) =
                (std::io::pipe().unwrap(), std::io::pipe().unwrap());
            out_write.write_all(b"all of it").unwrap();
            err_write.write_all(b"said").unwrap();
            drop((out_write, err_write));
            let stdout =
                tokio::process::ChildStdout::from_std(std::process::ChildStdout::from(OwnedFd::from(out_read)))
                    .unwrap();
            let stderr =
                tokio::process::ChildStderr::from_std(std::process::ChildStderr::from(OwnedFd::from(err_read)))
                    .unwrap();
            let mut pipes = with_taken(Taken::new(None, true), Taken::new(None, true));
            pipes.stdout = Some(stdout);
            pipes.stderr = Some(stderr);
            pipes.until("it", async { Ok::<_, String>(()) }).await.unwrap();
            let (stdout, stderr) = pipes.into_kept("it").unwrap();
            assert_eq!(String::from_utf8_lossy(&stdout), "all of it");
            assert_eq!(String::from_utf8_lossy(&stderr), "said");
        }
    }

    // The lines of a pipe are given on as they end, whole, whatever the pieces they come in, and the last one that
    // ends with no line break is given when the pipe ends.
    #[test]
    fn lines_are_given_on_whole_whatever_the_pieces_they_come_in() {
        let mut seen: Vec<Vec<u8>> = Vec::new();
        let mut each = |line: &[u8]| seen.push(line.to_vec());
        let mut taken = Taken::new(Some(&mut each), true);
        taken.take(b"one\ntw");
        taken.take(b"o\n\nthr");
        taken.take(b"ee");
        taken.finish();
        drop(taken);
        assert_eq!(seen, [b"one".to_vec(), b"two".to_vec(), Vec::new(), b"three".to_vec()]);
    }

    // A program that ends with much in its pipes, more than they hold at one time, gives all of it, whether it is
    // run for what it prints or as a round. Green before the change too: it holds that what is read as the program
    // runs, and what the pipes hold as it ends, are one output.
    #[tokio::test]
    async fn a_program_that_ends_with_much_in_its_pipes_gives_all_of_it() {
        let print = || {
            let mut command = Command::new("sh");
            command.args(["-c", "head -c 300000 /dev/zero; head -c 200000 /dev/zero >&2"]);
            command
        };
        let given = output(print(), Duration::from_secs(30)).await.expect("it ends");
        assert_eq!((given.stdout.len(), given.stderr.len()), (300_000, 200_000));
        let ran = run(print(), None, None, &mut Stop::never()).await.expect("it runs");
        let Ran::Ended { stdout, stderr, .. } = ran else {
            panic!("the program was stopped");
        };
        assert_eq!((stdout.len(), stderr.len()), (300_000, 200_000));
    }

    // A short command that leaves nothing in its group as it ends is followed by no listing of the process table, as a
    // round's program is not. Fails where the table is listed whatever is left. A few milliseconds.
    #[tokio::test]
    async fn a_short_command_that_leaves_nothing_is_followed_by_no_listing_of_the_processes() {
        let dir = tempfile::tempdir().unwrap();
        let pace = Pace {
            ending: Duration::from_secs(10),
            lister: counting(dir.path()),
            ..QUICK
        };
        let mut command = Command::new("sh");
        command.args(["-c", "echo done"]);
        let given = output_with(command, &[], Duration::from_secs(10), pace)
            .await
            .expect("it ends");
        assert_eq!(String::from_utf8_lossy(&given.stdout), "done\n");
        assert_eq!(listings(dir.path()), 0);
    }

    // A short command whose run is dropped while it runs has its whole group killed, as the engine's stop drops it: a
    // kill of the program alone leaves what it started. Fails where only the program is killed.
    #[tokio::test]
    async fn a_short_command_dropped_while_it_runs_has_its_group_killed() {
        let dir = tempfile::tempdir().unwrap();
        let started = dir.path().join("started");
        let mut command = Command::new("sh");
        command.args([
            "-c",
            &format!("sleep 1000 >/dev/null 2>&1 & echo $! > '{}'; wait", started.display()),
        ]);
        let mut run = Box::pin(output(command, Duration::from_secs(60)));
        tokio::select! {
            _ = &mut run => panic!("the command does not end by itself"),
            () = held_until(&started) => {}
        }
        drop(run);
        let started: u32 = std::fs::read_to_string(&started).unwrap().trim().parse().unwrap();
        assert!(
            gone(started).await,
            "what the command started runs on after its run was dropped"
        );
    }

    /// Whether the process is gone within ten seconds, in a thread that waits for it; it is killed where it is not.
    fn gone_in_a_thread(process: u32) -> bool {
        let began = std::time::Instant::now();
        loop {
            let said = std::process::Command::new("ps")
                .args(["-o", "stat=", "-p", &process.to_string()])
                .output()
                .expect("ps runs");
            let stat = String::from_utf8_lossy(&said.stdout);
            if stat.trim().is_empty() || stat.trim().starts_with('Z') {
                return true;
            }
            if began.elapsed() > Duration::from_secs(10) {
                // default: the process is only killed so that a failed test leaves none behind.
                let _ = std::process::Command::new("kill")
                    .args(["-s", "KILL", &process.to_string()])
                    .status();
                return false;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// The process number a shell command of a test wrote in the file as it began.
    fn said_process(file: &Path) -> u32 {
        std::fs::read_to_string(file)
            .expect("the command said its process")
            .trim()
            .parse()
            .expect("a process number")
    }

    /// A shell command that starts a process that sleeps, says its number in the file, prints `done` and ends: the
    /// process holds the command's pipes after it ended.
    fn leaving_a_process(file: &Path) -> std::process::Command {
        let mut command = std::process::Command::new("sh");
        command.args(["-c", &format!("sleep 1000 & echo $! > '{}'; echo done", file.display())]);
        command
    }

    /// Runs a command that ends leaving a process holding its pipes by [`output_blocking`], and says it is given at its
    /// end with what it printed and what it left is stopped.
    fn a_run_ends_with_the_program_and_stops_what_it_left() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("left");
        let began = std::time::Instant::now();
        let ran = output_blocking(leaving_a_process(&file), &[], Duration::from_secs(60)).expect("the command ends");
        let took = began.elapsed();
        let left = said_process(&file);
        let stopped = gone_in_a_thread(left);
        assert_eq!(String::from_utf8_lossy(&ran.stdout), "done\n");
        assert!(ran.status.success(), "{ran:?}");
        assert!(took < Duration::from_secs(10), "the command was waited for {took:?}");
        assert!(stopped, "what the command left runs on after it ended");
    }

    // A short command waited for in a plain thread is given at its end with what it printed though a process it left
    // holds its pipes, and what it left is stopped: the end of its pipes is not waited for, as the standard library's
    // `output` does, to the thousand seconds the process sleeps. Fails where the command is read to the end of its pipes
    // or what it left runs on. A few milliseconds.
    #[test]
    fn a_short_command_run_in_a_thread_is_given_at_its_end_and_what_it_left_is_stopped() {
        a_run_ends_with_the_program_and_stops_what_it_left();
    }

    // The same in a thread of a runtime that runs tasks, as the engine's places that wait for a command are: a runtime
    // may not be started in a thread that a runtime runs a task in, so the run has a thread of its own. Fails where the
    // run is started in the caller's thread.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_short_command_run_in_a_task_s_thread_is_given_at_its_end_and_what_it_left_is_stopped() {
        a_run_ends_with_the_program_and_stops_what_it_left();
    }

    // A short command waited for in a thread that does not end within its limit is stopped with what it started in its
    // group and said not to have ended, whatever it was run from: the run has a thread of its own either way, which the
    // test above and the one below show for a run that ends and for one that is given up, so this one is run once. Fails
    // where only the program is killed, the limit is not kept or what it started is left running. The input is given to a
    // command by the same call, which `blocking_found`'s test reads back. A tenth of a second of the real clock and a
    // little over: the shell starts what it holds in a few milliseconds, which the limit leaves ten times over; the kind
    // of the failure is told, not its words, which say whole seconds.
    #[test]
    fn a_short_command_run_in_a_thread_that_does_not_end_is_given_up_at_its_limit_with_its_group() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("started");
        let mut command = std::process::Command::new("sh");
        command.args([
            "-c",
            &format!("sleep 1000 >/dev/null 2>&1 & echo $! > '{}'; wait", file.display()),
        ]);
        let began = std::time::Instant::now();
        let given_up = output_blocking(command, &[], Duration::from_millis(100)).expect_err("given up");
        let took = began.elapsed();
        let started = said_process(&file);
        let stopped = gone_in_a_thread(started);
        let Unrun::Timeout(why) = given_up else {
            panic!("not said to be given up at its limit: {given_up:?}");
        };
        assert!(why.contains("was stopped"), "{why}");
        assert!(took < Duration::from_secs(8), "the command was waited for {took:?}");
        assert!(stopped, "what the command started runs on after it was given up");
    }

    // A command that cannot be started is said so by its name and the system's words. Fails where it is said as a
    // command that ended.
    #[test]
    fn a_short_command_that_cannot_be_started_in_a_thread_is_said_so() {
        let unrun = output_blocking(
            std::process::Command::new("/nowhere/no-such-program"),
            &[],
            Duration::from_secs(5),
        )
        .expect_err("it cannot be run");
        let Unrun::Cannot(why) = unrun else {
            panic!("not said to be one that cannot be run: {unrun:?}");
        };
        assert!(why.contains("cannot be run"), "{why}");
        assert!(why.contains("/nowhere/no-such-program"), "{why}");
    }

    // A runtime dropped while a blocking task of it runs a short command waits for the task, so a command run in a
    // thread is waited for to its end or its limit as the engine stops in order, and then it has been given up as one
    // that did not end, its group gone: the limit is what bounds the stop. It is also the run of a command given up from
    // a thread of a runtime. Fails where the runtime does not wait, the command is not given up or its group is left
    // running. A tenth of a second of the real clock and a little over.
    #[test]
    fn a_runtime_dropped_while_a_short_command_runs_in_a_thread_waits_for_it_to_its_limit() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("started");
        let mut command = std::process::Command::new("sh");
        command.args(["-c", &format!("echo $$ > '{}'; exec sleep 1000", file.display())]);
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap();
        let (sent, ended) = std::sync::mpsc::channel();
        let began = std::time::Instant::now();
        drop(runtime.spawn_blocking(move || {
            // default: the test holds the receiver until after the runtime is dropped, so the send cannot fail.
            let _ = sent.send(output_blocking(command, &[], Duration::from_millis(100)));
        }));
        while !std::fs::read_to_string(&file).is_ok_and(|text| text.ends_with('\n')) {
            assert!(began.elapsed() < Duration::from_secs(10), "the command did not begin");
            std::thread::sleep(Duration::from_millis(2));
        }
        drop(runtime);
        // The run began after `began` and ends at its limit at the soonest, so a runtime that did not wait is back sooner.
        let waited = began.elapsed();
        let started = said_process(&file);
        let stopped = gone_in_a_thread(started);
        let given_up = ended.try_recv().expect("the task ended before the runtime was dropped");
        assert!(
            waited >= Duration::from_millis(100),
            "the runtime did not wait: {waited:?}"
        );
        assert!(matches!(given_up, Err(Unrun::Timeout(_))), "{given_up:?}");
        assert!(stopped, "the command runs on after the runtime was dropped");
    }

    // A shell given an environment of its own is started by its path, so that the standard library starts it with
    // `posix_spawn`, not `fork`. It builds a command and starts nothing.
    #[test]
    fn a_shell_command_is_started_by_the_path_of_sh() {
        let shell = shell("true", Path::new("/"), &[]);
        let program = Path::new(shell.as_std().get_program());
        assert!(program.is_absolute(), "{}", program.display());
        assert_eq!(program.file_name(), Some(std::ffi::OsStr::new("sh")));
        assert_eq!(crate::programs::named(program.as_os_str()), "sh");
        // It is given the engine's own home, where the toolchain's cache is, and not the agents' empty one: it runs the
        // commands a project's declaration names (decision agents-have-a-home-of-their-own).
        let given = (shell.as_std().get_envs())
            .find(|(name, _)| *name == "HOME")
            .and_then(|(_, value)| value)
            .map(|value| value.to_string_lossy().into_owned());
        let engine = (crate::programs::engine().iter())
            .find(|(name, _)| name == "HOME")
            .map(|(_, value)| value.clone());
        assert_eq!(given, engine);
    }

    /// The output of a shell given this script, as [`output_until`] gives it, answered by a line that holds `answer`.
    async fn until(script: &str, limit: Duration) -> Result<std::process::Output, Unrun> {
        let mut command = Command::new("sh");
        command.arg("-c").arg(script);
        let answered = |line: &[u8]| String::from_utf8_lossy(line).contains("answer");
        output_until(command, b"first\nsecond\n", limit, &answered).await
    }

    // A program that answers and then runs on, holding its input, is stopped once it has answered, with what it printed
    // up to its answer; one that ends with no answer gives what it printed and its end; one that neither answers nor
    // ends is stopped at the limit and said not to have answered. Fails where the answer is waited for past the
    // program's end of its own, the program is left running, or a silent program holds the engine.
    #[tokio::test]
    async fn a_program_is_read_until_it_answers_and_then_stopped_and_one_that_does_not_answer_is_stopped_at_the_limit()
    {
        let began = std::time::Instant::now();
        let answered = until(
            "read a; read b; echo hello; echo answer; exec sleep 30",
            Duration::from_secs(20),
        )
        .await
        .unwrap();
        assert_eq!(String::from_utf8_lossy(&answered.stdout), "hello\nanswer\n");
        assert!(!answered.status.success(), "stopped, not ended by itself");
        assert!(began.elapsed() < Duration::from_secs(10), "{:?}", began.elapsed());
        let ended = until("read a; echo only; echo oops >&2; exit 3", Duration::from_secs(20))
            .await
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&ended.stdout), "only\n");
        assert_eq!(String::from_utf8_lossy(&ended.stderr), "oops\n");
        assert_eq!(ended.status.code(), Some(3));
        let silent = until("exec sleep 30", Duration::from_millis(30)).await;
        assert!(matches!(silent, Err(Unrun::Timeout(_))), "{silent:?}");
    }

    // A program read until it answers that ends with no answer, leaving a process holding its pipes, is given at its end
    // with what it printed, and what it left is stopped: the end of its pipes is not waited for to the limit. Fails where
    // the output is read to its end alone. Twenty seconds of the real clock at most.
    #[tokio::test]
    async fn a_program_read_until_it_answers_that_ends_leaving_a_process_holding_its_pipes_is_given_at_its_end() {
        let dir = tempfile::tempdir().unwrap();
        let left = dir.path().join("left");
        let mut command = Command::new("sh");
        command.args([
            "-c",
            &format!("sleep 1000 & echo $! > '{}'; echo only; echo oops >&2", left.display()),
        ]);
        let answered = |line: &[u8]| String::from_utf8_lossy(line).contains("answer");
        let began = std::time::Instant::now();
        let given = output_until(command, b"asked\n", Duration::from_secs(20), &answered).await;
        let took = began.elapsed();
        let left: u32 = std::fs::read_to_string(&left).unwrap().trim().parse().unwrap();
        let still = runs(left).await;
        let _ = std::process::Command::new("kill")
            .args(["-s", "KILL", &left.to_string()])
            .status();
        let given = given.expect("the program's end is given");
        assert_eq!(String::from_utf8_lossy(&given.stdout), "only\n");
        assert_eq!(String::from_utf8_lossy(&given.stderr), "oops\n");
        assert!(took < Duration::from_secs(5), "the end was given after {took:?}");
        assert!(!still, "what the program left runs on after its end was given");
    }

    // What a program left in its group that ignores TERM and holds the pipes is killed once the stop's wait has passed,
    // and the program's end is given then, with what it printed; not at the limit. The test pace's stop's wait is a
    // twentieth of a second; the limit is ten seconds of the real clock.
    #[tokio::test]
    async fn a_short_command_that_left_a_process_ignoring_term_holding_its_pipes_is_given_once_that_is_killed() {
        let dir = tempfile::tempdir().unwrap();
        let left = dir.path().join("left");
        let mut command = Command::new("sh");
        command.args([
            "-c",
            &format!(
                "(trap '' TERM; echo $$ > '{}'; exec sleep 1000) & while [ ! -s '{}' ]; do sleep 0.001; done; echo printed",
                left.display(),
                left.display()
            ),
        ]);
        let began = std::time::Instant::now();
        let given = output_with(command, &[], Duration::from_secs(10), QUICK).await;
        let took = began.elapsed();
        let left: u32 = std::fs::read_to_string(&left).unwrap().trim().parse().unwrap();
        let still = runs(left).await;
        let _ = std::process::Command::new("kill")
            .args(["-s", "KILL", &left.to_string()])
            .status();
        let given = given.expect("the program's end is given");
        assert_eq!(String::from_utf8_lossy(&given.stdout), "printed\n");
        assert!(took < Duration::from_secs(5), "the end was given after {took:?}");
        assert!(
            !still,
            "what the program left, which ignores TERM, runs on after its end was given"
        );
    }

    // A program that ends without reading what it is given on its standard input, more than a pipe holds, is given at its
    // end: the writing of the input does not hold the run, and what the program printed is given whole.
    #[tokio::test]
    async fn a_program_that_ends_without_reading_its_large_input_is_given_at_its_end() {
        let mut command = Command::new("sh");
        command.args(["-c", "echo printed; exit 4"]);
        let input = vec![b'x'; 4 << 20];
        let began = std::time::Instant::now();
        let given = output_given(command, &input, Duration::from_secs(10))
            .await
            .expect("it ends");
        assert_eq!(String::from_utf8_lossy(&given.stdout), "printed\n");
        assert_eq!(given.status.code(), Some(4));
        assert!(began.elapsed() < Duration::from_secs(5), "{:?}", began.elapsed());
    }

    // A program given input that reads it all gets its end of file once it is written, and what it prints back, bytes
    // that are no text included, comes back whole.
    #[tokio::test]
    async fn a_program_given_input_gets_its_end_and_gives_back_all_bytes_as_they_are() {
        let mut command = Command::new("cat");
        let input: Vec<u8> = (0..=255u8).cycle().take(300_000).collect();
        command.arg("-");
        let given = output_given(command, &input, Duration::from_secs(10))
            .await
            .expect("it ends");
        assert_eq!(given.stdout, input);
        assert!(given.status.success());
        // With nothing to give, the standard input is closed: cat ends at once.
        let given = output(Command::new("cat"), Duration::from_secs(10))
            .await
            .expect("it ends");
        assert!(given.stdout.is_empty() && given.status.success());
    }

    // A program read until it answers gives the lines up to the answer and none after it, though they came in the same
    // piece, and a last line with no line break that is the answer is given with one. One that ends at once after it
    // answered is no different in what it gives.
    #[tokio::test]
    async fn the_lines_of_a_program_read_until_it_answers_end_at_the_answer_whatever_comes_after_it() {
        let after_in_one_piece = until("printf 'a\\nanswer\\nafter\\n'; exit 0", Duration::from_secs(20))
            .await
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&after_in_one_piece.stdout), "a\nanswer\n");
        let no_break = until("printf 'a\\nanswer'", Duration::from_secs(20)).await.unwrap();
        assert_eq!(String::from_utf8_lossy(&no_break.stdout), "a\nanswer\n");
        let none = until("printf 'a\\nb'", Duration::from_secs(20)).await.unwrap();
        assert_eq!(String::from_utf8_lossy(&none.stdout), "a\nb\n");
        let binary = until("printf '\\377\\n\\000\\nanswer\\n'", Duration::from_secs(20))
            .await
            .unwrap();
        assert_eq!(binary.stdout, b"\xff\n\0\nanswer\n");
    }

    // A program read until it answers that answers and runs on, with a process it started in its group, has both
    // stopped at the answer: the process it started does not outlive it.
    #[tokio::test]
    async fn a_program_read_until_it_answers_has_what_it_started_stopped_with_it() {
        let dir = tempfile::tempdir().unwrap();
        let started = dir.path().join("started");
        let mut command = Command::new("sh");
        command.args([
            "-c",
            &format!("sleep 1000 & echo $! > '{}'; echo answer; wait", started.display()),
        ]);
        let answered = |line: &[u8]| line == b"answer";
        let given = output_until(command, b"asked\n", Duration::from_secs(20), &answered)
            .await
            .expect("it answers");
        assert_eq!(String::from_utf8_lossy(&given.stdout), "answer\n");
        let started: u32 = std::fs::read_to_string(&started).unwrap().trim().parse().unwrap();
        assert!(
            gone(started).await,
            "what the program started runs on after it answered"
        );
    }

    // A program that does not end within its limit while a process of its group holds its pipes and writes is given up
    // as not ended, with what it started killed. The runtime's clock is stopped and is held until the program has said
    // its number, as in the tests above, so that the limit passes at once.
    #[tokio::test(start_paused = true)]
    async fn a_program_that_runs_on_writing_is_given_up_at_its_limit_with_what_it_started() {
        let dir = tempfile::tempdir().unwrap();
        let started = dir.path().join("started");
        let mut command = Command::new("sh");
        command.args([
            "-c",
            &format!(
                "(while :; do echo noise; sleep 0.01; done) & echo $! > '{}'; wait",
                started.display()
            ),
        ]);
        let (given, ()) = tokio::join!(output(command, Duration::from_secs(30)), held_until(&started));
        tokio::time::resume();
        assert!(matches!(given, Err(Unrun::Timeout(_))), "{given:?}");
        let started: u32 = std::fs::read_to_string(&started).unwrap().trim().parse().unwrap();
        assert!(
            gone(started).await,
            "what the program started runs on after it was given up"
        );
    }

    /// A dialogue with a shell given this script, which has this long in all.
    fn talking(script: &str, limit: Duration) -> Dialogue {
        let mut command = Command::new("sh");
        command.arg("-c").arg(script);
        Dialogue::begin(command, limit).expect("the shell starts")
    }

    // A program that answers each line it is given with a line of its own, between other work, and ends once its input
    // is closed, gives each answer in its turn and its end after. Fails where the input is closed after the first lines,
    // an answer is read before it is given, or the end is not waited for. A few milliseconds.
    #[tokio::test]
    async fn a_dialogue_gives_each_line_and_hears_its_answer_and_ends_where_its_input_is_closed() {
        let mut talk = talking(
            r#"while read line; do echo "$line: ok"; done; echo closed >&2"#,
            Duration::from_secs(20),
        );
        talk.say("start\n").await.unwrap();
        assert_eq!(talk.hear().await.unwrap(), "start: ok");
        tokio::time::sleep(Duration::from_millis(30)).await;
        talk.say("prepare\ncommit\n").await.unwrap();
        assert_eq!(talk.hear().await.unwrap(), "prepare: ok");
        assert_eq!(talk.hear().await.unwrap(), "commit: ok");
        let (status, said) = talk.end().await.unwrap();
        assert!(status.success());
        assert_eq!(said, "closed");
    }

    // A file is given to a program a buffer at a time: one larger than a pipe holds reaches it whole, a program that reads
    // only a part of it is no fault of the file, a file that is not there is an error that names it, and one that cannot
    // be read to its end is an error and not a shorter input. Fails where the file is not read to its end, where a
    // missing file is an empty input, or where a failed read ends the run as though all had been given. A few
    // milliseconds.
    #[tokio::test]
    async fn a_file_is_given_to_a_program_a_buffer_at_a_time_and_one_that_cannot_be_read_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("input");
        let size = 3 << 20;
        std::fs::write(&path, vec![b'x'; size]).unwrap();
        let shell = |script: &str| {
            let mut command = Command::new("sh");
            command.args(["-c", script]);
            command
        };

        let counted = output_given_file(shell("wc -c"), &path, Duration::from_secs(20))
            .await
            .expect("the program ends");
        assert!(counted.status.success());
        assert_eq!(String::from_utf8_lossy(&counted.stdout).trim(), size.to_string());

        let part = output_given_file(shell("head -c 10 >/dev/null"), &path, Duration::from_secs(20))
            .await
            .expect("a program that reads a part of its input is no fault of the file");
        assert!(part.status.success());

        let missing = output_given_file(
            shell("cat >/dev/null"),
            &dir.path().join("none"),
            Duration::from_secs(20),
        )
        .await
        .expect_err("a file that is not there is no empty input");
        assert!(String::from(missing).contains("none"));

        let unreadable = output_given_file(shell("cat >/dev/null"), dir.path(), Duration::from_secs(20))
            .await
            .expect_err("a directory cannot be read as a file");
        assert!(String::from(unreadable).contains("could not be read to its end"));
    }

    // A program that ends where an answer is waited for has not answered: the error says so with what it printed on its
    // standard error, and the lines given after are refused, so that no caller goes on as if it had answered. Fails
    // where an end is read as an empty answer. A few milliseconds.
    #[tokio::test]
    async fn a_dialogue_whose_program_ends_before_it_answers_says_so_with_what_it_printed() {
        let mut talk = talking("read line; echo fatal: refused >&2; exit 128", Duration::from_secs(20));
        talk.say("prepare\n").await.unwrap();
        let Err(Unrun::Cannot(why)) = talk.hear().await else {
            panic!("a program that ended did not answer");
        };
        assert!(why.contains("ended where its answer was waited for"), "{why}");
        assert!(why.contains("fatal: refused"), "{why}");
        let Err(Unrun::Cannot(more)) = talk.say("commit\n").await else {
            panic!("the input of a program that ended takes no line");
        };
        assert!(more.contains("input is closed"), "{more}");
    }

    // A program that breaks its answer off without a line break, or that answers nothing, has not answered either; one
    // that stays silent is stopped at the limit with what it started, and said not to have answered. Fails where a
    // partial line is taken for an answer or a silent program holds the engine. Under a second.
    #[tokio::test]
    async fn a_dialogue_does_not_take_half_a_line_for_an_answer_and_stops_a_silent_program_at_its_limit() {
        let mut half = talking("read line; printf 'prepare: o'", Duration::from_secs(20));
        half.say("prepare\n").await.unwrap();
        let Err(Unrun::Cannot(why)) = half.hear().await else {
            panic!("half a line is no answer");
        };
        assert!(why.contains("ended where its answer was waited for"), "{why}");
        let dir = tempfile::tempdir().unwrap();
        let started = dir.path().join("started");
        let script = format!("sleep 1000 & echo $! > '{}'; read line; wait", started.display());
        let mut silent = talking(&script, Duration::from_millis(100));
        silent.say("prepare\n").await.unwrap();
        held_until(&started).await;
        let heard = silent.hear().await;
        assert!(matches!(heard, Err(Unrun::Timeout(_))), "{heard:?}");
        let started: u32 = std::fs::read_to_string(&started).unwrap().trim().parse().unwrap();
        assert!(gone(started).await, "what the program started runs on after the limit");
    }

    // A dialogue dropped while its program runs, as the engine's stop drops the round that holds it, kills the program
    // and what it started. Fails where the program is left holding what it prepared. Under a second.
    #[tokio::test]
    async fn a_dialogue_dropped_while_its_program_runs_kills_the_program_and_what_it_started() {
        let dir = tempfile::tempdir().unwrap();
        let started = dir.path().join("started");
        let script = format!(
            "sleep 1000 & echo $! > '{}'; while read line; do echo ok; done",
            started.display()
        );
        let mut talk = talking(&script, Duration::from_secs(60));
        talk.say("one\n").await.unwrap();
        assert_eq!(talk.hear().await.unwrap(), "ok");
        let started: u32 = std::fs::read_to_string(&started).unwrap().trim().parse().unwrap();
        assert!(runs(started).await);
        drop(talk);
        assert!(gone(started).await, "what the program started runs on after the drop");
    }

    #[test]
    fn the_tail_begins_at_a_whole_character() {
        let mut output = vec![b'a'; TAIL - 1];
        output.splice(0..0, "é".bytes());
        // The first byte of é is cut off, and the second is not taken for a character.
        assert_eq!(tail(&output), "a".repeat(TAIL - 1));
        assert_eq!(tail(b"short"), "short");
    }
}
