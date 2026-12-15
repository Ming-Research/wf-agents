//! `GET /api/v1/flows`: every flow the engine runs, one row each in the order the engine was given them, and the
//! routes of one flow by its name.

use std::path::Path;
use std::sync::Arc;

use axum::http::{Method, StatusCode};
use serde_json::json;
use web::{Flows, Offered};

use crate::routes::given::the_engine_s;
use crate::routes::{Shared, ask, edit, get_json, has, tiny};

/// A flow offered under this name, read from this shared definition.
fn offered(name: &str, shown: &Shared, installed: Option<Arc<flow::Compiled>>) -> Offered {
    Offered {
        name: name.to_string(),
        shown: shown.read(),
        has: Box::new(has),
        alike: web::given::Alike::default(),
        installed,
    }
}

/// The small flow with its runs limit written as this number.
fn with_runs(runs: u32) -> flow::Source {
    edit(tiny(), "flow.toml", "runs = 3", &format!("runs = {runs}"))
}

#[tokio::test]
async fn each_flow_is_a_row_in_the_order_it_was_given_with_what_its_files_write() {
    // "zeta" comes after "alpha" by name, and is given first.
    let router = web::router(Flows(vec![
        offered("zeta", &Shared::new(Ok(tiny())), None),
        offered("alpha", &Shared::new(Ok(with_runs(4))), None),
    ]));
    let row = |name: &str, runs: u32| {
        json!({
            "name": name,
            "state": "compiled",
            "cells": ["plan", "review", "merge"],
            "lines": ["engineer"],
            "tools": [],
            "limits": { "runs": runs, "returns": 2, "calls": 40, "leaves": 3 },
        })
    };
    assert_eq!(
        get_json(&router, "/api/v1/flows").await,
        json!({ "flows": [row("zeta", 3), row("alpha", 4)] })
    );
}

#[tokio::test]
async fn a_flow_that_does_not_compile_or_cannot_be_read_is_a_row_that_says_so_and_the_others_are_as_they_were() {
    let mut broken = tiny();
    broken.cells.insert("review".to_string(), "title = ".to_string());
    let router = web::router(Flows(vec![
        offered("fine", &Shared::new(Ok(tiny())), None),
        offered("broken", &Shared::new(Ok(broken)), None),
        offered("gone", &Shared::new(Err("gone".to_string())), None),
    ]));
    let list = get_json(&router, "/api/v1/flows").await;
    let rows = list["flows"].as_array().expect("the rows");
    assert_eq!(rows.len(), 3, "{list}");
    assert_eq!(rows[0]["state"], json!("compiled"), "{list}");
    assert_eq!(rows[0]["cells"], json!(["plan", "review", "merge"]));
    // The faults are counted as the page of the flow lists them.
    let faults = get_json(&router, "/api/v1/flows/broken").await["faults"].clone();
    assert!(!faults.as_array().unwrap().is_empty(), "{faults}");
    assert_eq!(
        rows[1],
        json!({ "name": "broken", "state": "faults", "faults": faults.as_array().unwrap().len() })
    );
    assert_eq!(
        rows[2],
        json!({ "name": "gone", "state": "unreadable", "reason": "gone" })
    );
}

#[tokio::test]
async fn each_row_says_the_version_the_engine_runs_that_flow_on_and_whether_its_files_still_make_it() {
    let run = |source: &flow::Source| Arc::new(flow::compile(source, &has(source)).expect("the flow compiles"));
    let version = |source: &flow::Source| web::installed_version(&run(source));
    let (kept, edited) = (tiny(), with_runs(4));
    assert_ne!(version(&kept), version(&edited));
    // Both flows started as the small flow; the files of the second have been edited since.
    let router = web::router(Flows(vec![
        offered("kept", &Shared::new(Ok(kept.clone())), Some(run(&kept))),
        offered("edited", &Shared::new(Ok(edited)), Some(run(&kept))),
    ]));
    let list = get_json(&router, "/api/v1/flows").await;
    assert_eq!(
        list["flows"][0]["installed"],
        json!({ "version": version(&kept), "same": true })
    );
    assert_eq!(
        list["flows"][1]["installed"],
        json!({ "version": version(&kept), "same": false })
    );
}

#[tokio::test]
async fn a_name_that_holds_a_space_and_a_slash_is_found_by_the_address_that_encodes_it() {
    let router = web::router(Flows(vec![
        offered("plain", &Shared::new(Ok(tiny())), None),
        offered("a b/c", &Shared::new(Ok(with_runs(4))), None),
    ]));
    assert_eq!(
        get_json(&router, "/api/v1/flows/a%20b%2Fc").await["flow"]["limits"]["runs"],
        4
    );
    assert_eq!(
        get_json(&router, "/api/v1/flows/a%20b%2Fc/given").await["state"],
        json!("unreadable")
    );
}

#[tokio::test]
async fn a_flow_is_found_by_its_name_and_a_name_that_is_not_a_flow_is_no_flow() {
    let router = web::router(Flows(vec![
        offered("zeta", &Shared::new(Ok(tiny())), None),
        offered("alpha", &Shared::new(Ok(with_runs(4))), None),
    ]));
    assert_eq!(
        get_json(&router, "/api/v1/flows/zeta").await["flow"]["limits"]["runs"],
        3
    );
    assert_eq!(
        get_json(&router, "/api/v1/flows/alpha").await["flow"]["limits"]["runs"],
        4
    );
    for path in [
        "/api/v1/flows/nothing",
        "/api/v1/flows/nothing/given",
        // The route of the one flow shown, which is no more.
        "/api/v1/flow",
        "/api/v1/flow/given",
    ] {
        let (status, _, body) = ask(&router, Method::GET, path).await;
        assert_eq!(
            status,
            StatusCode::NOT_FOUND,
            "{path}: {}",
            String::from_utf8_lossy(&body)
        );
    }
}

// The page tells a server that gives the flow alone (`wf-agents flow page`) from the one that has the items and the
// works by a head request for the projects the installation names, which only the second has: the first answers that it
// has no such path.
#[tokio::test]
async fn a_server_of_the_flows_alone_has_no_projects_to_be_asked_for() {
    let router = web::router(Flows(vec![offered("zeta", &Shared::new(Ok(tiny())), None)]));
    for method in [Method::HEAD, Method::GET] {
        let (status, _, _) = ask(&router, method.clone(), "/api/v1/projects").await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{method}");
    }
}

// What each is sent is read for the flow asked for: the engineer's flow has agent cells and no cell V1, and the deliver
// flow has the act of its cell V1 and no agent's cell.
#[tokio::test]
async fn what_an_agent_is_sent_is_read_for_the_flow_asked_for() {
    let flows = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow");
    let one = |name: &str| {
        let mut listed = Flows::dirs(flows.join(name), Box::new(the_engine_s));
        listed.0.remove(0)
    };
    let router = web::router(Flows(vec![one("engineer"), one("deliver")]));
    let engineer = get_json(&router, "/api/v1/flows/engineer/given").await;
    let deliver = get_json(&router, "/api/v1/flows/deliver/given").await;
    assert_eq!(engineer["state"], json!("compiled"), "{engineer}");
    assert_eq!(deliver["state"], json!("compiled"), "{deliver}");
    assert!(!engineer["cells"].as_object().unwrap().is_empty());
    assert!(engineer["acts"].get("V1").is_none(), "{engineer}");
    assert!(deliver["cells"].as_object().unwrap().is_empty(), "{deliver}");
    assert!(deliver["acts"].get("V1").is_some(), "{deliver}");
}
