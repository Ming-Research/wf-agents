//! The launch of the engine the driver runs on: kept as the driver opens, named by what is taken for each work, and
//! ended where the engine says how, and where opening fails after the launch was kept.

use driver::Launch;
use rusqlite::Connection;
use rusqlite::types::Value;
use store::EndHow;
use work::LaunchId;

use super::*;

/// The rows of a query of the store's file, each as the text of its values.
fn rows(h: &H, sql: &str) -> Vec<Vec<String>> {
    let db = Connection::open(&h.db.path).expect("the database opens");
    let mut query = db.prepare(sql).expect("the query is made");
    let columns = query.column_count();
    let read = query.query_map([], |row| {
        (0..columns)
            .map(|i| row.get::<_, Value>(i).map(|v| format!("{v:?}")))
            .collect::<Result<Vec<_>, _>>()
    });
    read.expect("the rows are read")
        .collect::<Result<_, _>>()
        .expect("the rows are read")
}

// Each opening keeps a launch of its own, numbered from one, with the program it was given and the version of each flow
// it was given, which are those the store keeps for the flows; the driver says which launch it runs on. Fails where an
// opening keeps none, keeps the flows of one launch under another, or does not number them in order.
#[test]
fn each_opening_keeps_a_launch_with_its_program_and_the_version_of_each_flow() {
    let mut h = H::new();
    assert_eq!(h.d().launched().id, LaunchId(1));
    assert_eq!(h.d().launched().program, "test");
    assert_eq!(h.d().launched().at, Time(START));
    h.reopen();
    assert_eq!(h.d().launched().id, LaunchId(2));
    assert_eq!(
        rows(&h, "SELECT n, program FROM launches ORDER BY n"),
        [["Integer(1)", "Text(\"test\")"], ["Integer(2)", "Text(\"test\")"]]
            .map(|row| row.map(str::to_string).to_vec())
    );
    let mut names: Vec<String> = h.flows.iter().map(|flow| format!("Text({:?})", flow.name)).collect();
    names.sort();
    for launch in 1..=2 {
        let kept = rows(
            &h,
            &format!(
                "SELECT l.name FROM launch_flows l JOIN flows f ON f.version = l.version AND f.name = l.name \
                 WHERE l.launch = {launch} ORDER BY l.name"
            ),
        );
        assert_eq!(kept.concat(), names, "the flows of launch {launch}");
    }
}

// The accounts the driver uses are those added for the agents' program its launch runs: an account added for one
// program is no account in use of another, though the store keeps it and the program it was added for uses it again; a
// name an account of another program holds is refused to a new one, saying whose it is. Fails where the account in use
// of one program is the account in use of another, or a name of another program's account is added again.
#[test]
fn the_accounts_used_are_those_added_for_the_program_the_launch_runs() {
    let mut h = H::new();
    h.add_account("key");
    h.take_account("key");
    let open = |program: &str| {
        let (store, _) = Failing::new(h.db.open());
        let launch = Launch::new("test", program);
        let opened = Driver::open(
            Box::new(store),
            [flows(), vec![deliver()]].concat(),
            slots_of(SLOTS),
            None,
            driver::ToolWords::default(),
            Time(h.clock + 1000),
            launch,
        );
        opened.expect("the driver opens").0
    };
    let names = |d: &Driver| {
        d.accounts()
            .live_for_program()
            .into_iter()
            .map(|l| l.name)
            .collect::<Vec<_>>()
    };
    let claude = open("claude");
    assert_eq!(
        (names(&claude), claude.accounts().in_use()),
        (vec!["key".to_string()], Some("key"))
    );
    let mut codex = open("codex");
    assert_eq!((names(&codex), codex.accounts().in_use()), (Vec::<String>::new(), None));
    assert_eq!(
        codex.add_account(Time(h.clock + 2000), "key", "codex"),
        Err(driver::Failed::NameInUse {
            name: "key".to_string(),
            program: "claude".to_string()
        })
    );
    codex
        .add_account(Time(h.clock + 3000), "plan", "codex")
        .expect("a name no account holds is added");
    assert_eq!(
        (codex.accounts().holder("plan"), codex.accounts().in_use()),
        (Some("codex"), None)
    );
    drop(codex);
    let claude = open("claude");
    assert_eq!(
        (names(&claude), claude.accounts().holder("plan")),
        (vec!["key".to_string()], Some("codex"))
    );
    assert_eq!(names(&open("codex")), ["plan"]);
}

