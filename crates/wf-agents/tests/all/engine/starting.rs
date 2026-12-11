//! `wf-agents run` starting: what keeps it from starting, and going on from the store when started again.

use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::PathBuf;

use crate::engine::{
    Engine, Place, SCRIPT, home_flow, home_waits, is_time, launches, plain, plain_line, root_waits, run, run_on,
    run_plain_on, trial, unstamped,
};

#[test]
fn a_script_that_names_what_the_flow_lacks_keeps_the_engine_from_starting() {
    let place = Place::new("[[flows.trial.rounds]]\ncell = \"bild\"\n");
    let out = run(&place.data(), &place.script()).output().expect("the command runs");
    assert!(!out.status.success());
    assert_eq!(
        unstamped(&out.stderr),
        format!(
            "{}: flows.trial.rounds[0]: the flow trial has no cell bild\n",
            place.script().display()
        )
    );
    // Every line the engine writes begins with its time. Fails where a line of the engine's log goes without one.
    let raw = String::from_utf8_lossy(&out.stderr);
    assert!(raw.lines().count() >= 1, "the engine said nothing");
    for line in raw.lines() {
        assert!(line.split_once(' ').is_some_and(|(time, _)| is_time(time)), "{line:?}");
    }
}

// A directory there is none of is refused, though `run` gives `--new` where a directory holds no store, as every first
// start does: `--new` makes the store of a directory, not the directory itself.
#[test]
fn the_engine_does_not_start_without_its_data_directory() {
    let place = Place::new(SCRIPT);
    let data = place.dir.path().join("nowhere");
    let out = run(&data, &place.script()).output().expect("the command runs");
    assert!(!out.status.success());
    assert_eq!(
        unstamped(&out.stderr),
        format!(
            "{}: no such directory: the data directory is made before the engine runs in it\n",
            data.display()
        )
    );
    assert!(!data.exists());
}

// A directory that is no data directory is not made one by being named: with no store in it, nothing is made unless
// the engine is told the directory is new, whatever else the directory holds.
#[test]
fn a_directory_that_holds_no_store_is_refused_without_new_and_nothing_is_made_in_it() {
    let place = Place::new(SCRIPT);
    let data = place.data();
    // What a data directory holds before its first start (git in it, ignoring the worktrees), and what none holds.
    std::fs::create_dir(data.join(".git")).unwrap();
    std::fs::write(data.join(".gitignore"), "worktrees/\n").unwrap();
    std::fs::write(data.join("notes.txt"), "Mine.\n").unwrap();
    for held in [true, false] {
        if !held {
            std::fs::remove_dir_all(data.join(".git")).unwrap();
            std::fs::remove_file(data.join(".gitignore")).unwrap();
            std::fs::remove_file(data.join("notes.txt")).unwrap();
        }
        let out = run_plain_on(&data, &trial(), &place.script(), 0)
            .output()
            .expect("the command runs");
        assert!(!out.status.success());
        assert_eq!(
            unstamped(&out.stderr),
            format!(
                "{}: the directory holds no store, and no engine makes one in a directory it was not told is new: \
                 start the engine with --new to make the data directory's store here\n",
                data.display()
            )
        );
        assert!(!data.join("store.sqlite").exists() && !data.join("engine.lock").exists());
    }
}

// The program's own flows are taken out into the data directory as the engine starts, and the hold of the directory is
// made then: a directory refused for holding no store has neither made in it.
#[test]
fn a_directory_refused_for_holding_no_store_has_none_of_the_programs_flows_or_its_hold_made_in_it() {
    let place = Place::new(SCRIPT);
    let data = place.data();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_wf-agents"))
        .arg("run")
        .arg("--data")
        .arg(&data)
        .arg("--script")
        .arg(place.script())
        .args(["--port", "0"])
        .output()
        .expect("the command runs");
    assert!(!out.status.success());
    assert!(
        unstamped(&out.stderr).contains("the directory holds no store"),
        "{out:?}"
    );
    let made: Vec<_> = std::fs::read_dir(&data)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert!(made.is_empty(), "{made:?}");
}

