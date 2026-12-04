//! A file made before a run's rest was named a halt is brought to this version with every row it held: what a run rests
//! at until it has its result is kept in `halted` and `halts` and numbered in the column `halt`, where `called`, `calls`
//! and `call` named it; the cause `Results` of a run's start stays as kept, its key `calls` read as `halts`; and the
//! count of the calls to the model a try made is `model_calls`. A tool's own tables keep `call`. How a work's halts are
//! kept and read back is held by the tests of the module `round_trip`.

use super::opening::{SCHEMA_1, all_migrations, done, migrate_before, shape};
use super::*;

/// The rows of a table as text, one for each row, the columns in the order asked for, in the order of `order`.
fn read(file: &Connection, columns: &str, table: &str, order: &str) -> Vec<String> {
    let mut query = file
        .prepare(&format!("SELECT {columns} FROM {table} ORDER BY {order}"))
        .expect("the rows are read");
    let width = query.column_count();
    let rows = query
        .query_map([], |row| {
            (0..width)
                .map(|i| row.get::<_, rusqlite::types::Value>(i).map(|v| format!("{v:?}")))
                .collect::<Result<Vec<_>, _>>()
                .map(|cells| cells.join(" "))
        })
        .expect("the rows are read");
    rows.collect::<Result<_, _>>().expect("the rows are read")
}

#[test]
fn a_file_made_before_a_halt_was_named_is_brought_here_with_every_row_it_held_and_the_calls_to_the_model_counted_as_model_calls()
 {
    let db = Db::new();
    {
        let file = Connection::open(&db.path).expect("the database opens");
        file.pragma_update(None, "foreign_keys", "OFF")
            .expect("the foreign keys are let be");
        file.execute_batch(SCHEMA_1).expect("the first schema is made");
        file.execute("INSERT INTO schema_version (version) VALUES (1)", [])
            .expect("its version is written");
        migrate_before(&file, "202612041500");
        assert_eq!(
            done(&db.path),
            super::opening::done_before("202612041500"),
            "the file is as it was before the migration"
        );
        file.execute("INSERT INTO items (number, title, added) VALUES (1, 'kept', 1)", [])
            .expect("an item is kept");
        file.execute(
            "INSERT INTO works (number, item, flow, added) VALUES (1, 1, 'engineer', 1)",
            [],
        )
        .expect("a work is kept");
        file.execute(
            "INSERT INTO started (work, at, run, cell, because) \
             VALUES (1, 2, 1, 'plan', '[{\"Results\":{\"calls\":[1,2]}}]')",
            [],
        )
        .expect("a run is kept");
        // A call of a tool, a run at its limit that the owner lets go on, and the engine's wait, each a place the run
        // rested at; the tool's call has its result and was held until the wait was over.
        for (at, call, who) in [(3, 1, None), (4, 2, Some("Owner")), (5, 3, None)] {
            file.execute(
                "INSERT INTO called (work, at, call, run, who) VALUES (1, ?1, ?2, 1, ?3)",
                rusqlite::params![at, call, who],
            )
            .expect("a call is kept");
        }
        for (call, what) in [(1, "tool"), (2, "limit"), (3, "wait")] {
            file.execute(
                "INSERT INTO calls (work, call, what) VALUES (1, ?1, ?2)",
                rusqlite::params![call, format!("\"{what}\"")],
            )
            .expect("what a call is is kept");
        }
        file.execute("INSERT INTO done (work, at, call) VALUES (1, 6, 1)", [])
            .expect("a result is noted");
        file.execute(
            "INSERT INTO held (work, at, call, wait, obstacle) VALUES (1, 7, 1, 3, 'limit')",
            [],
        )
        .expect("a hold is kept");
        file.execute("INSERT INTO results (work, call, result) VALUES (1, 1, 'ok')", [])
            .expect("a result is kept");
        file.execute(
            "INSERT INTO short_of_time (work, at, call, budget) VALUES (1, 8, 1, 30)",
            [],
        )
        .expect("a call short of time is kept");
        file.execute(
            "INSERT INTO measured (work, at, run, round, attempt, input_tokens, cache_read_tokens, cache_written_tokens, \
             thinking_tokens, turns, calls, first_read, first_context, added, given, before, received, crossed, priced) \
             VALUES (1, 9, 1, 1, 1, 1, 0, 0, NULL, 1, 4, NULL, NULL, 0, 0, '{}', 1, 0, 0)",
            [],
        )
        .expect("a try is kept");
    }
    db.open();
    assert_eq!(done(&db.path), all_migrations());
    let file = Connection::open(&db.path).expect("the database opens");
    // Every row is as it was, under the new names.
    assert_eq!(
        read(&file, "at, halt, run, who", "halted", "at"),
        [
            "Integer(3) Integer(1) Integer(1) Null",
            "Integer(4) Integer(2) Integer(1) Text(\"Owner\")",
            "Integer(5) Integer(3) Integer(1) Null"
        ]
    );
    assert_eq!(
        read(&file, "halt, what", "halts", "halt"),
        [
            "Integer(1) Text(\"\\\"tool\\\"\")",
            "Integer(2) Text(\"\\\"limit\\\"\")",
            "Integer(3) Text(\"\\\"wait\\\"\")"
        ]
    );
    assert_eq!(read(&file, "at, halt", "done", "at"), ["Integer(6) Integer(1)"]);
    assert_eq!(
        read(&file, "at, halt, wait, obstacle", "held", "at"),
        ["Integer(7) Integer(1) Integer(3) Text(\"limit\")"]
    );
    assert_eq!(
        read(&file, "halt, result", "results", "halt"),
        ["Integer(1) Text(\"ok\")"]
    );
    assert_eq!(read(&file, "model_calls", "measured", "at"), ["Integer(4)"]);
    // A cause that names the halts a run is given the results of stays as it was kept, with its key `calls`: no row is
    // changed, and the engine reads that key as `halts`.
    assert_eq!(
        read(&file, "because", "started", "at"),
        ["Text(\"[{\\\"Results\\\":{\\\"calls\\\":[1,2]}}]\")"]
    );
    // A tool's own table keeps its column, and its key now names the halt.
    assert_eq!(
        read(&file, "at, call, budget", "short_of_time", "at"),
        ["Integer(8) Integer(1) Integer(30)"]
    );
    assert_eq!(
        read(&file, "name", "sqlite_master", "name")
            .into_iter()
            .filter(|name| name == "Text(\"called\")" || name == "Text(\"calls\")")
            .count(),
        0,
        "no table keeps the old names"
    );
    let broken: Vec<String> = {
        let mut query = file.prepare("PRAGMA foreign_key_check").expect("the keys are checked");
        let rows = query
            .query_map([], |row| row.get::<_, String>(0))
            .expect("the keys are checked");
        rows.collect::<Result<_, _>>().expect("the keys are checked")
    };
    assert_eq!(broken, Vec::<String>::new(), "a key names a row that is not kept");
    // The migrated file holds the same tables as a new one.
    let new = Db::new();
    new.open();
    assert_eq!(
        shape(&db.path),
        shape(&new.path),
        "the migrated file has other tables than a new one"
    );
}