// The program an account is added for is the one the owner names, not the one the launch runs: an account added for
// codex while the engine runs claude is codex's, is listed with its program, is no account of claude to use or take, is
// found by a pin, and is removed by the owner. Fails where the account takes the launch's program, is hidden from the
// list, is taken as the account in use, or cannot be removed.
#[test]
fn an_account_added_for_another_program_than_the_launch_runs_is_that_programs() {
    let mut h = H::new();
    h.add_account("key");
    h.take_account("key");
    h.add_account_for("plan", "codex");
    let accounts = h.dm().accounts().clone();
    assert_eq!(accounts.holder("plan"), Some("codex"));
    assert_eq!(
        (accounts.live().into_iter())
            .map(|l| (l.name, l.program))
            .collect::<Vec<_>>(),
        [
            ("key".to_string(), "claude".to_string()),
            ("plan".to_string(), "codex".to_string())
        ],
        "every program's accounts are listed, each with its program"
    );
    assert_eq!(
        (accounts.live_for_program().into_iter())
            .map(|l| l.name)
            .collect::<Vec<_>>(),
        ["key"],
        "only the program the engine runs has accounts to take or move among"
    );
    assert_eq!(
        (accounts.in_use(), accounts.program_of("plan")),
        (Some("key"), Some("codex".to_string()))
    );
    let now = h.now();
    assert_eq!(
        h.dm().take_account(now, "plan").err(),
        Some(driver::Failed::OfAnotherProgram {
            name: "plan".to_string(),
            program: "codex".to_string()
        })
    );
    h.dm()
        .remove_account(now, "plan")
        .expect("an account of another program is removed");
    assert_eq!(
        h.dm().accounts().removed(),
        [("plan".to_string(), store::AccountKind::Token, "codex".to_string())]
    );
}

// The text of the settings the engine read is kept with the launch it read them for, and a launch of a script keeps none.
// Fails where the text is not kept whole or is tied to the wrong launch.
#[test]
fn the_settings_text_a_launch_read_is_kept_with_it_and_none_with_a_launch_that_read_none() {
    let h = H::new();
    let text = "[projects.one]\nslots = 3\n";
    let (store, _) = Failing::new(h.db.open());
    let (driver, _) = Driver::open(
        Box::new(store),
        [flows(), vec![deliver()]].concat(),
        slots_of(SLOTS),
        None,
        driver::ToolWords::default(),
        Time(h.clock + 1000),
        Launch::new("test", "claude").with_settings(text),
    )
    .expect("the driver opens");
    assert_eq!(driver.launched().id, LaunchId(2));
    assert_eq!(
        rows(&h, "SELECT n, settings IS NULL FROM launches ORDER BY n"),
        [["Integer(1)", "Integer(1)"], ["Integer(2)", "Integer(0)"]].map(|row| row.map(str::to_string).to_vec())
    );
    assert_eq!(
        rows(
            &h,
            "SELECT text FROM launches l JOIN settings_texts s ON s.digest = l.settings WHERE l.n = 2"
        ),
        [[format!("Text({text:?})")]]
    );
}

// What is taken for a work names the launch that took it: the pause the owner's adding made and the letting on are the
// first launch's, the engine's pause as it opened again is the second's, and the place of each entry says it. Fails where
// a moment names no launch, or one that did not take it.
#[test]
fn each_thing_taken_for_a_work_names_the_launch_that_took_it() {
    let mut h = H::new();
    let (_, a) = h.add(new_item("a", &[], "short"));
    h.let_on(a);
    h.reopen();
    let kept = h.d().work(a).expect("the work is held");
    let pauses = &kept.work.records.pauses;
    assert_eq!(pauses.len(), 3, "the owner's, the letting on, the engine's: {pauses:?}");
    assert_eq!(kept.work.launch_of(pauses[0].at), Some(LaunchId(1)));
    assert_eq!(kept.work.launch_of(pauses[1].at), Some(LaunchId(1)));
    assert_eq!(kept.work.launch_of(pauses[2].at), Some(LaunchId(2)));
}