// Told that a directory is new where it holds a store, the engine refuses before it makes anything: it reads only
// whether the store's file is there, so an empty file stands for the store and no engine is started. That `--new` makes
// the store is shown by the first start of every other test of the engine, which gives it where the directory holds none
// (`run_on`), and that a directory with a store is run in without it by every start after the first.
#[test]
fn a_directory_that_holds_a_store_is_refused_new_and_nothing_is_made_in_it() {
    let place = Place::new(SCRIPT);
    let data = place.data();
    std::fs::write(data.join("store.sqlite"), "").unwrap();
    let out = run_plain_on(&data, &trial(), &place.script(), 0)
        .arg("--new")
        .output()
        .expect("the command runs");
    assert!(!out.status.success());
    assert_eq!(
        unstamped(&out.stderr),
        format!(
            "{}: the data directory holds a store already: start the engine without --new\n",
            data.display()
        )
    );
    assert!(!data.join("engine.lock").exists());
    assert_eq!(
        std::fs::metadata(data.join("store.sqlite")).unwrap().len(),
        0,
        "the store's file is left as it was"
    );
}

#[test]
fn a_command_with_no_engine_to_talk_to_says_so() {
    let port = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_wf-agents"))
        .args(["list", "--port", &port.to_string()])
        .output()
        .expect("the command runs");
    assert!(!out.status.success());
    let said = unstamped(&out.stderr);
    assert!(
        said.starts_with(&format!("No engine answers at 127.0.0.1:{port}: ")),
        "{said}"
    );
}

#[test]
fn started_again_on_a_work_going_on_the_engine_pauses_it_until_the_owner_lets_it_on() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
    engine.add(&[
        "add",
        "--title",
        "Greet the user",
        "--flow",
        "trial",
        "--project",
        "script",
        "--write",
        "request=Please.",
    ]);
    engine.says(&["resume", "3"]);
    engine.until(&["show", "3"], |line| {
        line.starts_with("Now: waits at plan for the owner")
    });
    drop(engine);

    let engine = Engine::start(&place);
    let held = "1 paused together by the engine as it started with works going on; none begins a round but to answer a \
                note, until `wf-agents resume --all` or each is let on";
    let waiting = "The engine started with works going on and paused them together until the owner has looked: 1 still \
                   wait, and none begins a round but to answer a note, until `wf-agents resume --all` or each is let on. \
                   For ";
    assert_eq!(
        plain(&engine.says(&["list"])),
        format!(
            "{held}; slots taken: script 0 of 2.\nscript: 3 not ended (1 waiting for the owner, 2 waiting for items).\n{}\n{}\n#3 (project script) \"Greet the user\" at level 1, W3 on trial: waits at plan for the owner to \
             answer halt 2: its run reached its limit, 2 returns having been sent back\n",
            root_waits(1),
            home_waits(3)
        )
    );
    // `wait` says first, of what stands, that the engine waits for the owner.
    let said = engine.says(&["wait", "--for", "0"]);
    assert!(
        (said.lines().nth(1)).is_some_and(|line| line.starts_with(waiting)),
        "{said}"
    );
    // The answer is taken, and the plan's next round waits for the owner to let the work on.
    engine.says(&["let-go", "3", "--halt", "2"]);
    engine.until(&["list"], |line| {
        plain_line(line).contains("paused at plan by the engine.")
    });
    assert!(
        engine
            .says(&["resume", "--all"])
            .starts_with("Started 1 work.\nWorks go on; ")
    );
    engine.until(&["list", "--all"], |line| plain_line(line).ends_with(": merged"));
}

#[test]
fn a_second_engine_on_a_data_directory_one_drives_does_not_start() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
    engine.add(&[
        "add",
        "--title",
        "Greet the user",
        "--flow",
        "trial",
        "--project",
        "script",
        "--write",
        "request=Please.",
    ]);
    let out = run(&place.data(), &place.script()).output().expect("the command runs");
    assert!(!out.status.success());
    assert_eq!(
        unstamped(&out.stderr),
        format!(
            "{}: an engine already runs on this data directory, and only one may\n",
            place.data().display()
        )
    );
    assert!(
        out.stdout.is_empty(),
        "the second engine served: {}",
        String::from_utf8_lossy(&out.stdout)
    );
    // The first goes on as it was.
    assert_eq!(
        plain(&engine.says(&["list"])),
        format!(
            "Works go on; slots taken: script 0 of 2.\nscript: 3 not ended (2 waiting for items, 1 not started).\n{}\n{}\n#3 (project script) \"Greet the user\" at level 1, W3 on trial: not started, paused at plan\n",
            root_waits(1),
            home_waits(3)
        )
    );
    // The refused start kept no launch of its own, and the first launch has not ended.
    assert_eq!(launches(&place.data()), [(1, None, None)]);
}

