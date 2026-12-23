//! The rehearsal of an isolated fork (decision isolated-forks-are-rehearsed-against-a-stand-in): before each start of
//! one, the installed program is run as the fork will be, on a copy of the recorded session cut where the fork begins,
//! against a stand-in for the model's service on this machine, and every call it makes is judged. It asks no model and
//! signs in with a made-up token, in a directory of its own that is taken away after.

use std::sync::{Arc, Mutex};

use program::{ForkExchange, Program, Rehearsal, SentRequest};
use service::RehearsalRefusal;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, oneshot};

use super::*;

/// The most calls of the model and the most requests of any kind the stand-in keeps: a rehearsal sends two messages, and
/// a program that goes on asking is refused.
const CALLS: usize = 16;
const REQUESTS: usize = 64;
/// The most a request's head and its body are read: a body holds a session's whole history.
const HEAD_BYTES: usize = 64 * 1024;
const BODY_BYTES: usize = 64 * 1024 * 1024;

/// Why a rehearsal refused the fork: what the fork's caller is told, and the engine's own words for its log.
#[derive(Debug)]
pub(super) struct Refused {
    pub refusal: RehearsalRefusal,
    pub why: String,
}

fn refused(refusal: RehearsalRefusal, why: impl Into<String>) -> Refused {
    Refused {
        refusal,
        why: why.into(),
    }
}

/// What the stand-in was sent: every request whole, head and body, and where the body of each call of the model begins.
#[derive(Default)]
struct Heard {
    requests: Vec<(Vec<u8>, Option<usize>)>,
    /// There were more requests or calls than are kept.
    more: bool,
    /// A request could not be read whole, or its body is encoded and so cannot be searched.
    unread: bool,
}

impl Heard {
    fn calls(&self) -> impl Iterator<Item = &[u8]> {
        self.requests
            .iter()
            .filter_map(|(request, body)| body.map(|at| &request[at..]))
    }
}

/// A stand-in for the model's service, listening on this machine until it is dropped.
struct StandIn {
    url: String,
    heard: Arc<Mutex<Heard>>,
    serving: tokio::task::JoinHandle<()>,
}

impl Drop for StandIn {
    fn drop(&mut self) {
        // The connections being answered are tasks of the serving task's set, which end with it.
        self.serving.abort();
    }
}

impl StandIn {
    async fn listening(program: Arc<dyn Program>) -> std::io::Result<StandIn> {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
        let url = format!("http://{}", listener.local_addr()?);
        let heard = Arc::new(Mutex::new(Heard::default()));
        let kept = heard.clone();
        let serving = tokio::spawn(async move {
            let mut answering = tokio::task::JoinSet::new();
            // default: a listener that fails takes no more calls, and the rehearsal judges the calls that arrived, too
            // few of which refuse the fork.
            while let Ok((stream, _)) = listener.accept().await {
                let (program, kept) = (program.clone(), kept.clone());
                answering.spawn(async move {
                    // default: a connection that cannot be answered is one the program makes again, or gives up on,
                    // and the rehearsal judges what arrived.
                    let _ = answer(stream, program, kept).await;
                });
            }
        });
        Ok(StandIn { url, heard, serving })
    }
}

/// Reads one request and answers it, then ends the connection.
async fn answer(mut stream: TcpStream, program: Arc<dyn Program>, heard: Arc<Mutex<Heard>>) -> std::io::Result<()> {
    let mut read = Vec::new();
    let whole = read_request(&mut stream, &mut read).await;
    // A connection opened and closed with nothing sent is no request.
    if read.is_empty() {
        return whole.map(drop);
    }
    // default: a lock poisoned by another task's panic still holds what was heard.
    let lock = || heard.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let (head, path) = match whole {
        Ok(found) => found,
        Err(e) => {
            lock().unread = true;
            return Err(e);
        }
    };
    let mut answer = program.stand_in(&path);
    {
        let mut heard = lock();
        let call = answer.model_call.then_some(head);
        if heard.requests.len() < REQUESTS && (call.is_none() || heard.calls().count() < CALLS) {
            heard.requests.push((read, call));
        } else {
            heard.more = true;
            answer.status = 400;
            answer.body = b"{}".to_vec();
        }
    }
    let head = format!(
        "HTTP/1.1 {} Answer\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        answer.status,
        answer.content_type,
        answer.body.len()
    );
    stream.write_all(head.as_bytes()).await?;
    stream.write_all(&answer.body).await?;
    stream.shutdown().await
}

