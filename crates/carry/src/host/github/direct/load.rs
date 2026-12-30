//! The sampler needs one open SSH channel. A separate command for each reading would
//! start both ssh and Python every two seconds and lose the previous counters.
use std::collections::{BTreeMap, BTreeSet};
use std::process::Stdio;
use std::sync::{Arc, Mutex, PoisonError};

use service::machine::{History, Sample};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::task::JoinHandle;

use super::{Duration, Instant, OpenSsh, Pending, quote};

const LINE: usize = 256;

// In wire order, with percentages in hundredths and byte rates per second.
#[derive(serde::Deserialize)]
struct Counters(u32, u16, u64, u64, bool, u16, u64, u64, u64, Option<bool>, u32);

fn parse(line: &[u8]) -> Option<Sample> {
    if line.len() > LINE {
        return None;
    }
    // default: discard malformed input. The next line stands on its own.
    let counters = serde_json::from_slice(line).ok()?;
    let Counters(threads, cpu, used, total, stalled, wait, read, written, free, warm, load) = counters;
    if threads == 0
        || threads > 65536
        || cpu > 10000
        || wait > 10000
        || used > total
        || total == 0
        || [total, read, written, free].into_iter().any(|n| n > (1 << 53) - 1)
    {
        return None;
    }
    Some(Sample {
        at: 0,
        load: f64::from(load) / 100.,
        threads,
        cpu: f64::from(cpu) / 100.,
        used,
        total,
        stalled,
        wait: f64::from(wait) / 100.,
        read,
        written,
        free,
        warm,
    })
}

async fn receive(mut input: impl AsyncRead + Unpin, mut accept: impl FnMut(Sample)) {
    let mut buf = [0; 1024];
    let mut line = Vec::with_capacity(LINE + 1);
    // default: an input error ends this session and starts the reconnect wait.
    while let Ok(n) = input.read(&mut buf).await {
        if n == 0 {
            break;
        }
        for &b in &buf[..n] {
            if b == b'\n' {
                if let Some(sample) = parse(&line) {
                    accept(sample)
                }
                line.clear();
            } else if line.len() <= LINE {
                line.push(b)
            }
        }
    }
}

trait Session: Send + Sync {
    fn run<'a>(&'a self, name: &'a str, history: &'a History) -> Pending<'a, ()>;
}

impl Session for OpenSsh {
    fn run<'a>(&'a self, name: &'a str, history: &'a History) -> Pending<'a, ()> {
        Box::pin(async move {
            let program = format!("exec python3 -I -c {}", quote(include_str!("load.py")));
            // default: if ssh cannot start, retry on the same schedule as a lost connection.
            let Ok(mut child) = Self::client(name, &program)
                .kill_on_drop(true)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
            else {
                return;
            };
            if let Some(out) = child.stdout.take() {
                receive(out, |s| history.sample(name, s)).await;
            }
            // Keep stdin open until EOF. Dropping the child also closes it on cancellation.
        })
    }
}

async fn follow(session: impl Session, name: String, history: Arc<History>) {
    let mut seconds = 1;
    loop {
        let start = Instant::now();
        session.run(&name, &history).await;
        if start.elapsed() >= Duration::from_secs(60) {
            seconds = 1
        }
        tokio::time::sleep(Duration::from_secs(seconds)).await;
        seconds = (seconds * 2).min(60);
    }
}

#[derive(Default)]
pub(crate) struct Sessions(Mutex<BTreeMap<String, JoinHandle<()>>>);

impl Sessions {
    pub(crate) fn configure(&self, settings: &crate::Settings, history: &Arc<History>) {
        let names: BTreeSet<_> = settings
            .projects
            .values()
            .filter_map(|p| Some(p.github.as_ref()?.direct.as_ref()?.ssh.clone()))
            .collect();
        // default: each running task is independent of the rest.
        let mut tasks = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        tasks.retain(|name, task| {
            if names.contains(name) {
                true
            } else {
                task.abort();
                false
            }
        });
        history.configure(&names);
        for name in names {
            tasks
                .entry(name.clone())
                .or_insert_with(|| tokio::spawn(follow(OpenSsh, name, history.clone())));
        }
    }
}

impl Drop for Sessions {
    fn drop(&mut self) {
        // default: stop even the sessions left by a panic.
        for task in self.0.get_mut().unwrap_or_else(PoisonError::into_inner).values() {
            task.abort()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const GOOD: &[u8] = b"[8,2510,5,10,true,30,20,10,100,null,250]";
    #[tokio::test]
    async fn refuses_bad_lines_and_resumes_at_the_next_newline() {
        let mut input = vec![b' '; LINE + 1];
        input.extend(GOOD);
        input.extend(
            b"\n[0,0,1,2,true,0,0,0,1,false,0]\n[1,10001,1,2,false,0,1,2,3,null,0]\n[2,1,3,2,false,0,1,1,1,true,0]\n",
        );
        input.extend(b"[1,1,1,2,0,0,1,2,3,null,0]\nnot json\n");
        input.extend(GOOD);
        input.push(b'\n');
        input.extend(GOOD);
        let mut rows = vec![];
        receive(input.as_slice(), |s| rows.push(s)).await;
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].cpu, 25.1);
        assert_eq!(rows[0].warm, None);
    }

    struct Ends(tokio::sync::mpsc::UnboundedSender<Instant>);
    impl Session for Ends {
        fn run<'a>(&'a self, _: &'a str, _: &'a History) -> Pending<'a, ()> {
            Box::pin(async move { self.0.send(Instant::now()).unwrap() })
        }
    }
    #[tokio::test(start_paused = true)]
    async fn a_closed_session_reopens_after_a_growing_wait() {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let task = tokio::spawn(follow(
            Ends(tx),
            "builder".into(),
            History::new(Arc::new(service::SystemClock)),
        ));
        let mut last = rx.recv().await.unwrap();
        for delay in [1, 2, 4, 8, 16, 32, 60, 60] {
            let next = rx.recv().await.unwrap();
            assert_eq!((next - last).as_secs(), delay);
            last = next;
        }
        task.abort();
    }
}