#[test]
fn an_engine_whose_port_is_taken_opens_no_store() {
    let place = Place::new(SCRIPT);
    let taken = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = taken.local_addr().unwrap().port();
    let out = run_on(&place.data(), &trial(), &place.script(), port)
        .output()
        .expect("the command runs");
    assert!(!out.status.success());
    let said = unstamped(&out.stderr);
    assert!(said.starts_with(&format!("127.0.0.1:{port}: ")), "{said}");
    assert!(!place.data().join("store.sqlite").exists(), "the store was opened");
}

// The engine keeps its flows, and the page finds them, by their names: two flows of one name would leave one unused.
#[test]
fn two_flows_of_one_name_keep_the_engine_from_starting() {
    let place = Place::new(SCRIPT);
    let out = run_on(&place.data(), &trial(), &place.script(), 0)
        .arg("--flow")
        .arg(trial())
        .output()
        .expect("the command runs");
    assert!(!out.status.success());
    let said = unstamped(&out.stderr);
    assert!(
        said.contains(": two of the flows given have this name, and the engine keeps its flows by their names"),
        "{said}"
    );
    assert!(!place.data().join("store.sqlite").exists(), "the store was opened");
}

#[test]
fn a_flow_that_does_not_compile_keeps_the_engine_from_starting() {
    let place = Place::new(SCRIPT);
    let flow = place.dir.path().join("flow");
    // The files beside the flows that the trial flow uses are beside the copy too.
    crate::copy_all(&trial(), &flow);
    crate::copy_all(&trial().join("../agents"), &place.dir.path().join("agents"));
    let merge = flow.join("cells/merge.toml");
    let text = std::fs::read_to_string(&merge).unwrap();
    std::fs::write(&merge, text.replacen("watches = [\"code\"]", "watches = [\"kode\"]", 1)).unwrap();
    let out = run_on(&place.data(), &flow, &place.script(), 0)
        .output()
        .expect("the command runs");
    assert!(!out.status.success());
    assert_eq!(
        unstamped(&out.stderr),
        format!(
            "{}/cells/merge.toml watches[0]: the block kode is defined by no file of the flow: it has no blocks/kode.toml and is not among the engine's data the flow names\n",
            flow.display()
        )
    );
    assert!(!place.data().join("store.sqlite").exists(), "the store was opened");
}

#[test]
fn a_command_whose_engine_stops_answering_once_asked_says_it_may_have_been_taken() {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    // Takes the connection and the request, and answers nothing.
    let taker = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = [0u8; 1024];
        let _ = std::io::Read::read(&mut stream, &mut request);
    });
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_wf-agents"))
        .args(["pause", "1", "--port", &port.to_string()])
        .output()
        .expect("the command runs");
    taker.join().unwrap();
    assert!(!out.status.success());
    let said = unstamped(&out.stderr);
    let lost = format!("The engine at 127.0.0.1:{port} stopped answering after it was asked: ");
    assert!(said.starts_with(&lost), "{said}");
    assert!(said.contains("What was asked may have been taken"), "{said}");
}

// `let-go` is given a cell or a halt, never both and never neither. The command line refuses either before it asks an
// engine anything, so no engine is started: each is run once and fails at once.
#[test]
fn let_go_takes_a_cell_or_a_halt_and_neither_both_nor_none() {
    for args in [
        &["let-go", "1"][..],
        &["let-go", "1", "build", "--halt", "3"][..],
        &["let-go", "1", "--call", "3"][..],
    ] {
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_wf-agents"))
            .args(args)
            .args(["--port", "1"])
            .output()
            .expect("the command runs");
        assert_eq!(out.status.code(), Some(2), "{args:?}: {out:?}");
        let said = unstamped(&out.stderr);
        assert!(said.contains("Usage:") && said.contains("let-go"), "{args:?}: {said}");
    }
}

