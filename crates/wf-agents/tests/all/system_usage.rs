//! What `wf-agents system` and `system usage` print of what the engine answers, the command run against a stand-in for
//! the engine that answers in the engine's own types.

use std::io::{Read, Write};
use std::process::Command;

use serde_json::{Value, json};
use web::system::usage::{Stats, Usage, UsageRow};

/// Runs `wf-agents` with these arguments against a stand-in that answers each path with what `answer` gives of it, and
/// gives what the command printed.
fn said(args: &[&str], answer: impl Fn(&str) -> Value + Send + 'static) -> String {
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("a port is free");
    let port = listener.local_addr().expect("the port is known").port();
    // Serves until the test's process ends.
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut head = Vec::new();
            let mut byte = [0u8; 1];
            while !head.ends_with(b"\r\n\r\n") && matches!(stream.read(&mut byte), Ok(1)) {
                head.push(byte[0]);
            }
            let head = String::from_utf8_lossy(&head);
            let path = head.split(' ').nth(1).unwrap_or_default();
            let body = answer(path).to_string();
            let response = format!(
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\
                 connection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(response.as_bytes()).expect("answered");
        }
    });
    let out = Command::new(env!("CARGO_BIN_EXE_wf-agents"))
        .args(args)
        .args(["--port", &port.to_string()])
        .output()
        .expect("the command runs");
    assert!(
        out.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).expect("the output is text")
}

// Each kind of token is said under its own name (acceptance: count, cost, input, 5m-write, 1h-write, read and output),
// and what is of unknown duration or not split apart from them.
#[test]
fn the_usage_says_each_kind_of_token_under_its_own_name() {
    let said = said(&["system", "usage"], |_| {
        let stats = Stats {
            count: 6,
            usd_micros: 1_500_000,
            input_tokens: 11,
            write_5m_tokens: 12,
            write_1h_tokens: 13,
            cached_tokens: 14,
            output_tokens: 15,
            write_unknown_tokens: 16,
            unsplit_tokens: 17,
            ..Stats::default()
        };
        let usage = Usage {
            by: vec!["model".to_string()],
            total: stats.clone(),
            rows: vec![UsageRow {
                key: vec![Some("m".to_string())],
                stats,
            }],
            left_out: 0,
            empty_rounds: 0,
        };
        serde_json::to_value(usage).expect("JSON")
    });
    let group = "m: 6 rounds, pings and forks, $1.50; tokens: input 11, cache write 5 min 12, 1 h 13, read 14, \
                 output 15, cache write of unknown duration 16, fresh and written not told apart 17";
    assert!(said.contains(group), "{said}");
}

// `system` cuts each of its lists of spend to the limit and says how many it left out and how to see them (acceptance:
// each list cut to `--limit` with the number left out), also where the limit leaves none to list.
#[test]
fn system_says_what_a_limit_of_nothing_left_out_of_the_lists_of_spend() {
    let said = said(&["system", "--limit", "0"], |path| {
        if path.starts_with("/api/v1/system/under-way") || path.starts_with("/api/v1/system/blocked") {
            json!([])
        } else if path.starts_with("/api/v1/system/usage") {
            let usage = Usage {
                by: vec!["model".to_string()],
                total: Stats::default(),
                rows: Vec::new(),
                left_out: 2,
                empty_rounds: 0,
            };
            serde_json::to_value(usage).expect("JSON")
        } else {
            let spent = serde_json::to_value(web::works::Spent::default()).expect("JSON");
            json!({
                "now": 0, "from": null, "spent": spent, "weeks": [], "byCell": [], "byModel": [], "byWork": [],
                "merged": [], "cancelled": [], "added": [], "sentBack": [], "failed": [],
            })
        }
    });
    for by in ["model", "account"] {
        let how = format!("And 2 more: wf-agents system usage --days 7 --by {by} --limit 2");
        assert!(said.contains(&how), "{how:?} is not in:\n{said}");
    }
}