// A round that began on one launch and came back on the next names both: its beginning the first and its return the
// second. This is what tells a cost kept by a program from the one before it. Fails where the return is read as the
// beginning's launch.
#[test]
fn a_round_begun_on_one_launch_and_returned_on_the_next_names_each() {
    let mut h = H::new();
    let (_, a) = h.add(new_item("a", &[], "short"));
    h.let_on(a);
    h.restart();
    h.returns(a, Came::asks(vec![tool("search")]));
    let kept = h.d().work(a).expect("the work is held");
    let (rounds, returned) = (&kept.work.records.rounds, &kept.work.records.returned);
    assert_eq!((rounds.len(), returned.len()), (1, 1));
    assert_eq!(kept.work.launch_of(rounds[0].at), Some(LaunchId(1)));
    assert_eq!(kept.work.launch_of(returned[0].at), Some(LaunchId(2)));
}

// How the launch ended is kept once, and a launch with no end is the one before the latest that ended without saying
// how. Fails where the end is not kept or the latest launch is read as ended.
#[test]
fn how_a_launch_ended_is_kept_and_a_launch_that_said_nothing_has_no_end() {
    let mut h = H::new();
    let now = h.now();
    h.dm()
        .end_launch(now, EndHow::Signal, "the program was sent TERM".to_string())
        .expect("the end is kept");
    h.restart();
    assert_eq!(
        rows(&h, "SELECT launch, how, why FROM launch_ends"),
        [["Integer(1)", "Text(\"Signal\")", "Text(\"the program was sent TERM\")"]]
            .map(|row| row.map(str::to_string).to_vec())
    );
    // The first launch ended saying how; the second, still running, has no row, and no launch follows it.
    assert_eq!(
        rows(
            &h,
            "SELECT n FROM launches WHERE n NOT IN (SELECT launch FROM launch_ends) AND n < (SELECT max(n) FROM launches)"
        ),
        Vec::<Vec<String>>::new()
    );
}

// An opening that fails after its launch was kept ends the launch as a fault, so that the launch is not read as one that
// ended without saying how. Fails where the failure leaves the launch without an end.
#[test]
fn an_opening_that_fails_after_its_launch_was_kept_ends_it_as_a_fault() {
    let h = H::new();
    let (store, calls) = Failing::new(h.db.open());
    calls.lock().expect("the calls are noted").plan = Plan::Fail {
        op: Some(Op::Items),
        n: 1,
        on: false,
    };
    let opened = Driver::open(
        Box::new(store),
        [flows(), vec![deliver()]].concat(),
        slots_of(SLOTS),
        None,
        driver::ToolWords::default(),
        Time(h.clock + 1000),
        Launch::new("test", "claude"),
    );
    assert_eq!(opened.err(), Some(Fault::Store(failure())));
    let ended = rows(&h, "SELECT launch, how FROM launch_ends");
    assert_eq!(
        ended,
        [["Integer(2)", "Text(\"Fault\")"]].map(|row| row.map(str::to_string).to_vec())
    );
    let why = rows(&h, "SELECT why FROM launch_ends");
    assert!(why[0][0].contains("could not open"), "{why:?}");
}

// An opening that fails before the driver is made, here as it keeps the slots it opens with, keeps no launch: the launch
// is kept once nothing that can fail stands between it and the driver that can end it. Fails where a launch is kept
// before a step of the opening that fails after it, which leaves a launch with no end, read as one that ended without
// saying how.
#[test]
fn an_opening_that_fails_before_the_driver_is_made_keeps_no_launch() {
    let h = H::new();
    let (store, calls) = Failing::new(h.db.open());
    calls.lock().expect("the calls are noted").plan = Plan::SlotsFail;
    let opened = Driver::open(
        Box::new(store),
        [flows(), vec![deliver()]].concat(),
        slots_of(SLOTS + 1),
        None,
        driver::ToolWords::default(),
        Time(h.clock + 1000),
        Launch::new("test", "claude"),
    );
    assert_eq!(opened.err(), Some(Fault::Store(failure())));
    assert_eq!(
        rows(&h, "SELECT n FROM launches"),
        [["Integer(1)"]].map(|row| row.map(str::to_string).to_vec()),
        "the launch of the first opening is the only one"
    );
    assert_eq!(rows(&h, "SELECT launch FROM launch_ends"), Vec::<Vec<String>>::new());
}