/// The names of the flows the repository defines: each directory of `flow/` that holds a flow's file, in order.
fn defined_flows() -> Vec<String> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../flow");
    let mut names: Vec<String> = std::fs::read_dir(&root)
        .expect("flow/ is read")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.join("flow.toml").is_file())
        .map(|path| path.file_name().expect("a name").to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// What `GET path` on the engine's port answers: the JSON of its body.
fn get_json(port: u16, path: &str) -> serde_json::Value {
    let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).expect("the engine is reached");
    write!(stream, "GET {path} HTTP/1.0\r\nHost: 127.0.0.1:{port}\r\n\r\n").expect("the request is sent");
    let mut answer = String::new();
    stream.read_to_string(&mut answer).expect("the answer is read");
    let (head, body) = answer.split_once("\r\n\r\n").expect("an answer with a body");
    assert!(
        head.starts_with("HTTP/1.1 200") || head.starts_with("HTTP/1.0 200"),
        "{head}"
    );
    serde_json::from_str(body).expect("the body is JSON")
}

/// The time now, in milliseconds since the start of 1970.
fn now_ms() -> u64 {
    let since = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("the clock is after 1970");
    u64::try_from(since.as_millis()).expect("the time fits")
}

#[test]
fn the_engine_runs_every_flow_the_program_carries_in_the_order_of_their_names_and_says_its_version() {
    // Reference: the repository's `flow/` read from the disk by the test itself, and `wf-agents --version`, which says
    // the same version as the engine's start line.
    let place = Place::new("[took]\nms = 0\n");
    let flows = defined_flows();
    assert!(flows.len() >= 2, "the repository defines at least two flows: {flows:?}");
    // No flow is named: the engine runs every flow the program carries.
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_wf-agents"));
    // The place's data directory holds no store yet, which `--new` makes.
    command.arg("run").arg("--data").arg(place.data()).arg("--new");
    command.arg("--script").arg(place.script()).args(["--port", "0"]);
    let before = now_ms();
    let mut engine = Engine::start_with(command);
    let said_version = engine.log_line();
    let version = std::process::Command::new(env!("CARGO_BIN_EXE_wf-agents"))
        .arg("--version")
        .output()
        .expect("the command runs");
    assert!(version.status.success());
    let version = String::from_utf8(version.stdout).unwrap();
    assert!(
        version.starts_with(&format!("wf-agents {} (", env!("CARGO_PKG_VERSION"))) && version.trim_end().ends_with(')'),
        "{version:?}"
    );
    // The line says the launch the store keeps: the first, in a data directory that held no store, with a time.
    assert!(
        said_version.split_once(' ').is_some_and(|(time, _)| is_time(time)),
        "{said_version:?}"
    );
    assert_eq!(
        unstamped(said_version.as_bytes()),
        format!("{} launch 1 began\n", version.trim_end()),
        "the start line and `--version` say different things"
    );
    // The engine says the program it runs, the one `--version` says, and since when its launch began, which was after the
    // test began it and before this looked; `list` says them in a line first.
    let program = version
        .trim_end()
        .strip_prefix("wf-agents ")
        .expect("the version names the program");
    let engine_says = get_json(engine.port, "/api/v1/engine");
    let after = now_ms();
    assert_eq!(engine_says["running"]["program"], program, "{engine_says}");
    let since = engine_says["running"]["since"]
        .as_u64()
        .expect("the time the launch began");
    assert!((before..=after).contains(&since), "{before} <= {since} <= {after}");
    // The engine reads the samples of its own load for the system's answer through the file the launch is kept in: the
    // first stretch is a minute long, so no day has a sample yet, which the answer says as none and not as a file it could
    // not read.
    let system = get_json(engine.port, &format!("/api/v1/system?weeks={before}"));
    let days = system["load"]["days"].as_array().expect("the days of the load");
    assert!(
        system["load"]["unreadable"].is_null() && !days.is_empty() && days.iter().all(|day| day["recorded"].is_null()),
        "{}",
        system["load"]
    );
    let listed = engine.says(&["list"]);
    let first = listed.lines().next().expect("a first line");
    let in_list = first.strip_prefix(&format!("Runs wf-agents {program} since "));
    assert!(in_list.is_some_and(|time| time.ends_with(" UTC.")), "{first}");
    // The store keeps the same launch: the program and the time the engine says, and a version for each flow it runs,
    // of the flows the program carries.
    let db = rusqlite::Connection::open(place.data().join("store.sqlite")).expect("the store opens");
    let kept: (String, u64) = db
        .query_row("SELECT program, time FROM launches", [], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })
        .expect("one launch is kept");
    assert_eq!(kept, (program.to_string(), since));
    let mut kept_flows: Vec<String> = db
        .prepare("SELECT name FROM launch_flows WHERE launch = 1")
        .expect("the query is made")
        .query_map([], |row| row.get(0))
        .expect("the rows are read")
        .collect::<Result<_, _>>()
        .expect("the rows are read");
    kept_flows.sort();
    assert_eq!(
        kept_flows, flows,
        "the names are sorted, as the repository's flows are listed"
    );
    // The files the engine runs on are the program's, taken out of the repository's `flow/` of the build.
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../flow");
    for name in &flows {
        assert_eq!(
            std::fs::read(place.data().join("flows").join(name).join("flow.toml"))
                .expect("the flow's file is taken out"),
            std::fs::read(root.join(name).join("flow.toml")).unwrap(),
            "{name}"
        );
    }
    assert_eq!(
        std::fs::read(place.data().join("flows").join(flow::agents::RULES_FILE))
            .expect("what is said to every agent is taken out beside the flows"),
        std::fs::read(root.join(flow::agents::RULES_FILE)).unwrap()
    );
    // The flow page lists every flow the program carries, in the order of their names, each on the version the engine runs it on, which the
    // files the page reads still make.
    let listed = get_json(engine.port, "/api/v1/flows");
    let rows = listed["flows"].as_array().expect("the rows");
    assert_eq!(
        rows.iter().map(|r| r["name"].as_str().unwrap()).collect::<Vec<_>>(),
        flows.iter().map(String::as_str).collect::<Vec<_>>(),
        "{listed}"
    );
    let mut versions = Vec::new();
    for row in rows {
        assert_eq!(row["state"], "compiled", "{row}");
        assert_eq!(row["installed"]["same"], true, "{row}");
        versions.push(row["installed"]["version"].as_str().expect("a version").to_string());
        let name = row["name"].as_str().unwrap();
        let shown = get_json(engine.port, &format!("/api/v1/flows/{name}"));
        assert_eq!(shown["state"], "compiled", "{shown}");
        assert_eq!(shown["flow"]["name"], name, "{shown}");
        assert_eq!(shown["installed"], row["installed"], "{name}");
    }
    versions.sort();
    versions.dedup();
    assert_eq!(
        versions.len(),
        flows.len(),
        "each flow has a version of its own: {listed}"
    );
    // What the install reads of an engine that runs, decoded as the install decodes it: the commit its program was built
    // from, which is the one `--version` says; and how many works it paused as it started.
    let built: web::build::Built = serde_json::from_value(get_json(engine.port, "/api/v1/engine/build"))
        .expect("the install reads the commit the engine's program was built from");
    let said = version
        .trim_end()
        .strip_suffix(')')
        .and_then(|said| said.rsplit_once('('));
    assert_eq!(Some(built.commit.as_str()), said.map(|(_, commit)| commit), "{version}");
    let state: web::works::Engine =
        serde_json::from_value(get_json(engine.port, "/api/v1/engine")).expect("the install reads the engine");
    assert_eq!(
        state.paused_together.by_engine, 0,
        "a new data directory has no works to pause"
    );
    let deliver = rows
        .iter()
        .find(|r| r["name"] == "deliver")
        .expect("the deliver flow is listed");
    assert_eq!(deliver["cells"], serde_json::json!(["V1"]), "{deliver}");
    // Every flow the program carries runs: an item is added as a root of each. A flow whose definition says its items stand at a root
    // takes it, and every other refuses it for that alone, which only a flow the engine runs is. The background is
    // written where the flow has one: the architect's root has none. Fails where a flow that says so refuses a root, or
    // one that does not says so takes it.
    let roots: Vec<&String> = flows.iter().filter(|name| stands_at_a_root(name)).collect();
    assert!(
        !roots.is_empty() && roots.len() < flows.len(),
        "the flows hold one whose items stand at a root and one whose items do not: {roots:?} of {flows:?}"
    );
    for name in &flows {
        let shown = get_json(engine.port, &format!("/api/v1/flows/{name}"));
        let blocks = shown["flow"]["blocks"].as_array().expect("the flow's blocks");
        let background = blocks.iter().any(|block| block["name"] == "background");
        let mut args = vec![
            "add",
            "--title",
            "Try it",
            "--flow",
            name.as_str(),
            "--project",
            "script",
            "--root",
        ];
        if background {
            args.extend(["--write", "background=What it is to try."]);
        }
        let out = engine.command(&args);
        let (said, refused) = (
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr),
        );
        match stands_at_a_root(name) {
            true => assert!(
                out.status.success() && said.starts_with("Added item"),
                "{name} says its items stand at a root: {said}{refused}"
            ),
            false => assert!(
                !out.status.success() && refused.contains(&format!("flow {name} says no such thing")),
                "{name} says nothing of a root: {said}{refused}"
            ),
        }
    }
    drop(engine);
}