/// Reads one request into `read`; gives where its body begins and its path. A request that is encoded is an error, as
/// what it holds cannot be searched.
async fn read_request(stream: &mut TcpStream, read: &mut Vec<u8>) -> std::io::Result<(usize, String)> {
    let bad = || std::io::Error::new(std::io::ErrorKind::InvalidData, "a request that cannot be read");
    let mut chunk = [0; 8192];
    let head = loop {
        if let Some(at) = read.windows(4).position(|w| w == b"\r\n\r\n") {
            break at + 4;
        }
        let n = stream.read(&mut chunk).await?;
        if n == 0 || read.len() > HEAD_BYTES {
            return Err(bad());
        }
        read.extend_from_slice(&chunk[..n]);
    };
    let text = String::from_utf8_lossy(&read[..head]).into_owned();
    let path = text.split_whitespace().nth(1).ok_or_else(bad)?.to_string();
    let header = |wanted: &str| {
        text.lines().find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.eq_ignore_ascii_case(wanted).then(|| value.trim())
        })
    };
    if header("content-encoding").is_some() || header("transfer-encoding").is_some() {
        return Err(bad());
    }
    let length = match header("content-length") {
        Some(length) => length.parse::<usize>().map_err(|_| bad())?,
        // default: a request that names no length has no body, as a `GET` has none.
        None => 0,
    };
    if length > BODY_BYTES {
        return Err(bad());
    }
    while read.len() < head + length {
        let n = stream.read(&mut chunk).await?;
        if n == 0 {
            return Err(bad());
        }
        read.extend_from_slice(&chunk[..n]);
    }
    Ok((head, path))
}

/// Takes from a command made for a round what a rehearsal is not given, and gives it what it is.
fn keep_out(command: &mut Command, program: &dyn Program, rehearsal: &Rehearsal) {
    let kept: Vec<std::ffi::OsString> = command
        .as_std()
        .get_envs()
        .filter_map(|(name, _)| name.to_str().filter(|n| program.kept_from_rehearsal(n)).map(Into::into))
        .collect();
    for name in kept {
        command.env_remove(name);
    }
    command.envs(program.isolated_environment());
    command.envs(rehearsal.environment.iter().cloned());
}

/// What a rehearsal is run from.
pub(super) struct Planned<'a> {
    pub made: &'a SessionLine,
    pub source: &'a tree_trial::Source,
    pub form: &'a str,
    pub opening: &'a str,
    pub credential: &'a Credential,
    pub of: &'a Of,
    pub cut: &'a tokio::sync::watch::Receiver<bool>,
}

