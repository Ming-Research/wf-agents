//! The program serves the page it carries, as the page's build left it. The test needs the page's build and a program
//! built with it: a build that was told to carry no page (`WF_BUILD_PAGE=none`) fails it.

#[macro_use]
extern crate test_support;

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpStream};
use std::path::Path;
use std::process::{Child, Command, Stdio};

/// A `wf-agents flow page` that is running, ended when the test is over.
struct Page(Child);

impl Drop for Page {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn the_program_serves_the_page_that_was_built() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut child = Command::new(env!("CARGO_BIN_EXE_wf-agents"))
        .args(["flow", "page"])
        .arg(root.join("crates/web/tests/flows/small"))
        .args(["--port", "0"])
        .stdout(Stdio::piped())
        .spawn()
        .expect("the command runs");
    let stdout = child.stdout.take().expect("its output");
    let _page = Page(child);
    let mut line = String::new();
    BufReader::new(stdout).read_line(&mut line).expect("its first line");
    let port: u16 = line
        .trim()
        .rsplit_once("http://127.0.0.1:")
        .and_then(|(_, rest)| rest.strip_suffix("/#/flow"))
        .and_then(|port| port.parse().ok())
        .unwrap_or_else(|| panic!("the page did not say where it serves: {line:?}"));
    let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).expect("the page is reached");
    write!(stream, "GET / HTTP/1.0\r\nHost: 127.0.0.1:{port}\r\n\r\n").expect("the request is sent");
    let mut answer = String::new();
    stream.read_to_string(&mut answer).expect("the answer is read");
    let (head, body) = answer.split_once("\r\n\r\n").expect("an answer with a body");
    assert!(head.contains(" 200 "), "{head}");
    let built = std::fs::read_to_string(root.join("client/dist/index.html")).expect("the page was built");
    assert_eq!(body, built);
}