/// Whether the repository's flow of this name says its items stand at a root, as its definition writes it: `root` of
/// its `flow.toml`, which a flow that says nothing of it leaves false.
fn stands_at_a_root(name: &str) -> bool {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../flow/{name}/flow.toml"));
    let text = std::fs::read_to_string(&path).expect("the flow's definition is read");
    let definition: toml::Table = toml::from_str(&text).expect("the flow's definition is TOML");
    match definition.get("root") {
        Some(root) => root.as_bool().expect("`root` is true or false"),
        None => false,
    }
}

// A store that holds a work of a flow the engine is not given is found by `settings check`, which says the work and the
// flow, and the engine started on the same store and the same flows refuses it for that cause. Fails where the check
// passes such a store, says another flow, or agrees with an engine that starts; and where the engine starts on it.
#[test]
fn the_check_and_the_engine_refuse_a_store_that_holds_a_work_of_a_flow_not_given_for_the_same_cause() {
    let place = Place::new(SCRIPT);
    let data = place.data();
    drop(store::Store::open(data.join("store.sqlite")).expect("the store is made"));
    let db = rusqlite::Connection::open(data.join("store.sqlite")).expect("the store opens");
    db.execute("INSERT INTO items (title, added) VALUES ('an item', 1)", [])
        .expect("an item is kept");
    db.execute("INSERT INTO works (item, flow, added) VALUES (1, 'gone', 1)", [])
        .expect("a work of a flow that is not given is kept");
    drop(db);
    let checked = std::process::Command::new(env!("CARGO_BIN_EXE_wf-agents"))
        .args(["settings", "check", "--data"])
        .arg(&data)
        .arg("--flow")
        .arg(trial())
        .arg("--flow")
        .arg(home_flow())
        .arg("--settings")
        .arg(place.dir.path().join("install.toml"))
        .output()
        .expect("the command runs");
    assert!(!checked.status.success(), "{checked:?}");
    let said = String::from_utf8_lossy(&checked.stderr);
    assert!(
        said.contains("the flow gone is none of the flows the engine would run")
            && said.contains("1 work on it, the first W1"),
        "{said}"
    );
    let ran = run_plain_on(&data, &trial(), &place.script(), 0)
        .output()
        .expect("the command runs");
    assert!(!ran.status.success(), "{ran:?}");
    let refused = unstamped(&ran.stderr);
    assert!(
        refused.contains("W1 runs on the flow gone, which was not given"),
        "{refused}"
    );
}