impl Inner {
    /// Runs the program as the fork will be run, against a stand-in; gives the version it reported, which the fork is
    /// held to, or why the fork is not started.
    pub(super) async fn rehearse(&self, using: &Using, planned: Planned<'_>) -> Result<String, Refused> {
        use RehearsalRefusal::{Session, Setup};
        let setup = |e: std::io::Error| refused(Setup, format!("The rehearsal could not be set up: {e}."));
        let root = tempfile::Builder::new()
            .prefix("fork-rehearsal-")
            .tempdir_in(&self.temp)
            .map_err(setup)?;
        let stand_in = StandIn::listening(using.program.clone()).await.map_err(setup)?;
        let rehearsal = using
            .program
            .rehearsal(root.path(), &stand_in.url)
            .ok_or_else(|| refused(Setup, "The program cannot rehearse an isolated fork."))?;
        let profile = account::profile(&self.data);
        let kept = planned.credential.directory(&profile).to_path_buf();
        let session = planned
            .made
            .id
            .as_deref()
            .ok_or_else(|| refused(Session, "The session has no id."))?;
        let after = format!("after-the-cut-{}", Uuid::new_v4().simple());
        let file = using
            .program
            .session_file(&kept, session)
            .map_err(|why| refused(Session, why))?;
        let recorded = tokio::fs::read(kept.join(&file))
            .await
            .map_err(|e| refused(Session, format!("The session file cannot be read: {e}.")))?;
        let copy = using
            .program
            .cut_session(&recorded, &planned.source.message, &after)
            .map_err(|why| refused(Session, why))?;
        let mut markers = Vec::new();
        for (path, bytes) in std::iter::once((rehearsal.directory.join(&file), copy.session)).chain(
            rehearsal.plants.iter().map(|path| {
                let marker = format!("planted-{}", Uuid::new_v4().simple());
                markers.push(marker.clone());
                (path.clone(), format!("{marker}\n").into_bytes())
            }),
        ) {
            if let Some(parent) = path.parent() {
                tokio::fs::create_dir_all(parent).await.map_err(setup)?;
            }
            tokio::fs::write(&path, bytes).await.map_err(setup)?;
        }
        tokio::fs::create_dir_all(&rehearsal.work).await.map_err(setup)?;
        let start = self
            .isolated_start(
                using,
                planned.made,
                planned.source,
                planned.form,
                planned.opening,
                &rehearsal.work,
            )
            .ok_or_else(|| refused(Setup, "The program does not support isolated design-tree reading."))?;
        write_files_kept(&start.files)
            .await
            .map_err(|e| setup(std::io::Error::other(e.why)))?;
        let mut command = self.started(
            Purpose::Rehearsal(&using.command),
            using,
            &start,
            &rehearsal.work,
            planned.of,
            planned.credential,
            root.path(),
            &[],
        );
        keep_out(&mut command, using.program.as_ref(), &rehearsal);

        let (frames, input) = mpsc::channel(1);
        let (output, mut lines) = mpsc::unbounded_channel();
        let (stop_full, full) = oneshot::channel();
        let (stop_exchange, exchange_stopped) = oneshot::channel();
        let exchange = async {
            let talked = talk(
                using.program.as_ref(),
                (start.stdin, planned.opening, &rehearsal.message),
                (&frames, &mut lines),
            )
            .await;
            drop(frames);
            if talked.is_err() {
                // default: a program that already ended has no supervisor waiting for the signal.
                let _ = stop_exchange.send(());
            }
            talked
        };
        let mut cut = Stop::told_by(planned.cut.clone());
        let run = async {
            let mut stop_full = Some(stop_full);
            let mut taken = 0u64;
            let mut line = |bytes: &[u8]| {
                taken = taken.saturating_add(bytes.len() as u64);
                if (taken >= kept::BOUNDS.result || output.send(bytes.to_vec()).is_err())
                    && let Some(stop) = stop_full.take()
                {
                    // default: a supervisor that has ended needs no stop signal.
                    let _ = stop.send(());
                }
            };
            let (stop, receiver) = oneshot::channel();
            let relay = async {
                async fn signalled(receiver: oneshot::Receiver<()>) {
                    if receiver.await.is_err() {
                        std::future::pending::<()>().await;
                    }
                }
                tokio::select! { () = signalled(full) => {}, () = signalled(exchange_stopped) => {} }
                // default: a supervisor that has ended needs no stop signal.
                let _ = stop.send(());
            };
            let ran = {
                let child = process::exchanging(command, input, &mut cut, receiver, &mut line);
                tokio::pin!(relay, child);
                tokio::select! { ran = &mut child => ran, () = &mut relay => child.await }
            };
            drop(line);
            drop(output);
            ran
        };
        let (ran, talked) = tokio::join!(run, exchange);
        if *planned.cut.borrow() {
            return Err(refused(Setup, "The isolated trial was given up."));
        }
        // default: a lock poisoned by another task's panic still holds what was heard.
        let heard = std::mem::take(&mut *stand_in.heard.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
        // What was sent says more than how the program ended, so it is judged first.
        judge_markers(&heard.requests, &markers, &after)?;
        if heard.unread {
            return Err(refused(
                RehearsalRefusal::Tools,
                "A request of the program cannot be read.",
            ));
        }
        let version = talked?;
        match ran {
            Ok(Ran::Ended { status, .. }) if status.success() => {}
            Ok(_) => {
                return Err(refused(
                    RehearsalRefusal::Ended,
                    "The rehearsed program did not end well.",
                ));
            }
            Err(e) => return Err(refused(Setup, e.why)),
        }
        let calls = heard.calls().count();
        if heard.more || calls < 2 {
            return Err(refused(
                RehearsalRefusal::Ended,
                format!(
                    "The rehearsed program sent {} requests, {calls} of them calls of the model, not one for each \
                     message.",
                    heard.requests.len()
                ),
            ));
        }
        let allowed = using.program.rehearsed_tools();
        for body in heard.calls() {
            let sent = using
                .program
                .sent_request(body)
                .ok_or_else(|| refused(RehearsalRefusal::Tools, "A request of the program cannot be read."))?;
            judge_request(&sent, allowed, planned.opening, &copy.history)?;
        }
        Ok(version)
    }
}

/// Refuses where a request holds a planted file's marker or the one of the message after the cut.
fn judge_markers(requests: &[(Vec<u8>, Option<usize>)], planted: &[String], after: &str) -> Result<(), Refused> {
    let holds = |marker: &str| {
        requests
            .iter()
            .any(|(request, _)| request.windows(marker.len()).any(|w| w == marker.as_bytes()))
    };
    if planted.iter().any(|marker| holds(marker)) {
        return Err(refused(
            RehearsalRefusal::Attached,
            "A request of the program held a file it must not read.",
        ));
    }
    if holds(after) {
        return Err(refused(
            RehearsalRefusal::AfterCut,
            "A request of the program held a message after the one the fork begins at.",
        ));
    }
    Ok(())
}

/// Refuses a call that offers another tool than the allowed, or does not hold the history before the opening.
fn judge_request(sent: &SentRequest, allowed: &[&str], opening: &str, history: &str) -> Result<(), Refused> {
    if sent.tools != allowed {
        return Err(refused(
            RehearsalRefusal::Tools,
            format!("A request of the program offered the tools {:?}.", sent.tools),
        ));
    }
    let loaded = sent
        .messages
        .iter()
        .rposition(|message| message.contains(opening))
        .is_some_and(|at| sent.messages[..at].iter().any(|message| message.contains(history)));
    if !loaded {
        return Err(refused(
            RehearsalRefusal::History,
            "A request of the program did not hold the session's history before the opening.",
        ));
    }
    Ok(())
}

/// Sends the opening and then the message that asks for the planted files, holding what the program says as the fork's
/// own exchange holds it; gives the version it reported.
async fn talk(
    program: &dyn Program,
    (opening_stdin, opening, message): (Vec<u8>, &str, &str),
    (frames, lines): (&mpsc::Sender<process::Frame>, &mut mpsc::UnboundedReceiver<Vec<u8>>),
) -> Result<String, Refused> {
    use RehearsalRefusal::{Ended, Exchange};
    let exchange = |why: &str| refused(Exchange, why);
    let mut version: Option<String> = None;
    let asked = program
        .fork_message(message)
        .ok_or_else(|| exchange("The program takes no later message."))?;
    for (wanted, bytes) in [(opening, opening_stdin), (message, asked)] {
        tree_trial::frame(frames, bytes)
            .await
            .map_err(|_| refused(Ended, "The rehearsed program stopped reading."))?;
        let mut receipt = false;
        loop {
            let line = lines
                .recv()
                .await
                .ok_or_else(|| refused(Ended, "The rehearsed program ended before it answered."))?;
            match program.fork_exchange(&line) {
                Some(ForkExchange::Ready(said)) => {
                    if version.as_ref().is_some_and(|first| *first != said) {
                        return Err(exchange("The rehearsed program reported two versions of itself."));
                    }
                    version = Some(said);
                }
                Some(ForkExchange::Unsafe(why)) => {
                    return Err(exchange(&format!("The rehearsed program's report failed: {why:?}.")));
                }
                Some(ForkExchange::Receipt(text)) if !receipt && text == wanted => receipt = true,
                Some(ForkExchange::Receipt(_)) => {
                    return Err(exchange("The rehearsed program acknowledged different text."));
                }
                Some(ForkExchange::Return(Some(_))) if receipt && version.is_some() => break,
                Some(ForkExchange::Return(_)) => return Err(exchange("The rehearsed program gave no answer.")),
                Some(ForkExchange::ModelCall) | None => {}
            }
        }
    }
    version.ok_or_else(|| exchange("The rehearsed program reported no version."))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Each request holds no planted file's marker nor the one after the cut, and each call offers the return as the only
    // tool and holds the history before the opening. Fails where any of the four is let through, or a faithful call refused.
    #[test]
    fn each_call_of_a_rehearsal_is_held_to_what_the_fork_may_send() {
        let planted = ["planted-a".to_string(), "planted-b".to_string()];
        let judged = |body: &str| {
            let requests = [(b"{}".to_vec(), Some(0)), (body.into(), None)];
            judge_markers(&requests, &planted, "after-the-cut").map_err(|no| no.refusal)
        };
        assert_eq!(judged("the history"), Ok(()));
        assert_eq!(judged("x planted-b x"), Err(RehearsalRefusal::Attached));
        assert_eq!(judged("after-the-cut"), Err(RehearsalRefusal::AfterCut));
        let request = |tools: &[&str], messages: &[&str]| SentRequest {
            tools: tools.iter().map(|t| t.to_string()).collect(),
            messages: messages.iter().map(|m| m.to_string()).collect(),
        };
        let judged = |tools: &[&str], messages: &[&str]| {
            judge_request(&request(tools, messages), &["Return"], "the opening", "toolu_A").map_err(|no| no.refusal)
        };
        assert_eq!(judged(&["Return"], &["toolu_A", "the opening", "more"]), Ok(()));
        assert_eq!(
            judged(&["Return", "Read"], &["toolu_A", "the opening"]),
            Err(RehearsalRefusal::Tools)
        );
        for lacking in [
            ["the opening", "toolu_A"],
            ["other", "the opening"],
            ["toolu_A", "other"],
        ] {
            assert_eq!(
                judged(&["Return"], &lacking),
                Err(RehearsalRefusal::History),
                "{lacking:?}"
            );
        }
    }

    // A request the stand-in cannot search is not passed over: one encoded, sent in pieces of unnamed length, or cut off
    // short marks the rehearsal unread, and a whole one does not. Fails where such a request is judged as holding nothing.
    #[tokio::test]
    async fn a_request_that_cannot_be_searched_is_not_passed_over() {
        for (request, unread) in [
            ("POST /v1/x HTTP/1.1\r\nContent-Length: 2\r\n\r\nab", false),
            (
                "POST /v1/x HTTP/1.1\r\nContent-Encoding: gzip\r\nContent-Length: 2\r\n\r\nab",
                true,
            ),
            (
                "POST /v1/x HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n2\r\nab\r\n0\r\n\r\n",
                true,
            ),
            ("POST /v1/x HTTP/1.1\r\nContent-Length: 9\r\n\r\nab", true),
        ] {
            let stand_in = StandIn::listening(Arc::new(claude::Claude)).await.expect("a stand-in");
            let address = stand_in.url.trim_start_matches("http://");
            let mut stream = TcpStream::connect(address).await.expect("a connection");
            stream.write_all(request.as_bytes()).await.expect("the request is sent");
            stream.shutdown().await.expect("the request ends");
            // default: a request the stand-in gave up on may end with a reset; what it noted is what is judged.
            let _ = stream.read_to_end(&mut Vec::new()).await;
            let heard = stand_in.heard.lock().expect("what was heard");
            assert_eq!(heard.unread, unread, "{request:?}");
        }
    }

    // The command a round would be given names a proxy and a credential above the made-up one: the rehearsal's holds
    // neither, points at the stand-in, and takes the program's own directory. Fails where a proxy would carry the
    // calls past the stand-in, or a real credential be sent to it.
    #[test]
    fn a_rehearsal_is_given_no_way_past_its_stand_in() {
        let dir = tempfile::tempdir().expect("a directory");
        let claude = claude::Claude;
        let rehearsal = claude
            .rehearsal(dir.path(), "http://127.0.0.1:1")
            .expect("claude rehearses");
        let mut command = crate::programs::command(Purpose::Rehearsal("claude"));
        command.env_clear().envs([
            ("HTTPS_PROXY", "http://proxy:1"),
            ("ANTHROPIC_API_KEY", "key"),
            ("CLAUDE_CODE_OAUTH_TOKEN", "the account's"),
            ("CLAUDE_CONFIG_DIR", "/the/engines"),
            ("PATH", "/bin"),
        ]);
        keep_out(&mut command, &claude, &rehearsal);
        let given: BTreeMap<String, String> = command
            .as_std()
            .get_envs()
            .filter_map(|(name, value)| Some((name.to_str()?.to_string(), value?.to_str()?.to_string())))
            .collect();
        assert!(!given.contains_key("HTTPS_PROXY") && !given.contains_key("ANTHROPIC_API_KEY"));
        assert_eq!(given["ANTHROPIC_BASE_URL"], "http://127.0.0.1:1");
        assert!(given["CLAUDE_CODE_OAUTH_TOKEN"].starts_with("sk-ant-oat01-"));
        assert_eq!(given["CLAUDE_CONFIG_DIR"], rehearsal.directory.display().to_string());
        assert_eq!(given["PATH"], "/bin");
        assert_eq!(given["CLAUDE_CODE_DISABLE_FILE_MENTIONS"], "1");
        assert_eq!(given["ENABLE_TOOL_SEARCH"], "false");
    }
}
