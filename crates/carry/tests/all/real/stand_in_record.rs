//! What the stand-in for the agents' command line keeps of a call: its files are written in turn, and a call is listed
//! by `calls` only once its last file, the whole marker, is there.

use std::io::Write;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use crate::real::{Fake, Real, fake};

/// The states of one call's record as the stand-in writes it: an empty args file, args with no marker, and a whole
/// record. A call without its marker does not hide the whole one numbered after it.
#[tokio::test]
async fn a_call_is_listed_only_once_its_record_is_whole_under_its_own_number() {
    let real = Real::trial(Fake::default());
    let calls = real.calls_dir().to_path_buf();
    // Its args file as it is for the moment the stand-in has created it and not yet written it.
    std::fs::write(calls.join("1.args"), "").expect("the args are written");
    assert!(real.calls().is_empty(), "a call with an empty record is listed");
    std::fs::write(calls.join("1.args"), "--model\nclaude-haiku-5-5\n").expect("the args are written");
    assert!(real.calls().is_empty(), "a call with no whole marker is listed");
    for file in ["1.stdin", "1.pwd", "1.whole"] {
        std::fs::write(calls.join(file), "").expect("the record is written");
    }
    let listed = real.calls();
    assert_eq!(listed.len(), 1, "the whole call is not listed");
    assert_eq!(listed[0].n, 1, "the listed call is not numbered 1");
    assert!(
        listed[0].args.iter().any(|arg| arg == "--model"),
        "{:?}",
        listed[0].args
    );
    // Call 1 loses its marker; call 2 is whole, and is listed under its own number.
    std::fs::remove_file(calls.join("1.whole")).expect("the marker is removed");
    std::fs::write(calls.join("2.args"), "--model\nclaude-sonnet-5-5\n").expect("the args are written");
    for file in ["2.stdin", "2.pwd", "2.whole"] {
        std::fs::write(calls.join(file), "").expect("the record is written");
    }
    let listed = real.calls();
    assert_eq!(
        listed.len(),
        1,
        "the call without its marker is listed, or it hides the whole one"
    );
    assert_eq!(listed[0].n, 2, "the listed call is not numbered 2");
    assert!(
        listed[0].args.iter().any(|arg| arg == "claude-sonnet-5-5"),
        "{:?}",
        listed[0].args
    );
}

/// The stand-in's own script writes the whole marker after it has read the call's stdin. While the stdin is still being
/// given, the call is not whole.
#[test]
fn a_call_is_not_whole_while_the_stand_in_is_still_reading_its_stdin() {
    let dir = tempfile::tempdir().expect("a directory");
    let root = std::fs::canonicalize(dir.path()).expect("the directory is there");
    let calls = root.join("calls");
    std::fs::create_dir_all(&calls).expect("the calls directory is made");
    let script = fake(&root, &calls, &Fake::default());
    let mut child = Stopped(
        Command::new("sh")
            .arg(&script)
            .args(["--model", "claude-haiku-5-5"])
            .current_dir(&root)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("the stand-in starts"),
    );
    let mut stdin = child.0.stdin.take().expect("the stand-in's stdin is piped");
    // The redirect that opens the stdin's record creates its file before the shell blocks reading the pipe.
    wait_for(&calls.join("1.stdin"));
    assert!(
        !calls.join("1.whole").exists(),
        "the marker is written before the stdin is read"
    );
    let prompt = r#"{"type":"user","message":{"role":"user","content":[{"type":"text","text":"a prompt"}]}}"#;
    stdin.write_all(prompt.as_bytes()).expect("the prompt is given");
    drop(stdin);
    wait_for(&calls.join("1.whole"));
    assert_eq!(
        std::fs::read_to_string(calls.join("1.stdin")).expect("the stdin is kept"),
        prompt
    );
}

/// The stand-in's process, stopped when the test ends, however it ends.
struct Stopped(Child);

impl Drop for Stopped {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Waits, for at most ten seconds, until the file is there.
fn wait_for(path: &Path) {
    let until = Instant::now() + Duration::from_secs(10);
    while !path.exists() {
        assert!(Instant::now() < until, "{} is not written", path.display());
        std::thread::sleep(Duration::from_millis(5));
    }
}