// Flows given as directories run, and are listed on the flow page, in the order they are given. Fails where they are
// put in the order of their names, as the program's own are.
#[test]
fn flows_given_as_directories_are_listed_in_the_order_given() {
    let place = Place::new("[took]\nms = 0\n");
    let mut flows = defined_flows();
    // The last by name first: the order given is not the order of the names.
    flows.reverse();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../flow");
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_wf-agents"));
    command.arg("run").arg("--data").arg(place.data()).arg("--new");
    for name in &flows {
        command.arg("--flow").arg(root.join(name));
    }
    command.arg("--script").arg(place.script()).args(["--port", "0"]);
    let engine = Engine::start_with(command);
    let listed = get_json(engine.port, "/api/v1/flows");
    let rows = listed["flows"].as_array().expect("the rows");
    assert_eq!(
        rows.iter().map(|r| r["name"].as_str().unwrap()).collect::<Vec<_>>(),
        flows.iter().map(String::as_str).collect::<Vec<_>>(),
        "{listed}"
    );
}

#[test]
fn the_version_the_program_says_is_its_own_and_there_is_no_version_command() {
    let said = std::process::Command::new(env!("CARGO_BIN_EXE_wf-agents"))
        .arg("--version")
        .output()
        .expect("the command runs");
    assert!(said.status.success());
    let said = String::from_utf8(said.stdout).unwrap();
    let inner = said
        .strip_prefix(&format!("wf-agents {} (", env!("CARGO_PKG_VERSION")))
        .and_then(|rest| rest.strip_suffix(")\n"))
        .unwrap_or_else(|| panic!("{said:?} is not `wf-agents <version> (<commit>)`"));
    assert!(!inner.is_empty() && !inner.contains('\n'), "{said:?}");
    let other = std::process::Command::new(env!("CARGO_BIN_EXE_wf-agents"))
        .arg("version")
        .output()
        .expect("the command runs");
    assert!(!other.status.success(), "a `version` command exists");
}

