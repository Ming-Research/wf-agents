//! Fork requests and continuations through the command line.

use crate::engine::{Engine, Place, SCRIPT};

#[test]
fn a_fork_of_a_round_that_did_not_run_or_of_no_work_is_refused_with_why() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
    let question = place.data().join("question.md");
    std::fs::write(&question, "Which words can be read two ways?").expect("written");
    let question = question.to_string_lossy().to_string();
    let added = engine.add(&[
        "add",
        "--title",
        "Greet the user",
        "--flow",
        "trial",
        "--project",
        "script",
        "--write",
        "request=Greet the user, please.",
    ]);
    assert!(added.starts_with("Added item #3 with its work W3"), "{added}");
    // A scripted round runs on no agents' program, so no round of the work ran on one.
    let said = engine.refuses(&["fork", "3", "1", "--question", &question, "--into", "found"]);
    assert_eq!(said.trim_end(), "W3 has no round of run 1 that ran.");
    let said = engine.refuses(&[
        "fork",
        "3",
        "1",
        "--round",
        "2",
        "--question",
        &question,
        "--into",
        "found",
    ]);
    assert_eq!(said.trim_end(), "W3 has no round 2 of run 1 that ran.");
    // A preview goes through the engine with no question and no block, and takes neither.
    let said = engine.refuses(&["fork", "3", "1", "--preview"]);
    assert_eq!(said.trim_end(), "W3 has no round of run 1 that ran.");
    let said = engine.refuses(&["fork", "3", "1", "--round", "2", "--preview"]);
    assert_eq!(said.trim_end(), "W3 has no round 2 of run 1 that ran.");
    let said = engine.refuses(&["fork", "3", "1", "--preview", "--into", "found"]);
    assert!(said.contains("cannot be used with"), "{said}");
    let said = engine.refuses(&["fork", "9", "1", "--question", &question, "--into", "found"]);
    assert_eq!(said.trim_end(), "There is no work W9.");
    let empty = place.data().join("empty.md");
    std::fs::write(&empty, " \n").expect("written");
    let said = engine.refuses(&[
        "fork",
        "3",
        "1",
        "--question",
        &empty.to_string_lossy(),
        "--into",
        "found",
    ]);
    assert_eq!(said.trim_end(), "The question says nothing.");
    let blank = engine.refuses(&["fork", "3", "1", "--question", &question, "--into", " "]);
    assert_eq!(blank.trim_end(), "The block the answer is written in is not named.");
    // Where the answer is written is part of the request: a fork asked with none is refused by the command line.
    let said = engine.refuses(&["fork", "3", "1", "--question", &question]);
    assert!(said.contains("--into"), "{said}");
}

#[tokio::test]
async fn the_printed_fork_continuation_reads_the_next_page_on_the_original_port() {
    use std::convert::Infallible;
    use std::net::Ipv4Addr;

    use http_body_util::{BodyExt, Full};
    use hyper::body::{Bytes, Incoming};
    use hyper::server::conn::http1;
    use hyper::service::service_fn;
    use hyper::{Method, Request, Response};
    use hyper_util::rt::TokioIo;
    use serde_json::{Value, json};
    use tokio::net::TcpListener;
    use tokio::process::Command;

    // Launch the binary to obtain its printed command, then run that command to check parsing, dispatch and stdout.
    // The HTTP stand-in serves two small replies without starting an engine or running a fork.
    async fn command(listener: &TcpListener, args: &[&str], method: Method, path: &str, reply: Value) -> String {
        let mut cli = Command::new(env!("CARGO_BIN_EXE_wf-agents"));
        cli.args(args).kill_on_drop(true);
        let output = cli.output();
        tokio::pin!(output);
        let stream = tokio::select! {
            accepted = listener.accept() => accepted.expect("the CLI connects on the test port").0,
            ended = &mut output => panic!("the CLI ended before connecting on the test port: {ended:?}"),
        };
        let reply = Bytes::from(reply.to_string());
        let reading = method == Method::GET;
        let (method, reply) = (&method, &reply);
        let service = service_fn(|request: Request<Incoming>| async move {
            assert_eq!(request.method(), method);
            assert_eq!(request.uri().path(), path);
            let body = request
                .into_body()
                .collect()
                .await
                .expect("the request body")
                .to_bytes();
            if reading {
                assert!(body.is_empty());
            }
            Ok::<_, Infallible>(Response::new(Full::new(reply.clone())))
        });
        let mut http = http1::Builder::new();
        http.keep_alive(false);
        let (result, served) = tokio::join!(output, http.serve_connection(TokioIo::new(stream), service));
        served.expect("the reply was served");
        let result = result.expect("the CLI ran");
        assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
        String::from_utf8(result.stdout).expect("the command output is text")
    }

    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.expect("a test port");
    let port = listener.local_addr().expect("the test address").port().to_string();
    assert_ne!(port, "7470", "the test uses a non-default port");
    let dir = tempfile::tempdir().expect("a directory for the question");
    let question = dir.path().join("question.md");
    std::fs::write(&question, "Why?").expect("the question is written");
    let first = command(
        &listener,
        &[
            "fork",
            "3",
            "7",
            "--question",
            question.to_str().expect("the file path is text"),
            "--into",
            "found",
            "--port",
            &port,
        ],
        Method::POST,
        "/api/v1/works/3/runs/7/forks",
        json!({
            "into": "found", "text": "The fork answered.", "usdMicros": 1,
            "round": [7, 1], "later": (1..=20).map(|round| [8, round]).collect::<Vec<_>>(),
            "kept": "fork.output", "account": "work", "remaining": 2, "next": "3-7-1-100-20"
        }),
    )
    .await;
    let args: Vec<_> = first
        .split('`')
        .filter_map(|text| text.strip_prefix("wf-agents "))
        .find(|args| args.starts_with("fork-later "))
        .expect("the CLI prints a continuation")
        .split_whitespace()
        .collect();
    let second = command(
        &listener,
        &args,
        Method::GET,
        "/api/v1/fork-later/3-7-1-100-20",
        json!({"round": [7, 1], "later": [[8, 21], [9, 1]], "remaining": 0}),
    )
    .await;
    assert_eq!(
        second.trim_end(),
        "It began at the end of run 7 round 1, the session's later rounds left out: run 8 round 21, run 9 round 1."
    );
}
