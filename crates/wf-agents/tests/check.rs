//! `wf-agents flow check`, run as the command: a definition is compiled against the sources outside a work and the
//! acts that the engine has, by their names, so that a source or an act misspelt is a fault, and the flows the
//! repository defines have none; and `wf-agents flow page`, which serves the flows of the directories it is given.

#[macro_use]
extern crate test_support;

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};

/// The small flow the page is tested and shown with.
fn small() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../web/tests/flows/small")
}

fn check(dir: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_wf-agents"))
        .args(["flow", "check"])
        .arg(dir)
        .output()
        .expect("the command runs")
}

#[test]
fn a_definition_whose_blocks_name_sources_the_engine_has_compiles() {
    let out = check(&small());
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(String::from_utf8_lossy(&out.stdout).starts_with("small compiles: "));
}

/// A flow as the repository defines it.
fn repository(flow: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../flow").join(flow)
}

// The engineer's flow compiles against the sources the engine has.
#[test]
fn the_engineers_flow_compiles() {
    let out = check(&repository("engineer"));
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
}

// The deliver flow, the flow of a deliverable item, compiles against the sources and the acts the engine has.
#[test]
fn the_deliver_flow_compiles() {
    let out = check(&repository("deliver"));
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(said.starts_with("deliver compiles: 1 cell, "), "{said}");
}

/// A copy of the small flow with `from` replaced by `to` in one of its files; `from` must be there.
fn small_with(file: &str, from: &str, to: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("a directory");
    for entry in fs::read_dir(small()).expect("the small flow is read") {
        let path = entry.expect("an entry").path();
        fs::copy(&path, dir.path().join(path.file_name().expect("a name"))).expect("the file is copied");
    }
    let path = dir.path().join(file);
    let text = fs::read_to_string(&path).expect("the file is read");
    assert!(text.contains(from), "{file} has no {from:?}");
    fs::write(&path, text.replacen(from, to, 1)).expect("the file is written");
    dir
}

// What is beside the flows names the parts of the system prompt a definition may use. Where it is there and cannot be
// read, the check fails saying so, and does not pass the definition with those parts unchecked; where there is none, as
// beside the small flow, the check is made without them. Fails where an unreadable `agents` directory is skipped.
#[test]
fn a_definition_beside_what_cannot_be_read_does_not_pass_unchecked() {
    let beside = tempfile::tempdir().expect("a directory");
    let flow = beside.path().join("small");
    fs::create_dir(&flow).expect("the flow's directory");
    for entry in fs::read_dir(small()).expect("the small flow is read") {
        let path = entry.expect("an entry").path();
        fs::copy(&path, flow.join(path.file_name().expect("a name"))).expect("the file is copied");
    }
    let without = check(&flow);
    assert!(without.status.success(), "{}", String::from_utf8_lossy(&without.stderr));
    fs::create_dir(beside.path().join("agents")).expect("an agents directory that holds nothing");
    let out = check(&flow);
    assert!(!out.status.success(), "{}", String::from_utf8_lossy(&out.stdout));
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(said.contains("what is beside the flows cannot be read"), "{said}");
}

#[test]
fn a_block_that_names_a_source_the_engine_does_not_have_is_a_fault() {
    let dir = small_with("flow.toml", "outside = \"main\"", "outside = \"mian\"");
    let out = check(dir.path());
    assert!(!out.status.success());
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        "flow.toml blocks.main.outside: main is written by the source mian, which the engine does not have\n"
    );
}

#[test]
fn a_block_a_cell_must_write_that_is_not_among_its_outputs_is_a_fault() {
    let outputs = r#"outputs = ["needs_design", "opinions"]"#;
    let dir = small_with("judge.toml", outputs, &format!("{outputs}\nmust_write = [\"plan\"]"));
    let out = check(dir.path());
    assert!(!out.status.success());
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        "judge.toml must_write[0]: the cell must write plan every time, but plan is not among the blocks it may write\n"
    );
}

#[test]
fn a_cell_that_names_an_act_the_engine_does_not_have_is_a_fault() {
    let dir = small_with("merge.toml", "act = \"merge\"", "act = \"deploy\"");
    let out = check(dir.path());
    assert!(!out.status.success());
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        "merge.toml act: the engine has no act named \"deploy\"\n"
    );
}

/// A `wf-agents flow page` that is running, ended when the test is over.
struct Page {
    child: Child,
    port: u16,
}

impl Drop for Page {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Starts `wf-agents flow page` on these directories, on any free port, and waits until it says where it serves.
fn page(dirs: &[&Path]) -> Page {
    let mut child = Command::new(env!("CARGO_BIN_EXE_wf-agents"))
        .args(["flow", "page"])
        .args(dirs)
        .args(["--port", "0"])
        .stdout(Stdio::piped())
        .spawn()
        .expect("the command runs");
    let mut line = String::new();
    let mut stdout = BufReader::new(child.stdout.take().expect("its output"));
    stdout.read_line(&mut line).expect("its first line");
    let port = line
        .trim()
        .rsplit_once("http://127.0.0.1:")
        .and_then(|(_, rest)| rest.strip_suffix("/#/flow"))
        .and_then(|port| port.parse().ok());
    let Some(port) = port else {
        let _ = child.kill();
        panic!("the page did not say where it serves: {line:?}");
    };
    Page { child, port }
}

/// The JSON that `GET path` on the page answers.
fn get_json(page: &Page, path: &str) -> serde_json::Value {
    let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, page.port)).expect("the page is reached");
    write!(stream, "GET {path} HTTP/1.0\r\nHost: 127.0.0.1:{}\r\n\r\n", page.port).expect("the request is sent");
    let mut answer = String::new();
    stream.read_to_string(&mut answer).expect("the answer is read");
    let (head, body) = answer.split_once("\r\n\r\n").expect("an answer with a body");
    assert!(
        head.starts_with("HTTP/1.1 200") || head.starts_with("HTTP/1.0 200"),
        "{head}"
    );
    serde_json::from_str(body).expect("the body is JSON")
}

// The page lists a flow for each directory given, in the order given, each by the name its definition gives.
#[test]
fn the_flow_page_lists_the_flow_of_each_directory_it_is_given_in_the_order_given() {
    let other = small_with("flow.toml", "name = \"small\"", "name = \"other\"");
    let small = small();
    let page = page(&[other.path(), small.as_path()]);
    let listed = get_json(&page, "/api/v1/flows");
    let names: Vec<&str> = listed["flows"]
        .as_array()
        .expect("the rows")
        .iter()
        .map(|row| row["name"].as_str().expect("a name"))
        .collect();
    assert_eq!(names, ["other", "small"], "{listed}");
    assert_eq!(get_json(&page, "/api/v1/flows/small")["flow"]["name"], "small");
    assert_eq!(get_json(&page, "/api/v1/flows/other")["flow"]["name"], "other");
}

// The page finds a flow by its name, so two directories whose flows are named alike are refused.
#[test]
fn the_flow_page_refuses_two_directories_whose_flows_have_one_name() {
    let out = Command::new(env!("CARGO_BIN_EXE_wf-agents"))
        .args(["flow", "page"])
        .arg(small())
        .arg(small())
        .args(["--port", "0"])
        .output()
        .expect("the command runs");
    assert!(!out.status.success());
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(
        said.contains("another directory given holds a flow named small"),
        "{said}"
    );
}