// The installation's sample, its Codex table taken in as the sample says (the first `#` of each of its lines taken
// out, and each price written in place of `<dollars>`) and Codex named the program in use, reads under the
// programs the binary registers, each level given the model and the context to compact at the sample gives it. The
// reference is the sample's own word that its Codex table is there to be used, and `docs/installing.md`, which sends an
// installation's settings to it. Fails where the sample's Codex numbers are outside what Codex takes, a model it names
// is one Codex does not, or a model lacks the prices a program that reports no cost needs: an owner following the
// sample would then have an engine that refuses to start, or where a line that says what a setting is reads as TOML
// once its first `#` is taken out, as the sample's words say of every line. Microseconds.
#[test]
fn the_samples_codex_table_taken_in_reads_under_codex() {
    let sample = include_str!("../../../../carry/install.sample.toml");
    let start = sample
        .find("# [agents.programs.codex]\n")
        .expect("the sample has a Codex table");
    let end = start + sample[start..].find("\n\n").expect("the table ends");
    let taken: Vec<String> = (sample[start..end].lines())
        .map(|line| {
            let uncommented = line
                .strip_prefix('#')
                .expect("every line of the table is commented out");
            uncommented.replace("<dollars>", "1.25")
        })
        .collect();
    let text = format!("{}{}{}", &sample[..start], taken.join("\n"), &sample[end..]).replacen(
        "\nprogram = \"claude\"\n",
        "\nprogram = \"codex\"\n",
        1,
    );
    assert!(
        text.contains("\nprogram = \"codex\"\n"),
        "the sample names the program in use"
    );
    let programs = carry::Registry::new(
        vec![std::sync::Arc::new(claude::Claude), std::sync::Arc::new(codex::Codex)],
        claude::NAME,
    )
    .expect("two programs");
    let settings = carry::Settings::read(&text, &programs).unwrap_or_else(|why| panic!("{why}"));
    let codex = settings.program();
    for (level, model, at) in [
        ("1", "gpt-6-luna", 230_000),
        ("2", "gpt-6.1-terra", 430_000),
        ("3", "gpt-6.2-sol", 430_000),
        ("4", "gpt-6.2-astra", 230_000),
    ] {
        assert_eq!(
            codex.models.get(level).map(String::as_str),
            Some(model),
            "level {level}"
        );
        assert_eq!(
            settings.compact_at(&settings.agents.program, level),
            Ok(at),
            "level {level}"
        );
        assert!(codex.prices.contains_key(model), "{model} is priced");
    }
}
