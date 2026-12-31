use super::*;

const SCHEMA: &str = "-- The test store: a time is a count of milliseconds.

-- The things.
CREATE TABLE things (
    id INTEGER PRIMARY KEY,
    -- What it is called.
    name TEXT NOT NULL, -- Plain text.
    size INTEGER,
    -- Where it is kept. Hidden from agents.
    place TEXT
);

-- The secrets of the engine. Hidden from agents.
CREATE TABLE secrets (
    id INTEGER PRIMARY KEY,
    value TEXT NOT NULL,
    UNIQUE (value)
);
";

fn texts() -> BTreeMap<String, String> {
    [
        ("unreadable", "Not read."),
        ("error", "The query failed: {why}"),
        ("timeout", "Stopped after {ms} ms."),
        ("unavailable", "The store could not be read."),
        ("row_too_long", "A row is over {bytes} bytes."),
        ("too_big", "A value is over {bytes} bytes; read a stored one with part."),
        ("store", "{opening}\n{tables}"),
        ("store_table", "### {table}: {columns}"),
        ("description", "{comment}\n{columns}"),
        ("description_column", "- {column} {type}"),
        ("description_column_commented", "- {column} {type}: {comment}"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect()
}

fn tool(words: &str) -> Tool {
    let mut tool: Tool = toml::from_str(&format!(
        "words = {words:?}\nrequests = 1\n[request]\ntype = \"object\"\n"
    ))
    .unwrap();
    tool.texts = texts();
    tool
}

/// A store file with the test schema and `rows` things, open to queries with these limits.
struct Kept {
    dir: tempfile::TempDir,
    // The engine holds its store while agents query it.
    _db: Connection,
    file: PathBuf,
    querying: Querying,
}

fn kept(rows: usize, limits: Limits) -> Kept {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(store::FILE);
    let db = Connection::open(&file).unwrap();
    db.pragma_update(None, "journal_mode", "wal").unwrap();
    db.execute_batch(SCHEMA).unwrap();
    for n in 1..=rows {
        db.execute(
            "INSERT INTO things (name, size, place) VALUES (?1, ?2, '/home/somebody')",
            (format!("thing {n}"), n),
        )
        .unwrap();
    }
    db.execute("INSERT INTO secrets (value) VALUES ('hush')", []).unwrap();
    let querying = Querying::new(limits, Some(&tool("Words. {store}")), dir.path(), SCHEMA);
    Kept {
        dir,
        _db: db,
        file,
        querying,
    }
}

fn on() -> Limits {
    Limits::FIXED
}

fn ask(querying: &Querying, sql: &str) -> String {
    querying
        .answer(&json!({ "sql": sql }).to_string(), &Arc::new(Cancel::default()))
        .text
}

fn rows(answer: &str) -> Vec<Value> {
    let answer: Value = serde_json::from_str(answer).unwrap_or_else(|e| panic!("{e}: {answer}"));
    answer["rows"].as_array().unwrap_or_else(|| panic!("{answer}")).clone()
}

fn open_of(kept: &Kept) -> Open {
    Open {
        store: kept.file.clone(),
        limits: on(),
        hidden: vec!["secrets".to_string()],
        hidden_columns: vec![("things".to_string(), "place".to_string())],
        descriptions: Arc::new(descriptions(SCHEMA, &texts())),
        tables: Arc::new(tables(SCHEMA)),
        shadow: Arc::default(),
    }
}

/// What the description of the test schema's one table says, as `texts()` lays it out.
const THINGS: &str = "The things.\n- id INTEGER\n- name TEXT: What it is called. Plain text.\n- size INTEGER";

/// What the store's files hold, the log of its writes with the file.
fn bytes_of(kept: &Kept) -> (Vec<u8>, Vec<u8>) {
    let log = kept.file.with_file_name(format!("{}-wal", store::FILE));
    (
        std::fs::read(&kept.file).unwrap(),
        std::fs::read(log).unwrap_or_default(),
    )
}

/// Every write there is, each of which must fail.
fn writes(kept: &Kept) -> Vec<String> {
    let elsewhere = kept.dir.path().join("an-agent-made-this.sqlite");
    let mut writes: Vec<String> = [
        "INSERT INTO things (name) VALUES ('x')",
        "UPDATE things SET name = 'x'",
        "DELETE FROM things",
        "REPLACE INTO things (id, name) VALUES (1, 'x')",
        "CREATE TABLE more (a)",
        "CREATE TEMP TABLE more (a)",
        "CREATE INDEX at_name ON things (name)",
        "CREATE VIEW v AS SELECT 1",
        "DROP TABLE things",
        "INSERT INTO table_descriptions (name, description) VALUES ('x', 'y')",
        "UPDATE table_descriptions SET description = 'x'",
        "DELETE FROM table_descriptions",
        "DROP TABLE table_descriptions",
        "REPLACE INTO table_descriptions (name, description) VALUES ('things', 'x')",
        "UPDATE table_descriptions SET description = 'x' RETURNING name",
        "DELETE FROM table_descriptions RETURNING name",
        "WITH gone AS (SELECT 1) DELETE FROM table_descriptions",
        "ALTER TABLE table_descriptions RENAME TO more",
        "ALTER TABLE table_descriptions ADD COLUMN more TEXT",
        "CREATE INDEX at_description ON table_descriptions (description)",
        "CREATE TRIGGER at_insert AFTER INSERT ON table_descriptions BEGIN SELECT 1; END",
        "ALTER TABLE things ADD COLUMN more TEXT",
        "ALTER TABLE things RENAME TO other",
        "WITH gone AS (SELECT 1) DELETE FROM things",
        "PRAGMA user_version = 5",
        "PRAGMA writable_schema = 1",
        "PRAGMA query_only = 0",
        "PRAGMA journal_mode = delete",
        "VACUUM",
        "REINDEX",
        "ANALYZE",
        "BEGIN",
        "SAVEPOINT a",
        "COMMIT",
        "DETACH DATABASE main",
    ]
    .map(str::to_string)
    .to_vec();
    writes.push(format!("ATTACH DATABASE '{}' AS other", elsewhere.display()));
    writes.push(format!("VACUUM INTO '{}'", elsewhere.display()));
    writes
}

#[test]
fn a_query_gives_its_rows_as_objects() {
    let kept = kept(3, on());
    let answer = ask(
        &kept.querying,
        "SELECT id, name, size FROM things WHERE id > 1 ORDER BY id",
    );
    assert_eq!(
        rows(&answer),
        [
            json!({"id": 2, "name": "thing 2", "size": 2}),
            json!({"id": 3, "name": "thing 3", "size": 3})
        ]
    );
    assert!(!answer.contains("cut"), "{answer}");
}

#[test]
fn a_write_of_every_kind_is_refused_by_the_connection_and_changes_nothing_in_the_file_or_its_log() {
    let kept = kept(2, on());
    let before = bytes_of(&kept);
    assert!(
        !before.1.is_empty(),
        "the store's writes are in its log, which is what a write would grow"
    );
    let open = open_of(&kept);
    for sql in writes(&kept) {
        let answer = ask(&kept.querying, &sql);
        assert!(answer.starts_with("The query failed: "), "{sql}: {answer}");
    }
    assert_eq!(bytes_of(&kept), before, "the file and its log are as they were");
    assert!(!kept.dir.path().join("an-agent-made-this.sqlite").exists());
    assert_eq!(
        rows(&ask(&kept.querying, "SELECT count(*) AS n FROM things")),
        [json!({"n": 2})]
    );
    // The connection the query runs on is `connect`'s: its own refusals, with the authorizer's, are those above; the
    // refusals that are SQLite's own, with no authorizer, are these.
    let bare = open_read_only(&open).unwrap();
    // The table of descriptions is on this connection and on the query's, so that its refusals below are of a write,
    // not of a table that is not there.
    let described = |conn: &Connection| {
        conn.query_row("SELECT count(*) FROM table_descriptions", [], |r| r.get::<_, i64>(0))
            .unwrap()
    };
    assert_eq!(described(&bare), 1);
    let said_of_things = |conn: &Connection| {
        conn.query_row(
            "SELECT group_concat(description, '|') FROM table_descriptions",
            [],
            |r| r.get::<_, String>(0),
        )
        .unwrap()
    };
    let words_before = said_of_things(&bare);
    for sql in [
        "INSERT INTO things (name) VALUES ('x')",
        "UPDATE things SET name = 'x'",
        "DELETE FROM things",
        "CREATE TABLE more (a)",
        "DROP TABLE things",
        "INSERT INTO table_descriptions (name, description) VALUES ('x', 'y')",
        "UPDATE table_descriptions SET description = 'x'",
        "DELETE FROM table_descriptions",
        "DROP TABLE table_descriptions",
        "REPLACE INTO table_descriptions (name, description) VALUES ('things', 'x')",
        "ALTER TABLE table_descriptions ADD COLUMN more TEXT",
        "CREATE INDEX at_description ON table_descriptions (description)",
    ] {
        let said = bare.execute(sql, []).unwrap_err().to_string();
        assert!(said.contains("readonly"), "{sql}: {said}");
    }
    assert_eq!(described(&bare), 1);
    assert_eq!(
        said_of_things(&bare),
        words_before,
        "no refused write changed what a row says"
    );
    let used = connect(&open, &Arc::new(Cancel::default()), &Default::default()).unwrap();
    assert_eq!(described(&used), 1);
    for sql in writes(&kept) {
        assert!(used.execute_batch(&sql).is_err(), "{sql}");
    }
    assert_eq!(described(&used), 1);
    assert_eq!(
        said_of_things(&used),
        words_before,
        "no refused write changed what a row says"
    );
}

#[test]
fn only_one_statement_is_run() {
    let kept = kept(1, on());
    let answer = ask(&kept.querying, "SELECT 1; DELETE FROM things");
    assert!(answer.starts_with("The query failed: "), "{answer}");
    assert_eq!(
        rows(&ask(&kept.querying, "SELECT count(*) AS n FROM things")),
        [json!({"n": 1})]
    );
}

#[test]
fn a_table_or_a_column_hidden_from_agents_is_not_read_and_nor_is_the_schema() {
    let kept = kept(1, on());
    for sql in [
        "SELECT * FROM secrets",
        "SELECT name FROM sqlite_master",
        "SELECT * FROM things WHERE id IN (SELECT id FROM secrets)",
        "SELECT place FROM things",
        "SELECT * FROM things",
        "SELECT t.place FROM things t",
        "SELECT id FROM things WHERE place LIKE '/home%'",
        "SELECT x.place FROM (SELECT place FROM things) x",
    ] {
        let answer = ask(&kept.querying, sql);
        assert!(answer.starts_with("The query failed: "), "{sql}: {answer}");
        assert!(!answer.contains("hush") && !answer.contains("/home"), "{answer}");
    }
    assert_eq!(
        rows(&ask(&kept.querying, "SELECT id, name FROM things")),
        [json!({"id": 1, "name": "thing 1"})]
    );
}

#[test]
fn rows_past_the_row_limit_are_not_kept_and_the_query_for_the_rest_is_given() {
    let kept = kept(5, Limits { max_rows: 2, ..on() });
    let answer = ask(&kept.querying, "SELECT id FROM things ORDER BY id;");
    assert_eq!(rows(&answer), [json!({"id": 1}), json!({"id": 2})]);
    let cut: Value = serde_json::from_str(&answer).unwrap();
    assert_eq!(cut["cut"]["count"], 2);
    let rest = ask(&kept.querying, cut["cut"]["rest"].as_str().unwrap());
    assert_eq!(rows(&rest), [json!({"id": 3}), json!({"id": 4})]);
}

#[test]
fn the_rest_of_a_query_keys_its_rows_as_the_query_did_and_is_not_undone_by_what_follows_it() {
    let kept = kept(4, Limits { max_rows: 2, ..on() });
    let sql = "SELECT a.id, b.id, c.id FROM things a, things b, things c WHERE b.id = 1 AND c.id = 2 ORDER BY a.id";
    let answer = ask(&kept.querying, sql);
    assert_eq!(rows(&answer)[0], json!({"id": 1, "id:1": 1, "id:2": 2}));
    let cut: Value = serde_json::from_str(&answer).unwrap();
    let rest = ask(&kept.querying, cut["cut"]["rest"].as_str().unwrap());
    assert_eq!(rows(&rest)[0], json!({"id": 3, "id:1": 1, "id:2": 2}));
    for ending in [
        ";",
        " ;",
        "; -- a comment",
        ";\n/* and another */ ;",
        " -- a comment",
        "\n",
    ] {
        let sql = format!("SELECT id, 'a;--b' AS text FROM things ORDER BY id{ending}");
        let rest = rest_of(&kept.querying, &sql);
        assert_eq!(rows(&rest)[0], json!({"id": 3, "text": "a;--b"}), "{ending:?}");
    }
}

/// The result of the query for the rest of this one, from its third row.
fn rest_of(querying: &Querying, sql: &str) -> String {
    ask(querying, &rest(sql, 2))
}

#[test]
fn the_end_of_a_statement_is_found_past_its_comments_and_semicolons() {
    assert_eq!(statement("  SELECT 1 ; -- c\n"), "SELECT 1");
    assert_eq!(statement("SELECT '--;' ;;"), "SELECT '--;'");
    assert_eq!(statement("SELECT 1 /* ; */"), "SELECT 1");
    assert_eq!(statement("SELECT \"a\"\"b\", [x]; "), "SELECT \"a\"\"b\", [x]");
    assert_eq!(statement("SELECT é; -- é"), "SELECT é");
    assert_eq!(statement("SELECT 'open"), "SELECT 'open");
}

#[test]
fn rows_past_the_byte_limit_are_not_kept() {
    let kept = kept(50, Limits { max_bytes: 200, ..on() });
    let answer = ask(&kept.querying, "SELECT name FROM things ORDER BY id");
    let kept_rows = rows(&answer).len();
    assert!((1..50).contains(&kept_rows), "{kept_rows}");
    let cut: Value = serde_json::from_str(&answer).unwrap();
    assert_eq!(cut["cut"]["count"], kept_rows);
}

#[test]
fn a_row_over_the_byte_limit_is_refused_even_the_first_and_even_of_many_columns() {
    let kept = kept(
        1,
        Limits {
            max_bytes: 1000,
            ..on()
        },
    );
    let wide = "SELECT hex(zeroblob(300)) a, hex(zeroblob(300)) b, hex(zeroblob(300)) c";
    assert_eq!(ask(&kept.querying, wide), "A row is over 1000 bytes.");
    let many = format!("SELECT {}", vec!["hex(zeroblob(300))"; 400].join(", "));
    assert_eq!(ask(&kept.querying, &many), "A row is over 1000 bytes.");
    let long = ask(&kept.querying, "SELECT hex(zeroblob(600)) a");
    assert_eq!(long, "A row is over 1000 bytes.");
    assert_eq!(rows(&ask(&kept.querying, "SELECT hex(zeroblob(100)) a")).len(), 1);
}

/// A text of 150,000 characters, 200,000 bytes, of which every third is two bytes long.
fn long_text() -> String {
    "ab\u{e9}".repeat(50_000)
}

/// The store of `kept` with the things `names`, the first being thing 1.
fn named(names: &[&str]) -> Kept {
    let kept = kept(0, on());
    let db = Connection::open(&kept.file).unwrap();
    for name in names {
        db.execute("INSERT INTO things (name) VALUES (?1)", [name]).unwrap();
    }
    kept
}

// A stored value over the bound fails the query that reads it, whatever way it is read, and with it the rows beside it,
// and the answer says to read it in parts. `part` reads it in parts of any length the bound allows: the parts are the
// characters `substr` counts, the end is a part shorter than asked and then an empty one, and a row that is not there is
// null. Fails where a long value is refused to `part` too, where the parts do not join into the value, or where a row's
// value is cut in the middle of a character.
#[test]
fn a_stored_value_over_the_bound_fails_the_query_and_is_read_in_parts_by_part() {
    let long = long_text();
    let kept = named(&[long.as_str(), "short"]);
    for sql in [
        "SELECT name FROM things WHERE id = 1",
        "SELECT name FROM things",
        "SELECT substr(name, 1, 1) AS s FROM things WHERE id = 1",
        "SELECT length(name) AS n FROM things",
    ] {
        assert_eq!(ask(&kept.querying, sql), TOO_BIG, "{sql}");
    }
    let both = ask(
        &kept.querying,
        "SELECT id, part('things', 'name', id, 1, 5) AS p FROM things ORDER BY id",
    );
    assert_eq!(
        rows(&both),
        [json!({"id": 1, "p": "ab\u{e9}ab"}), json!({"id": 2, "p": "short"})]
    );
    let mut joined = String::new();
    let mut from = 1;
    loop {
        let sql = format!("SELECT part('things', 'name', 1, {from}, 20000) AS p");
        let part = rows(&ask(&kept.querying, &sql))[0]["p"].as_str().unwrap().to_string();
        if part.is_empty() {
            break;
        }
        assert!(part.chars().count() <= 20_000);
        from += part.chars().count();
        joined.push_str(&part);
    }
    assert_eq!(joined, long);
    assert_eq!(from, 150_001);
    let one = |sql: &str| rows(&ask(&kept.querying, sql))[0]["p"].clone();
    assert_eq!(one("SELECT part('things', 'name', 1, 3, 1) AS p"), json!("\u{e9}"));
    assert_eq!(one("SELECT part('things', 'name', 1, 150001, 5) AS p"), json!(""));
    assert_eq!(one("SELECT part('things', 'name', 99, 1, 5) AS p"), Value::Null);
}

// A part is a value like any other and is held to the bound, so that a call asking for more characters than fit is
// answered as a value over the bound. Fails where `part` gives a value longer than the bound.
#[test]
fn a_part_longer_than_the_bound_is_answered_as_a_value_over_it() {
    let kept = named(&[long_text().as_str()]);
    let answer = ask(&kept.querying, "SELECT part('things', 'name', 1, 1, 100000) AS p");
    assert_eq!(answer, TOO_BIG);
    assert_eq!(
        rows(&ask(
            &kept.querying,
            "SELECT length(part('things', 'name', 1, 1, 40000)) AS n"
        )),
        [json!({"n": 40000})]
    );
}

// `part` gives what a query may read and no more: a hidden table or column, one it is not told exactly, and a value that
// is not a name are refused, and nothing of what they hold is in the answer. Fails where `part` reads a column the
// schema hides, or any name the schema does not have.
#[test]
fn part_reads_only_the_columns_agents_may_read() {
    let kept = named(&["thing"]);
    assert_eq!(
        rows(&ask(&kept.querying, "SELECT part('things', 'name', 1, 1, 5) AS p")),
        [json!({"p": "thing"})]
    );
    for sql in [
        "SELECT part('secrets', 'value', 1, 1, 5)",
        "SELECT part('things', 'place', 1, 1, 5)",
        "SELECT part('THINGS', 'name', 1, 1, 5)",
        "SELECT part('things', 'NAME', 1, 1, 5)",
        "SELECT part('nothing', 'name', 1, 1, 5)",
        "SELECT part('things', 'nothing', 1, 1, 5)",
        "SELECT part('things', 'name\" FROM secrets --', 1, 1, 5)",
        "SELECT part('sqlite_master', 'sql', 1, 1, 5)",
        "SELECT part('table_descriptions', 'description', 1, 1, 5)",
    ] {
        let answer = ask(&kept.querying, sql);
        assert!(answer.contains("is no column that can be read"), "{sql}: {answer}");
        assert!(!answer.contains("hush") && !answer.contains("/home"), "{answer}");
    }
    for sql in [
        "SELECT part(NULL, 'name', 1, 1, 5)",
        "SELECT part('things', 'name', 'one', 1, 5)",
    ] {
        let answer = ask(&kept.querying, sql);
        assert!(answer.starts_with("The query failed: "), "{sql}: {answer}");
        assert!(!answer.contains("no such function"), "{sql}: {answer}");
    }
}

// The query's own time holds `part` too: a call made after the query's time has run out is refused, and the agent is
// given the words of a stop, not the library's. A call made after the query was told to stop is refused as well.
// Fails where `part` goes on reading after the time or the stop.
#[test]
fn a_part_asked_for_after_the_querys_time_or_stop_is_refused_and_the_query_is_answered_as_stopped() {
    let kept = named(&[long_text().as_str()]);
    let late = Limits {
        timeout: Duration::ZERO,
        ..on()
    };
    let querying = Querying::new(late, Some(&tool("Words.")), kept.dir.path(), SCHEMA);
    assert_eq!(
        ask(&querying, "SELECT part('things', 'name', 1, 1, 5) AS p"),
        "Stopped after 0 ms."
    );
    let cancel = Arc::new(Cancel::default());
    let conn = connect(&open_of(&kept), &cancel, &Default::default()).unwrap();
    let part =
        |conn: &Connection| conn.query_row("SELECT part('things', 'name', 1, 1, 5)", [], |r| r.get::<_, String>(0));
    assert_eq!(part(&conn).unwrap(), "ab\u{e9}ab");
    assert!(!cancel.part_stopped());
    // Told without the interrupt, which would stop the query before it reaches `part`.
    cancel.told.store(true, Ordering::SeqCst);
    assert!(part(&conn).is_err());
    assert!(cancel.part_stopped());
}

// The case the tool is for, on the real store and the tool's own file: a version of a block whose content is over the
// bound is read in parts by the row's id, the words say how, and a query that selects the content is answered with the
// file's own words. Fails where the real schema's `contents` is not readable by `part`, or the words of the file do not
// name it.
#[test]
fn a_block_version_over_the_bound_is_read_by_its_row_id_on_the_real_store_with_the_tools_own_words() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(store::FILE);
    let _store = store::Store::open(&file).unwrap();
    let content = long_text();
    let db = Connection::open(&file).unwrap();
    // The version stands alone: the work it names is not made, which the store's foreign keys would refuse.
    db.pragma_update(None, "foreign_keys", false).unwrap();
    db.execute(
        "INSERT INTO contents (work, block, version, content) VALUES (352, 'conclusion', 1, ?1)",
        [&content],
    )
    .unwrap();
    let real = real_tool();
    let querying = Querying::new(on(), Some(&real), dir.path(), store::SCHEMA);
    assert!(querying.words().contains("part(table, column, rowid, from, length)"));
    let said = ask(&querying, "SELECT content FROM contents WHERE block = 'conclusion'");
    assert!(said.contains("65536") && said.contains("part("), "{said}");
    let sql = "SELECT part('contents', 'content', rowid, 100001, 50) AS p FROM contents WHERE block = 'conclusion'";
    let given = rows(&ask(&querying, sql));
    let chars: Vec<char> = content.chars().collect();
    assert_eq!(
        given,
        [json!({"p": chars[100_000..100_050].iter().collect::<String>()})]
    );
}

// The case of an observation a run kept, on the real store: its text is read by a query from its own row, and what came
// back of its round, which holds the text too, is not read. Fails where the real schema keeps no text in the row of such
// an observation, or opens the return to agents.
#[test]
fn the_text_of_an_observation_a_run_kept_is_read_from_its_row_and_the_return_it_came_in_is_not() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(store::FILE);
    let _store = store::Store::open(&file).unwrap();
    let db = Connection::open(&file).unwrap();
    // The round stands alone: the run it names is not made, which the store's foreign keys would refuse.
    db.pragma_update(None, "foreign_keys", false).unwrap();
    db.execute(
        "INSERT INTO back (work, run, round, back) VALUES (1240, 7, 1, ?1)",
        [r#"{"Returned":{"said":{"observations":["First.","What the observation says."]}}}"#],
    )
    .unwrap();
    db.execute(
        "INSERT INTO observations (number, work, run, round, n, text) VALUES (4302, 1240, 7, 1, 2, 'What the observation says.')",
        [],
    )
    .unwrap();
    let real = real_tool();
    let querying = Querying::new(on(), Some(&real), dir.path(), store::SCHEMA);
    assert_eq!(
        rows(&ask(
            &querying,
            "SELECT text, title FROM observations WHERE number = 4302"
        )),
        [json!({"text": "What the observation says.", "title": null})]
    );
    let said = ask(&querying, "SELECT back FROM back");
    assert!(
        said.starts_with("The query failed: ") && !said.contains("First."),
        "{said}"
    );
}

// A question another item settled is found by a word of it, with what was answered and who answered, though the work
// also holds a question the engine asked whose text is over the bound on a value; an answered question asked anew and
// still open is marked, and one whose later version was withdrawn is not. Fails where the real schema has no view of the
// answered questions, gives a superseded answer, reads the engine's question and so fails the query, or marks wrongly.
#[test]
fn an_answered_question_is_found_by_a_word_of_it_beside_a_text_over_the_bound() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(store::FILE);
    let _store = store::Store::open(&file).unwrap();
    let db = Connection::open(&file).unwrap();
    // Only the rows the view reads are made, which the store's foreign keys would refuse.
    db.pragma_update(None, "foreign_keys", false).unwrap();
    db.execute_batch(
        "INSERT INTO items (number, title, added, project) VALUES (1800, 'Delete what is redundant', 0, 'one');
         INSERT INTO works (number, item, flow, added) VALUES (1800, 1800, 'engineer', 0);
         INSERT INTO questions (work, at, name, cell, run, engine, waits, withdrawn) VALUES
             (1800, 10, 'add_else', 'Q1', 1, 0, 0, 0), (1800, 20, 'protected_files', 'I1', 2, 1, 0, 0),
             (1800, 60, 'reopened', 'Q1', 3, 0, 0, 0), (1800, 70, 'withdrawn_later', 'Q1', 3, 0, 0, 0);
         INSERT INTO answers (work, at, question, version, option) VALUES
             (1800, 30, 'add_else', 10, 2), (1800, 40, 'add_else', 10, 1), (1800, 50, 'protected_files', 20, 1),
             (1800, 80, 'reopened', 60, 1), (1800, 90, 'withdrawn_later', 70, 1);
         INSERT INTO questions (work, at, name, cell, run, engine, waits, withdrawn) VALUES
             (1800, 100, 'reopened', 'Q1', 4, 0, 0, 0), (1800, 110, 'withdrawn_later', 'Q1', 4, 0, 0, 0),
             (1800, 120, 'withdrawn_later', 'Q1', 5, 0, 0, 1);
         INSERT INTO acted (work, place, by) VALUES (1800, 40, '{\"Session\":\"overseer\"}');
         INSERT INTO contents (work, block, version, content) VALUES
             (1800, 'q1_questions', 11, 'May the command add an else?'),
             (1800, 'q1_questions', 31, 'Add it.'),
             (1800, 'q1_questions', 41, 'Only delete.'),
             (1800, 'i1_questions', 51, 'Let it merge.'),
             (1800, 'q1_questions', 61, 'Another else, asked first?'),
             (1800, 'q1_questions', 71, 'A third else?'),
             (1800, 'q1_questions', 81, 'Yes.'),
             (1800, 'q1_questions', 91, 'No.');",
    )
    .unwrap();
    db.execute(
        "INSERT INTO contents (work, block, version, content) VALUES (1800, 'i1_questions', 21, ?1)",
        [format!("else {}", long_text())],
    )
    .unwrap();
    let real = real_tool();
    let querying = Querying::new(on(), Some(&real), dir.path(), store::SCHEMA);
    let sql = "SELECT project, item, question, answered_by, asked, answered, asked_again FROM answered_questions \
               WHERE asked LIKE '%else%' ORDER BY question";
    let row = |question: &str, by: Value, asked: &str, answered: &str, asked_again: u8| {
        json!({
            "project": "one",
            "item": 1800,
            "question": question,
            "answered_by": by,
            "asked": asked,
            "answered": answered,
            "asked_again": asked_again,
        })
    };
    assert_eq!(
        rows(&ask(&querying, sql)),
        [
            row(
                "add_else",
                json!("{\"Session\":\"overseer\"}"),
                "May the command add an else?",
                "Only delete.",
                0
            ),
            row("reopened", Value::Null, "Another else, asked first?", "Yes.", 1),
            row("withdrawn_later", Value::Null, "A third else?", "No.", 0),
        ]
    );
}

#[test]
fn a_query_that_runs_too_long_is_stopped() {
    let kept = kept(
        1,
        Limits {
            timeout: Duration::from_millis(50),
            ..on()
        },
    );
    let began = Instant::now();
    let answer = ask(
        &kept.querying,
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n) SELECT count(*) FROM n",
    );
    assert_eq!(answer, "Stopped after 50 ms.");
    assert!(began.elapsed() < Duration::from_secs(10));
}

/// What a query is answered with where a value, read or made, is over the bound, as `texts()` has it.
const TOO_BIG: &str = "A value is over 65536 bytes; read a stored one with part.";

#[test]
fn one_call_over_long_values_costs_what_the_value_limit_allows_however_the_values_are_made() {
    let kept = kept(
        1,
        Limits {
            timeout: Duration::from_millis(50),
            ..on()
        },
    );
    // The progress handler runs between instructions: this is one, over two strings of a megabyte.
    let began = Instant::now();
    let made = "SELECT instr(hex(zeroblob(500000)), substr(hex(zeroblob(500000)), 1, 200000) || '1')";
    let answer = ask(&kept.querying, made);
    assert_eq!(answer, TOO_BIG, "{answer}");
    for builder in [
        "SELECT zeroblob(1000000)",
        "SELECT randomblob(1000000)",
        "SELECT printf('%1000000d', 1)",
        "SELECT hex(zeroblob(40000))",
        "SELECT replace(hex(zeroblob(30000)), '0', hex(zeroblob(30000)))",
    ] {
        assert_eq!(ask(&kept.querying, builder), TOO_BIG, "{builder}");
    }
    assert!(began.elapsed() < Duration::from_secs(2), "{:?}", began.elapsed());
    // One that fits the limit is as costly as the limit allows, and no more.
    let began = Instant::now();
    let fits = "SELECT instr(hex(zeroblob(30000)), substr(hex(zeroblob(30000)), 1, 20000) || '1') AS at";
    let answer = ask(&kept.querying, fits);
    assert!(
        answer.starts_with("{\"rows\"") || answer.starts_with("Stopped"),
        "{answer}"
    );
    assert!(began.elapsed() < Duration::from_secs(10), "{:?}", began.elapsed());
}

#[test]
fn a_query_told_to_stop_is_stopped_where_it_runs() {
    let kept = kept(
        1,
        Limits {
            timeout: Duration::from_millis(60_000),
            ..on()
        },
    );
    let cancel = Arc::new(Cancel::default());
    let told = cancel.clone();
    let began = Instant::now();
    // The stop is told once the query runs on its connection, which it gives the stop as it begins.
    let stopper = std::thread::spawn(move || {
        let began = Instant::now();
        while told.handle.lock().expect("the handle is read").is_none() {
            assert!(began.elapsed() < Duration::from_secs(10), "the query never ran");
            std::thread::sleep(Duration::from_millis(1));
        }
        told.tell();
    });
    let answer = kept
        .querying
        .answer(
            &json!({"sql": "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n) SELECT count(*) FROM n"})
                .to_string(),
            &cancel,
        )
        .text;
    stopper.join().unwrap();
    assert!(answer.starts_with("Stopped after "), "{answer}");
    assert!(began.elapsed() < Duration::from_secs(10), "{:?}", began.elapsed());
    // Told before it runs, it stops at once.
    let before = Arc::new(Cancel::default());
    before.tell();
    let began = Instant::now();
    let answer = kept
        .querying
        .answer(
            &json!({"sql": "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n) SELECT count(*) FROM n"})
                .to_string(),
            &before,
        )
        .text;
    assert!(answer.starts_with("Stopped after "), "{answer}");
    assert!(began.elapsed() < Duration::from_secs(10));
}

#[test]
fn a_failure_that_is_not_the_querys_is_told_in_the_files_words_never_the_librarys() {
    let dir = tempfile::tempdir().unwrap();
    // No store file is there to open.
    let querying = Querying::new(on(), Some(&tool("Words.")), dir.path(), SCHEMA);
    let said = ask(&querying, "SELECT 1");
    assert_eq!(said, "The store could not be read.");
    assert!(!said.contains(&dir.path().display().to_string()));
    // A file that is no database.
    std::fs::write(dir.path().join(store::FILE), vec![7u8; 4096]).unwrap();
    assert_eq!(
        ask(&querying, "SELECT count(*) FROM things"),
        "The store could not be read."
    );
}

#[test]
fn a_result_too_long_to_give_is_kept_whole_and_given_cut_with_its_size_and_the_query_for_the_rest() {
    let kept = kept(40, on());
    let sql = "SELECT id, name FROM things ORDER BY id";
    let whole = ask(&kept.querying, sql);
    assert_eq!(rows(&whole).len(), 40, "the whole is what the engine keeps");
    let input = json!({ "sql": sql }).to_string();
    let given = Querying::cut(&whole, &input, 300, "/t/1.txt");
    let cut: Value = serde_json::from_str(&given).unwrap();
    let first = rows(&given);
    assert!(first.len() < 40 && !first.is_empty(), "{}", first.len());
    assert!(given.len() < whole.len());
    assert_eq!(cut["cut"]["bytes"], whole.len());
    assert_eq!(cut["cut"]["count"], first.len());
    assert_eq!(cut["cut"]["file"], "/t/1.txt");
    let rest = rows(&ask(&kept.querying, cut["cut"]["rest"].as_str().unwrap()));
    assert_eq!(rest.len(), 40 - first.len());
    assert_eq!(rest[0]["id"], first.len() + 1);
    // One short enough is given whole, and what is no rows as it is.
    assert_eq!(Querying::cut(&whole, &input, whole.len(), "/t/1.txt"), whole);
    let said = kept.querying.unavailable().text;
    assert_eq!(Querying::cut(&said, &input, 3, "/t/1.txt"), said);
}

#[test]
fn a_first_row_longer_than_what_a_message_gives_is_given_shortened_and_the_rest_makes_progress() {
    let kept = kept(3, on());
    let sql = "SELECT id, hex(zeroblob(10000)) AS text FROM things ORDER BY id".to_string();
    let whole = ask(&kept.querying, &sql);
    assert!(whole.len() > 60_000);
    let input = json!({ "sql": sql }).to_string();
    let given = Querying::cut(&whole, &input, 1000, "/t/1.txt");
    let cut: Value = serde_json::from_str(&given).unwrap();
    assert!(given.len() < 2500, "{}", given.len());
    assert_eq!(rows(&given).len(), 1);
    assert_eq!(rows(&given)[0]["id"], 1);
    assert!(rows(&given)[0]["text"].as_str().unwrap().len() < 1000);
    assert_eq!(
        (&cut["cut"]["trimmed"], &cut["cut"]["count"]),
        (&json!(true), &json!(1))
    );
    assert_eq!(cut["cut"]["bytes"], whole.len());
    // The rest is from the row after, which is the next to be given: each cut moves on.
    let rest = ask(&kept.querying, cut["cut"]["rest"].as_str().unwrap());
    assert_eq!(rows(&rest)[0]["id"], 2);
    let next = Querying::cut(
        &rest,
        &json!({ "sql": cut["cut"]["rest"] }).to_string(),
        1000,
        "/t/2.txt",
    );
    let next: Value = serde_json::from_str(&next).unwrap();
    assert!(next["cut"]["rest"].as_str().unwrap().ends_with("OFFSET 1"));
}

#[test]
fn a_request_that_is_not_a_query_is_said_so() {
    let kept = kept(1, on());
    for input in ["{}", "[]", "{\"sql\": 3}", "not json"] {
        let said = kept.querying.answer(input, &Arc::new(Cancel::default())).text;
        assert_eq!(said, "Not read.", "{input}");
    }
}

#[test]
fn the_store_is_listed_with_the_schemas_opening_and_each_tables_columns_and_nothing_hidden() {
    let listed = listed(SCHEMA, &texts(), &[]);
    assert_eq!(
        listed,
        "The test store: a time is a count of milliseconds.\n### things: id, name, size"
    );
    for left_out in [
        "secrets",
        "hush",
        "place",
        "The things.",
        "What it is called",
        "INTEGER",
    ] {
        assert!(!listed.contains(left_out), "{left_out}: {listed}");
    }
    let kept = kept(0, on());
    assert_eq!(kept.querying.store(), listed);
    assert_eq!(kept.querying.words(), format!("Words. {listed}"));
}

#[test]
fn the_tables_the_file_lists_are_the_ones_the_words_name_and_one_hidden_is_never_named() {
    let more = format!("{SCHEMA}\n-- Rarely read.\nCREATE TABLE rare (\n    id INTEGER\n);\n");
    let lists = ["things".to_string(), "secrets".to_string()];
    let named = listed(&more, &texts(), &lists);
    assert_eq!(named, listed(SCHEMA, &texts(), &[]));
    assert!(listed(&more, &texts(), &[]).contains("### rare: id"));
    // A query still finds the table that is not named.
    let mut listing = tool("Words. {store}");
    listing.lists = lists.to_vec();
    let kept = kept(0, on());
    let querying = Querying::new(on(), Some(&listing), kept.dir.path(), &more);
    assert_eq!(querying.store(), named);
    let found = ask(&querying, "SELECT name FROM table_descriptions WHERE name = 'rare'");
    assert_eq!(rows(&found), [json!({"name": "rare"})]);
}

#[test]
fn a_query_reads_a_tables_description_from_table_descriptions_and_one_hidden_has_none() {
    let kept = kept(1, on());
    let answer = ask(
        &kept.querying,
        "SELECT name, description FROM table_descriptions ORDER BY name",
    );
    assert_eq!(rows(&answer), [json!({"name": "things", "description": THINGS})]);
    for left_out in ["secrets", "place", "hush", "/home"] {
        assert!(!answer.contains(left_out), "{left_out}: {answer}");
    }
    // A table is found by a word of its description.
    let found = ask(
        &kept.querying,
        "SELECT name FROM table_descriptions WHERE description LIKE '%called%'",
    );
    assert_eq!(rows(&found), [json!({"name": "things"})]);
    // The schema of the connection stays closed to a query, the descriptions' table with it.
    let said = ask(&kept.querying, "SELECT name FROM sqlite_temp_master");
    assert!(said.starts_with("The query failed: "), "{said}");
}

#[test]
fn a_tables_comment_changed_leaves_the_prompt_as_it_was_and_changes_its_description() {
    let kept = kept(0, on());
    let changed = SCHEMA
        .replace("The things.", "What there is.")
        .replace("Plain text.", "Its words.");
    assert_eq!(listed(&changed, &texts(), &[]), listed(SCHEMA, &texts(), &[]));
    let other = Querying::new(on(), Some(&tool("Words. {store}")), kept.dir.path(), &changed);
    assert_eq!(other.store(), kept.querying.store());
    assert_eq!(other.words(), kept.querying.words());
    let description = |querying: &Querying| {
        rows(&ask(
            querying,
            "SELECT description FROM table_descriptions WHERE name = 'things'",
        ))
    };
    assert_eq!(description(&kept.querying), [json!({"description": THINGS})]);
    assert_eq!(
        description(&other),
        [json!({
            "description": "What there is.\n- id INTEGER\n- name TEXT: What it is called. Its words.\n- size INTEGER"
        })]
    );
}

#[test]
fn the_opening_is_the_lines_before_a_blank_line_and_never_the_first_tables_comment() {
    assert_eq!(opening(SCHEMA), "The test store: a time is a count of milliseconds.");
    assert_eq!(opening("-- A\n--\n-- B\n\nCREATE TABLE a (x)"), "A B");
    // A comment directly above the first table is that table's.
    assert_eq!(opening("-- The things.\nCREATE TABLE things (id INTEGER)"), "");
    assert_eq!(opening("CREATE TABLE things (id INTEGER)"), "");
    assert_eq!(opening(""), "");
}

#[test]
fn a_constraint_over_several_lines_makes_no_column_and_does_not_end_its_table() {
    let schema = "CREATE TABLE a (
    one INTEGER,
    two INTEGER, -- The second.
    CHECK (
        (one IS NOT NULL
            AND two IS NULL)
        OR (one IS NULL
            AND two IS NOT NULL)
    ),
    three TEXT
);
-- A table after it.
CREATE TABLE b (
    x INTEGER
);
";
    let found = tables(schema);
    let named: Vec<(&str, Vec<&str>)> = (found.iter())
        .map(|t| (t.name.as_str(), t.columns.iter().map(|c| c.name.as_str()).collect()))
        .collect();
    assert_eq!(named, [("a", vec!["one", "two", "three"]), ("b", vec!["x"])]);
    assert_eq!(found[0].columns[1].comment, "The second.");
    assert_eq!(found[1].comment, "A table after it.");
}

#[test]
fn the_real_schema_is_read_table_by_table() {
    let all = tables(store::SCHEMA);
    let names: Vec<&str> = all.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(
        names.len(),
        store::SCHEMA.matches("CREATE TABLE ").count() + store::SCHEMA.matches("CREATE VIEW ").count()
    );
    assert!(names.contains(&"items") && names.contains(&"results") && names.contains(&"tests_on_main"));
    let items = all.iter().find(|t| t.name == "items").unwrap();
    assert!(
        items.comment.starts_with("An item: a thing to be done"),
        "{}",
        items.comment
    );
}

// SQLite's own `PRAGMA table_info` of each table and view of a store made from the schema is the oracle of what the
// parser reads of it: the same tables and views, and for each the same columns in the same order. Fails where a line of
// a constraint is read as a column, a table ends before its end, or a view is left out or read with a comma in a name.
#[test]
fn every_tables_columns_are_read_as_sqlite_keeps_them() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(store::FILE);
    let _store = store::Store::open(&file).unwrap();
    let conn = Connection::open_with_flags(&file, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let mut names = conn
        .prepare(
            "SELECT name FROM sqlite_master WHERE type IN ('table', 'view') AND name NOT LIKE 'sqlite%' ORDER BY name",
        )
        .unwrap();
    let kept: Vec<String> = names
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    let read = tables(store::SCHEMA);
    let mut read_names: Vec<&str> = read.iter().map(|t| t.name.as_str()).collect();
    read_names.sort_unstable();
    assert_eq!(read_names, kept.iter().map(String::as_str).collect::<Vec<_>>());
    for table in &read {
        let mut info = conn.prepare(&format!("PRAGMA table_info({})", table.name)).unwrap();
        let columns: Vec<String> = info
            .query_map([], |row| row.get(1))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(
            table.columns.iter().map(|c| c.name.clone()).collect::<Vec<_>>(),
            columns,
            "{}",
            table.name
        );
    }
}

const WITH_VIEWS: &str = "-- The test store.

-- The things.
CREATE TABLE things (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    -- Where it is kept. Hidden from agents.
    place TEXT
);

-- What the things are called.
CREATE VIEW names_of_things (
    id, -- Which it is.
    name -- What it is called.
) AS
SELECT id, name FROM things
WHERE name IS NOT NULL;
-- A comment that is no table's.
CREATE TABLE after (
    x INTEGER
);

-- Where the things are kept, which the table hides.
CREATE VIEW places_of_things (
    id,
    place
) AS
SELECT id, place FROM things;
";

// SQLite's own `PRAGMA table_info` of a view is the oracle of what the parser reads of it: the same columns in the same
// order, with no comma in a name; the lines of the view's select are read as no table, and a table after a view is read.
// Fails where a view is left out, its columns are read with their commas, or its select swallows the table after it.
#[test]
fn a_view_is_read_as_a_table_with_its_columns_and_its_select_is_no_part_of_the_schema() {
    let sqlite = Connection::open_in_memory().unwrap();
    sqlite.execute_batch(WITH_VIEWS).unwrap();
    let found = tables(WITH_VIEWS);
    assert_eq!(
        found.iter().map(|t| (t.name.as_str(), t.view)).collect::<Vec<_>>(),
        [
            ("things", false),
            ("names_of_things", true),
            ("after", false),
            ("places_of_things", true)
        ]
    );
    for table in &found {
        let mut info = sqlite.prepare(&format!("PRAGMA table_info({})", table.name)).unwrap();
        let columns: Vec<String> = info
            .query_map([], |row| row.get(1))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        let read: Vec<String> = table.columns.iter().map(|c| c.name.clone()).collect();
        assert_eq!(read, columns, "{}", table.name);
    }
    assert_eq!(found[1].comment, "What the things are called.");
    assert_eq!(found[1].columns[0].comment, "Which it is.");
    assert_eq!(found[1].columns[1].comment, "What it is called.");
    assert_eq!(found[2].comment, "A comment that is no table's.");
}

// A view is told to agents as a table is: listed with its columns and described with its comment and its columns' words,
// answers a select, and is read by what its select reads, so that a view of a column the schema hides is refused as the
// column is, and `part` reads no view. Fails where a view is left out of what agents are told, where one that reads a
// hidden column is answered, or where `part` is given a view's column.
#[test]
fn a_view_is_listed_described_and_read_as_a_table_with_what_it_reads_held_to_what_agents_may_read() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(store::FILE);
    let db = Connection::open(&file).unwrap();
    db.pragma_update(None, "journal_mode", "wal").unwrap();
    db.execute_batch(WITH_VIEWS).unwrap();
    db.execute("INSERT INTO things (name, place) VALUES ('one', '/home/somebody')", [])
        .unwrap();
    let querying = Querying::new(on(), Some(&tool("Words. {store}")), dir.path(), WITH_VIEWS);
    let said = querying.words();
    assert!(said.contains("### names_of_things: id, name"), "{said}");
    assert!(said.contains("### places_of_things: id, place"), "{said}");
    assert_eq!(
        rows(&ask(
            &querying,
            "SELECT description FROM table_descriptions WHERE name = 'names_of_things'"
        )),
        [json!({"description": "What the things are called.\n- id : Which it is.\n- name : What it is called."})]
    );
    assert_eq!(
        rows(&ask(&querying, "SELECT id, name FROM names_of_things")),
        [json!({"id": 1, "name": "one"})]
    );
    for sql in [
        "SELECT place FROM places_of_things",
        "SELECT * FROM places_of_things",
        "SELECT count(*) FROM places_of_things",
    ] {
        let said = ask(&querying, sql);
        assert!(said.starts_with("The query failed: "), "{sql}: {said}");
        assert!(!said.contains("/home"), "{said}");
    }
    let said = ask(&querying, "SELECT part('names_of_things', 'name', 1, 1, 3)");
    assert!(said.contains("is no column that can be read"), "{said}");
}

// The tests main has now are told to the agents as a view of the real store and answer a query, as the schema's words
// for the view say, and the table of every name ever reported is under its new name; a query of its old name is refused
// as no table. Each view of the real schema that agents may read is answered by the tool's connection, so that none reads
// a column the schema hides. Fails where the view reads a hidden column, is missing from what agents are told, or where
// the table is still told by its old name.
#[test]
fn the_view_of_the_tests_main_has_is_told_to_agents_and_answers_a_query_of_the_real_store() {
    let dir = tempfile::tempdir().unwrap();
    let _store = store::Store::open(dir.path().join(store::FILE)).unwrap();
    let querying = Querying::new(on(), Some(&tool("Words. {store}")), dir.path(), store::SCHEMA);
    let said = querying.words();
    assert!(
        said.contains("### tests_on_main: project, workflow, unit, name"),
        "{said}"
    );
    assert!(said.contains("### tests_ever_reported: test, unit, name"), "{said}");
    assert!(!said.contains("test_names"), "{said}");
    assert!(said.contains("### depends: item, on_item"), "{said}");
    assert!(said.contains("### depends_when_added: item, on_item"), "{said}");
    let described = rows(&ask(
        &querying,
        "SELECT description FROM table_descriptions WHERE name = 'tests_ever_reported'",
    ));
    let first = described[0]["description"].as_str().unwrap();
    assert!(
        first.starts_with("Every test name that any run of the CI of a project reported")
            && first.contains(
                "most rows are not tests of main: take the name of a test for `run_tests` from `tests_on_main`"
            ),
        "{first}"
    );
    assert_eq!(
        rows(&ask(
            &querying,
            "SELECT name FROM table_descriptions WHERE name = 'test_names'"
        )),
        Vec::<Value>::new()
    );
    let gone = ask(&querying, "SELECT * FROM test_names");
    assert!(
        gone.starts_with("The query failed: ") && gone.contains("no such table"),
        "{gone}"
    );
    for view in tables(store::SCHEMA).iter().filter(|t| t.view && !t.hidden()) {
        let columns: Vec<&str> = view.columns.iter().map(|c| c.name.as_str()).collect();
        let sql = format!("SELECT {} FROM {} LIMIT 1", columns.join(", "), view.name);
        let answered = ask(&querying, &sql);
        assert!(answered.starts_with("{\"rows\""), "{sql}: {answered}");
    }
}

// The engine's table of descriptions is a temporary table of each query's connection, which a table of the store of the
// same name would hide from the query: no table of the store takes its name.
#[test]
fn no_table_of_the_store_is_named_as_the_descriptions() {
    let taken: Vec<String> = (tables(store::SCHEMA).into_iter())
        .map(|t| t.name)
        .filter(|name| name.eq_ignore_ascii_case(DESCRIPTIONS))
        .collect();
    assert_eq!(taken, Vec::<String>::new());
}

// The talk between the owner and the architect, and the architect's remarks on the questions put to the owner, are the
// owner's and the architect's alone: their tables are not described to the agents, and a query of the real store that
// names one, reads all of it or counts it is refused. Fails where the schema does not mark either table hidden from
// agents, which lets an agent read what the architect said to the owner.
#[test]
fn the_talk_and_the_remarks_of_the_architect_are_hidden_from_agents_and_a_query_of_them_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let _store = store::Store::open(dir.path().join(store::FILE)).unwrap();
    let all = tables(store::SCHEMA);
    let querying = Querying::new(on(), Some(&tool("Words. {store}")), dir.path(), store::SCHEMA);
    let said = ask(&querying, "SELECT item, version, change FROM wait_wakes LIMIT 1");
    assert!(
        said.starts_with("The query failed: ") && said.contains("is prohibited"),
        "{said}"
    );
    for (name, column) in [("item_talk", "text"), ("remarks", "text"), ("wait_wakes", "change")] {
        let table = all
            .iter()
            .find(|t| t.name == name)
            .unwrap_or_else(|| panic!("the schema keeps {name}"));
        assert!(table.hidden(), "{}", table.comment);
        assert!(!querying.words().contains(name), "{}", querying.words());
        let described = ask(
            &querying,
            &format!("SELECT name FROM table_descriptions WHERE name = '{name}'"),
        );
        assert_eq!(rows(&described), Vec::<Value>::new(), "{described}");
        for sql in [
            format!("SELECT {column} FROM {name}"),
            format!("SELECT * FROM {name}"),
            format!("SELECT count(*) FROM {name}"),
        ] {
            let said = ask(&querying, &sql);
            assert!(said.starts_with("The query failed: "), "{sql}: {said}");
        }
    }
}

#[test]
fn the_current_observation_index_is_private_to_the_store() {
    let dir = tempfile::tempdir().unwrap();
    let _store = store::Store::open(dir.path().join(store::FILE)).unwrap();
    let schema = tables(store::SCHEMA);
    let querying = Querying::new(on(), Some(&tool("Words. {store}")), dir.path(), store::SCHEMA);
    for name in ["current_observations", "current_observation_tags"] {
        assert!(schema.iter().any(|table| table.name == name), "the schema keeps {name}");
        assert!(!querying.words().contains(name), "{}", querying.words());
        let described = ask(
            &querying,
            &format!("SELECT name FROM table_descriptions WHERE name = '{name}'"),
        );
        assert_eq!(rows(&described), Vec::<Value>::new(), "{described}");
        for fields in ["*", "count(*)"] {
            let sql = format!("SELECT {fields} FROM {name}");
            let said = ask(&querying, &sql);
            assert!(
                said.starts_with("The query failed: ") && !said.contains("no such table"),
                "{sql}: {said}"
            );
        }
    }
}

#[test]
fn current_account_usage_readings_are_private_to_the_store() {
    let dir = tempfile::tempdir().unwrap();
    let _store = store::Store::open(dir.path().join(store::FILE)).unwrap();
    let querying = Querying::new(on(), Some(&tool("Words. {store}")), dir.path(), store::SCHEMA);
    for name in ["account_usage_ceilings", "account_retained_provider_limits"] {
        assert!(!querying.words().contains(name), "{}", querying.words());
        let description = ask(
            &querying,
            &format!("SELECT name FROM table_descriptions WHERE name = '{name}'"),
        );
        assert!(rows(&description).is_empty(), "{description}");
        for fields in ["*", "count(*)"] {
            let said = ask(&querying, &format!("SELECT {fields} FROM {name}"));
            assert!(
                said.starts_with("The query failed: ") && !said.contains("no such table"),
                "{said}"
            );
        }
    }
}

// The bounds every installation has are fixed: 200 rows, 5 seconds, a megabyte of rows and 64 KiB for one value. They
// are the bounds the installation's settings gave by default before they were fixed. Reference: those numbers.
#[test]
fn the_bounds_of_a_query_are_the_same_for_every_installation() {
    assert_eq!(
        (
            Limits::FIXED.max_rows,
            Limits::FIXED.timeout,
            Limits::FIXED.max_bytes,
            Limits::FIXED.max_value_bytes
        ),
        (200, Duration::from_millis(5_000), 1_048_576, 65_536)
    );
}

// The store is open to the tool as the tool is made: no setting opens it, and it describes the tables the schema does
// not hide, with the words of the tool's file.
#[test]
fn the_store_is_always_open_to_the_tool_and_described_without_what_the_schema_hides() {
    let dir = tempfile::tempdir().unwrap();
    let querying = Querying::new(on(), Some(&tool("Words. {store}")), dir.path(), SCHEMA);
    let said = querying.words();
    assert!(said.contains("### things: id, name, size"), "{said}");
    assert!(!said.contains("secrets") && !said.contains("place"), "{said}");
}

#[test]
fn an_isolated_forks_summary_is_queryable_and_its_start_is_private() {
    let dir = tempfile::tempdir().unwrap();
    let _store = store::Store::open(dir.path().join(store::FILE)).unwrap();
    let querying = Querying::new(on(), Some(&tool("Words. {store}")), dir.path(), store::SCHEMA);
    let said = ask(&querying, "SELECT reading FROM forked");
    assert!(rows(&said).is_empty(), "{said}");
    let kept = r#"{"starts":[{"ended":"answered","replies":[{"parts":[{"path":"design/decisions/a.md","from":1,"last":3,"next":4}]}]}]}"#;
    let writer = rusqlite::Connection::open(dir.path().join(store::FILE)).unwrap();
    writer.pragma_update(None, "foreign_keys", false).unwrap();
    let sql = "INSERT INTO forked (work, at, run, round, usd_micros, unpriced, uncached_tokens, cache_written_tokens, \
               cached_tokens, output_tokens, reading) VALUES (1, 1, 1, 1, 0, 1, 0, 0, 0, 0, ?1)";
    writer.execute(sql, [kept]).unwrap();
    let said = ask(&querying, "SELECT unpriced, reading FROM forked");
    assert_eq!(rows(&said), [json!({"unpriced": 1, "reading": kept})], "{said}");
    let said = ask(&querying, "SELECT reading FROM fork_began");
    assert!(said.starts_with("The query failed: "), "{said}");
    let said = ask(&querying, "SELECT part('fork_began','reading',1,1,10)");
    assert!(said.contains("is no column that can be read"), "{said}");
}

#[test]
fn a_query_of_the_real_store_naming_a_column_its_schema_hides_is_refused_and_one_of_the_others_is_answered() {
    let dir = tempfile::tempdir().unwrap();
    let store = store::Store::open(dir.path().join(store::FILE)).unwrap();
    let querying = Querying::new(on(), Some(&tool("Words.")), dir.path(), store::SCHEMA);
    for (table, column) in [
        ("ran", "directory"),
        ("backup_failures", "why"),
        ("results", "result"),
        ("back", "back"),
        ("halts", "what"),
        ("pinged", "failed"),
        ("reported_unfinished_updates", "checkout"),
        ("reported_behind_checkouts", "checkout"),
    ] {
        for sql in [
            format!("SELECT {column} FROM {table}"),
            format!("SELECT * FROM {table}"),
            format!("SELECT count(*) FROM {table} WHERE {column} IS NOT NULL"),
        ] {
            let said = ask(&querying, &sql);
            assert!(said.starts_with("The query failed: "), "{sql}: {said}");
        }
    }
    // A table the schema hides whole, whose new requests of calls only the engine reads.
    let said = ask(&querying, "SELECT evidence FROM call_progress");
    assert!(said.starts_with("The query failed: "), "{said}");
    // Each table agents may read has its description, none of the columns the schema hides is in it, and the table the
    // schema hides has none.
    let visible = tables(store::SCHEMA).iter().filter(|t| !t.hidden()).count();
    assert_eq!(
        rows(&ask(&querying, "SELECT count(*) AS n FROM table_descriptions")),
        [json!({"n": visible})]
    );
    assert_eq!(
        rows(&ask(
            &querying,
            "SELECT name FROM table_descriptions WHERE name = 'item_talk'"
        )),
        Vec::<Value>::new()
    );
    for (table, column) in [
        ("ran", "directory"),
        ("backup_failures", "why"),
        ("results", "result"),
        ("back", "back"),
        ("halts", "what"),
        ("pinged", "failed"),
        ("reported_unfinished_updates", "checkout"),
        ("reported_behind_checkouts", "checkout"),
    ] {
        let sql = format!("SELECT description FROM table_descriptions WHERE name = '{table}'");
        let found = rows(&ask(&querying, &sql));
        assert_eq!(found.len(), 1, "{table}");
        let description = found[0]["description"].as_str().unwrap();
        let mine = format!("- {column} ");
        assert!(
            description
                .lines()
                .any(|l| l.starts_with("- ") && !l.starts_with(&mine)),
            "the table keeps its other columns: {description}"
        );
        assert!(
            !description.lines().any(|l| l.starts_with(&mine)),
            "{table}.{column}: {description}"
        );
    }
    assert_eq!(rows(&ask(&querying, "SELECT work, run FROM ran")), Vec::<Value>::new());

    assert_eq!(
        rows(&ask(&querying, "SELECT count(*) AS n FROM results")),
        [json!({"n": 0})]
    );
    drop(store);
}

// The records of what calls asked for and of what came of each query are for the agents to read. Fails where a comment
// of the schema hides one of the tables from them, as words that meet the mark of a hidden table across two of its lines
// do, so that it is refused or has no description.
#[test]
fn a_query_of_the_real_store_reads_the_calls_of_tools_and_what_came_of_each_query() {
    let dir = tempfile::tempdir().unwrap();
    let _store = store::Store::open(dir.path().join(store::FILE)).unwrap();
    let querying = Querying::new(on(), Some(&tool("Words.")), dir.path(), store::SCHEMA);
    for (table, columns) in [
        ("tool_calls", "work, halt, tool, first_asked"),
        ("query_outcomes", "work, at, halt, failed, reads"),
    ] {
        let said = ask(&querying, &format!("SELECT {columns} FROM {table}"));
        assert_eq!(rows(&said), Vec::<Value>::new(), "{table}");
        let sql = format!("SELECT name FROM table_descriptions WHERE name = '{table}'");
        assert_eq!(rows(&ask(&querying, &sql)), [json!({"name": table})]);
    }
}

/// The tool's file in the flow, as the engine reads it.
fn real_tool() -> Tool {
    let text = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../flow/agents/tools/query.toml"
    ));
    toml::from_str(text).expect("the file of query reads")
}

// What a query of the table of descriptions gives of the real store, set against what the schema's text and SQLite say:
// SQLite's `PRAGMA table_info` is the reference of each column's name, order and declared type; the lines of `--` directly
// above a table or view or a column, and the one after a column on its line, joined by a space, are the reference of its
// comment (the rule `db/schema.sql` is written by); a table or column whose comment says it is hidden from agents is
// left out; a view's columns are told with no type. Fails where a table or a view has no row, a row is not its comment and its visible columns, or a type is not the declared one.
#[test]
fn the_description_of_each_table_of_the_real_store_is_its_comment_and_each_visible_column_as_sqlite_declares_it() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(store::FILE);
    let _store = store::Store::open(&file).unwrap();
    let querying = Querying::new(on(), Some(&real_tool()), dir.path(), store::SCHEMA);
    let sqlite = Connection::open_with_flags(&file, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let lines: Vec<&str> = store::SCHEMA.lines().map(str::trim).collect();
    let above = |at: usize| -> Vec<String> {
        let mut said: Vec<String> = Vec::new();
        let mut from = at;
        while from > 0 && lines[from - 1].starts_with("--") {
            from -= 1;
            said.push(lines[from][2..].trim().to_string());
        }
        said.reverse();
        said
    };
    let starts: Vec<usize> = (0..lines.len())
        .filter(|&at| lines[at].starts_with("CREATE TABLE ") || lines[at].starts_with("CREATE VIEW "))
        .collect();
    let mut expected: BTreeMap<String, String> = BTreeMap::new();
    for (n, &start) in starts.iter().enumerate() {
        let end = starts.get(n + 1).copied().unwrap_or(lines.len());
        let name = lines[start]
            .splitn(3, ' ')
            .nth(2)
            .unwrap()
            .split(|c: char| c.is_whitespace() || c == '(')
            .next()
            .unwrap();
        let comment = above(start).join(" ");
        if comment.to_lowercase().contains(HIDDEN) {
            continue;
        }
        let mut info = sqlite.prepare(&format!("PRAGMA table_info({name})")).unwrap();
        let declared: Vec<(String, String)> = info
            .query_map([], |row| Ok((row.get(1)?, row.get(2)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        let mut described: Vec<String> = Vec::new();
        // A view's column list writes no type: SQLite infers one from the view's select, which the description of a view
        // does not say, so that a view's column is told with none.
        let view = lines[start].starts_with("CREATE VIEW ");
        for (column, kind) in declared {
            let kind = if view { String::new() } else { kind };
            let at = (start + 1..end)
                .find(|&j| lines[j].starts_with(&format!("{column} ")) || lines[j].starts_with(&format!("{column},")))
                .unwrap_or_else(|| panic!("{name}.{column} is on no line of the schema"));
            let mut said = above(at);
            if let Some((_, after)) = lines[at].split_once("--") {
                said.push(after.trim().to_string());
            }
            let said = said.join(" ");
            if said.to_lowercase().contains(HIDDEN) {
                continue;
            }
            described.push(if said.is_empty() {
                format!("- `{column}` {kind}")
            } else {
                format!("- `{column}` {kind}: {said}")
            });
        }
        expected.insert(name.to_string(), format!("{comment}\n{}", described.join("\n")));
    }
    assert!(
        expected.len() > 60,
        "the schema's tables were found: {}",
        expected.len()
    );
    let answer: Value =
        serde_json::from_str(&ask(&querying, "SELECT name, description FROM table_descriptions")).unwrap();
    assert!(
        answer.get("cut").is_none(),
        "one query reads every description within the bounds"
    );
    let found: BTreeMap<String, String> = (answer["rows"].as_array().unwrap().iter())
        .map(|row| {
            (
                row["name"].as_str().unwrap().to_string(),
                row["description"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    assert_eq!(
        found.keys().collect::<Vec<_>>(),
        expected.keys().collect::<Vec<_>>(),
        "a row for each table agents may read, and for none they may not"
    );
    for (name, description) in &expected {
        assert_eq!(&found[name], description, "{name}");
    }
}

// Every comment of the real schema but its opening and what marks a table or a column hidden is reworded: what each
// session is given is the same text, byte for byte, so that editing a comment never begins a new session; and what a
// query of the table of descriptions says follows the comment. Fails where a comment is in what sessions are given.
#[test]
fn rewording_the_comments_of_the_real_schema_leaves_the_words_of_the_tool_as_they_were_and_changes_the_descriptions() {
    let lines: Vec<&str> = store::SCHEMA.lines().collect();
    let opening_end = lines.iter().position(|l| !l.trim().starts_with("--")).unwrap();
    let reworded: Vec<String> = (lines.iter().enumerate())
        .map(|(at, line)| match line.split_once("--") {
            Some((code, _)) if at >= opening_end && !line.to_lowercase().contains(HIDDEN) => {
                format!("{code}-- Reworded.")
            }
            _ => (*line).to_string(),
        })
        .collect::<Vec<_>>();
    let reworded = reworded.join("\n");
    assert_ne!(reworded, store::SCHEMA);
    let dir = tempfile::tempdir().unwrap();
    let _store = store::Store::open(dir.path().join(store::FILE)).unwrap();
    let before = Querying::new(on(), Some(&real_tool()), dir.path(), store::SCHEMA);
    let after = Querying::new(on(), Some(&real_tool()), dir.path(), &reworded);
    assert_eq!(after.words(), before.words());
    let items = |querying: &Querying| {
        let sql = "SELECT description FROM table_descriptions WHERE name = 'items'";
        rows(&ask(querying, sql))[0]["description"]
            .as_str()
            .unwrap()
            .to_string()
    };
    assert!(!items(&before).starts_with("Reworded."), "{}", items(&before));
    assert!(items(&after).starts_with("Reworded."), "{}", items(&after));
}

// The tool's file in the flow, with the real schema: its words say where a table is described, hold the schema's whole
// opening and no table's comment, and the row they point to answers.
#[test]
fn the_words_of_the_real_file_say_where_a_table_is_described_and_that_row_is_there() {
    let dir = tempfile::tempdir().unwrap();
    let _store = store::Store::open(dir.path().join(store::FILE)).unwrap();
    let querying = Querying::new(on(), Some(&real_tool()), dir.path(), store::SCHEMA);
    let words = querying.words();
    assert!(words.contains("`table_descriptions`"), "{words}");
    assert!(
        words.contains("The store: the items, the works done for them"),
        "{words}"
    );
    assert!(words.contains("A boolean is 0 or 1."), "{words}");
    assert!(
        !words.contains("The version of this schema"),
        "the first table's comment is not the opening"
    );
    let found = rows(&ask(
        &querying,
        "SELECT description FROM table_descriptions WHERE name = 'items'",
    ));
    let description = found[0]["description"].as_str().unwrap();
    assert!(description.starts_with("An item: a thing to be done"), "{description}");
    assert!(description.contains("- `number` INTEGER"), "{description}");
}

// A schema written the ways SQLite accepts and `db/schema.sql` may come to be written, read as SQLite reads it, which is
// the reference: a comment with a parenthesis in it, a default and a check over several lines, a named constraint, a
// unique and a foreign key whose lists run over lines, and a table after them all.
#[test]
fn a_table_written_over_several_lines_is_read_with_the_columns_sqlite_keeps() {
    let schema = "-- Opening.

-- Shapes.
CREATE TABLE shapes (
    id INTEGER PRIMARY KEY, -- (The key, with a parenthesis left open.
    -- A comment with a parenthesis closed).
    size INTEGER DEFAULT (1 +
        2),
    note TEXT NOT NULL CHECK (length(note) > 0
        AND length(note) < 9),
    work INTEGER NOT NULL,
    run INTEGER NOT NULL,
    CONSTRAINT paired CHECK (
        (work > 0
            AND run > 0)
        OR (work IS NULL
            AND run IS NULL)
    ),
    UNIQUE (work,
        run),
    FOREIGN KEY (work,
        run) REFERENCES shapes (work,
        run)
);
-- After them.
CREATE TABLE after (
    x INTEGER
);
";
    let sqlite = Connection::open_in_memory().unwrap();
    sqlite.execute_batch(schema).unwrap();
    let found = tables(schema);
    assert_eq!(
        found.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(),
        ["shapes", "after"]
    );
    for table in &found {
        let mut info = sqlite.prepare(&format!("PRAGMA table_info({})", table.name)).unwrap();
        let columns: Vec<String> = info
            .query_map([], |row| row.get(1))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        let read: Vec<String> = table.columns.iter().map(|c| c.name.clone()).collect();
        assert_eq!(read, columns, "{}", table.name);
    }
    assert_eq!(found[0].comment, "Shapes.");
    assert_eq!(found[0].columns[0].comment, "(The key, with a parenthesis left open.");
    assert_eq!(found[0].columns[1].comment, "A comment with a parenthesis closed).");
    assert_eq!(found[0].columns[1].kind, "INTEGER");
    assert_eq!(found[1].comment, "After them.");
}

// What `part` counts is what SQLite's own `substr` counts, for any start and length the SQL can give: negative, zero,
// past either end and at the extremes of an integer, over a text with a two-byte, a four-byte and a NUL character, an
// empty text, a number and a null. Reference: SQLite's `substr` (https://sqlite.org/lang_corefunc.html#substr), asked
// for the same value in the same query. Fails where `part` counts bytes, cuts a character, or reads a start or a length
// differently from `substr` in any one of the combinations.
#[test]
fn part_gives_what_substr_gives_for_every_start_and_length() {
    let kept = named(&["ab\u{e9}\u{1F600}cd", "x\0y", "", "plain"]);
    let db = Connection::open(&kept.file).unwrap();
    db.execute("UPDATE things SET size = 12345 WHERE id = 4", []).unwrap();
    let numbers = [
        "(-9223372036854775807 - 1)",
        "-100",
        "-5",
        "-2",
        "-1",
        "0",
        "1",
        "2",
        "3",
        "4",
        "5",
        "100",
        "9223372036854775807",
    ];
    for column in ["name", "size"] {
        let mut select = String::from("SELECT id");
        let mut at = 0;
        for from in numbers {
            for length in numbers {
                select.push_str(&format!(
                    ", substr({column}, {from}, {length}) AS s{at}, part('things', '{column}', id, {from}, {length}) AS p{at}"
                ));
                at += 1;
            }
        }
        select.push_str(" FROM things ORDER BY id");
        let answer = ask(&kept.querying, &select);
        let given = rows(&answer);
        assert_eq!(given.len(), 4, "{column}: {answer}");
        for row in &given {
            for n in 0..at {
                assert_eq!(
                    row[format!("p{n}")],
                    row[format!("s{n}")],
                    "{column}, row {row}, combination {n}"
                );
            }
        }
    }
    // The control: the comparison above is of values that are there and not all null.
    let one = rows(&ask(
        &kept.querying,
        "SELECT part('things', 'name', 1, 3, 2) AS p, part('things', 'size', 4, 2, 3) AS q",
    ));
    assert_eq!(one, [json!({"p": "\u{e9}\u{1F600}", "q": "234"})]);
    // A row that is not there is null, whatever its id.
    for id in ["0", "-1", "5", "9223372036854775807"] {
        let sql = format!("SELECT part('things', 'name', {id}, 1, 5) AS p");
        assert_eq!(rows(&ask(&kept.querying, &sql)), [json!({"p": null})], "{id}");
    }
}

// The bound on a value is SQLite's: a value of the bound's length is given and one byte more is answered as over it, for
// a part as for a value a function makes. Reference: SQLITE_LIMIT_LENGTH
// (https://sqlite.org/limits.html#max_length), the same bound for a built value on the same connection. Fails where a
// part is held to a bound other than the one the query's own values are.
#[test]
fn a_part_of_the_bounds_length_is_given_and_one_byte_more_is_not() {
    let kept = named(&[&"a".repeat(70_000)]);
    let built = |n: usize| format!("SELECT length(zeroblob({n})) AS n");
    assert_eq!(rows(&ask(&kept.querying, &built(65_536))), [json!({"n": 65_536})]);
    assert_eq!(ask(&kept.querying, &built(65_537)), TOO_BIG);
    assert_eq!(
        rows(&ask(
            &kept.querying,
            "SELECT length(part('things', 'name', 1, 1, 65536)) AS n"
        )),
        [json!({"n": 65_536})]
    );
    assert_eq!(
        ask(
            &kept.querying,
            "SELECT length(part('things', 'name', 1, 1, 65537)) AS n"
        ),
        TOO_BIG
    );
    // Read apart from the first, the same.
    assert_eq!(
        rows(&ask(
            &kept.querying,
            "SELECT length(part('things', 'name', 1, 4000, 65536)) AS n"
        )),
        [json!({"n": 65_536})]
    );
}

// `part` reads exactly the columns the real schema lets a query read, and no others: for every column of every table of
// the real store, `part` refuses it where a plain `SELECT` of it is refused and reads it where the `SELECT` reads, and
// no refusal of `part` is told in the words of the connection or the other way about. Reference: the connection's own
// authorizer, which the schema's "Hidden from agents" comments set, asked about the same column in a plain query; and the
// names of the tables and columns come from SQLite's own `sqlite_master` and `pragma_table_info`, not from the engine's
// reading of the schema's text. Fails where the schema's reading holds a column that is not there or misses one that is
// (so that `part` refuses what a query reads), or reads one that a query is refused.
#[test]
fn part_refuses_the_columns_of_the_real_store_that_a_plain_query_is_refused_and_reads_the_rest() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(store::FILE);
    let _store = store::Store::open(&file).unwrap();
    let querying = Querying::new(on(), Some(&real_tool()), dir.path(), store::SCHEMA);
    let db = Connection::open(&file).unwrap();
    let tables: Vec<String> = db
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert!(tables.len() > 20, "{tables:?}");
    // One connection of a query asks about every column: a plain select is refused at its preparation, by the authorizer.
    let conn = connect(&querying.open, &Arc::new(Cancel::default()), &Default::default()).unwrap();
    let (mut read, mut refused) = (Vec::new(), 0);
    for table in &tables {
        let columns: Vec<String> = db
            .prepare(&format!("SELECT name FROM pragma_table_info('{table}')"))
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        for column in columns {
            let plain = conn.prepare(&format!("SELECT \"{column}\" FROM \"{table}\" LIMIT 1"));
            let by_part = conn.query_row(
                &format!("SELECT part('{table}', '{column}', 9223372036854775807, 1, 5)"),
                [],
                |row| row.get::<_, Option<String>>(0),
            );
            if plain.is_ok() {
                assert_eq!(by_part, Ok(None), "{table}.{column}");
                read.push((table.clone(), column));
            } else {
                let said = by_part.unwrap_err().to_string();
                assert!(
                    said.contains("is no column that can be read"),
                    "{table}.{column}: {said}"
                );
                refused += 1;
            }
        }
    }
    assert!(
        refused > 5 && read.len() > 100,
        "{refused} refused, {} read",
        read.len()
    );
    // Every column that is read, in one query, which is more statements than the connection of `part` keeps.
    let all: Vec<String> = read
        .iter()
        .enumerate()
        .map(|(n, (t, c))| format!("part('{t}', '{c}', 9223372036854775807, 1, 5) AS c{n}"))
        .collect();
    let answer = ask(&querying, &format!("SELECT {}", all.join(", ")));
    let given = rows(&answer);
    assert_eq!(given.len(), 1, "{answer}");
    assert!(given[0].as_object().unwrap().values().all(Value::is_null));
}

// What names `part` is given that are not exactly a table and a column of the schema: other spellings and quotings of the
// right ones, a name qualified with the database, a name with a stray character, and the engine's own names. Each is
// refused, with a control that reads, and none of what the hidden table and column hold is in an answer. Reference:
// SQLite's rules for an identifier (https://sqlite.org/lang_keywords.html), under which each of these would name the
// table or column if it were put into the statement. Fails where a name is put into the statement without being the
// schema's exact name.
#[test]
fn part_refuses_names_that_only_spell_a_table_or_column_another_way() {
    let kept = named(&["thing"]);
    let db = Connection::open(&kept.file).unwrap();
    db.execute("UPDATE things SET place = '/home/somebody/else'", [])
        .unwrap();
    let control = ask(&kept.querying, "SELECT part('things', 'name', 1, 1, 5) AS p");
    assert_eq!(rows(&control), [json!({"p": "thing"})]);
    for (table, column) in [
        ("things ", "name"),
        (" things", "name"),
        ("things", "name "),
        ("things", " name"),
        ("main.things", "name"),
        ("things", "things.name"),
        ("things.name", "name"),
        ("\"things\"", "name"),
        ("things", "\"name\""),
        ("[things]", "name"),
        ("`things`", "name"),
        ("things", "'name'"),
        ("things", "rowid"),
        ("things", "_rowid_"),
        ("things", "oid"),
        ("things", "*"),
        ("things", "name, place"),
        ("things", "name), (SELECT value FROM secrets"),
        ("things\" WHERE 1=0 UNION SELECT value, 1, 1 FROM \"secrets", "name"),
        ("secrets", "value"),
        ("main.secrets", "value"),
        ("temp.table_descriptions", "description"),
        ("", ""),
    ] {
        let sql = format!(
            "SELECT part('{}', '{}', 1, 1, 50) AS p",
            table.replace('\'', "''"),
            column.replace('\'', "''")
        );
        let answer = ask(&kept.querying, &sql);
        assert!(answer.contains("is no column that can be read"), "{sql}: {answer}");
        assert!(!answer.contains("hush") && !answer.contains("/home"), "{sql}: {answer}");
    }
    // A value that is not a text where a text is asked for, or not a number where a number is, is the query's own failure.
    for sql in [
        "SELECT part(x'7468696e6773', 'name', 1, 1, 5)",
        "SELECT part(1, 'name', 1, 1, 5)",
        "SELECT part('things', 1.5, 1, 1, 5)",
        "SELECT part('things', 'name', 1.5, 1, 5)",
        "SELECT part('things', 'name', 1, NULL, 5)",
        "SELECT part('things', 'name', 1, 1, NULL)",
        "SELECT part('things', 'name', 1, 'a', 5)",
        "SELECT part('things', 'name', 1, 1)",
        "SELECT part('things', 'name', 1, 1, 5, 6)",
    ] {
        let answer = ask(&kept.querying, sql);
        assert!(answer.starts_with("The query failed: "), "{sql}: {answer}");
    }
}

// What a query does with `part` does not outlast the query's time: a query that calls it again and again on a long value
// is stopped at the query's time, well before it would have finished, and is answered with the words of a stop. The
// value is 8 MiB so that each call costs milliseconds, as a call on a long block does, and the calls are as many as a
// recursive query makes in a second. Reference: the query's own time limit, the limit the same query meets on every
// other function (`a_query_that_runs_too_long_is_stopped`). Fails where a call of `part` is not counted in the query's
// time, so that the query runs past it.
#[test]
fn a_query_that_calls_part_again_and_again_is_stopped_at_its_time() {
    let big = "ab\u{e9}".repeat(1 << 21);
    let kept = named(&[&big]);
    let limits = Limits {
        timeout: Duration::from_millis(100),
        ..on()
    };
    let querying = Querying::new(limits, Some(&tool("Words.")), kept.dir.path(), SCHEMA);
    let one = Instant::now();
    assert_eq!(
        rows(&ask(
            &kept.querying,
            "SELECT length(part('things', 'name', 1, 5000000, 40000)) AS n"
        )),
        [json!({"n": 40_000})]
    );
    let once = one.elapsed();
    let began = Instant::now();
    let answer = ask(
        &querying,
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 1000000) \
         SELECT sum(length(part('things', 'name', 1, 5000000 + i, 40000))) AS n FROM n",
    );
    assert_eq!(answer, "Stopped after 100 ms.", "one call took {once:?}");
    assert!(began.elapsed() < Duration::from_secs(5), "{:?}", began.elapsed());
}

// A query told to stop while `part` is reading is stopped and answered with the words of a stop, however many calls are
// left. Reference: the same stop on a query that runs without `part` (`a_query_told_to_stop_is_stopped_where_it_runs`).
// Fails where the stop is not seen by a query whose time is spent in `part`.
#[test]
fn a_query_told_to_stop_while_it_calls_part_is_stopped() {
    let big = "ab\u{e9}".repeat(1 << 21);
    let kept = named(&[&big]);
    let limits = Limits {
        timeout: Duration::from_millis(60_000),
        ..on()
    };
    let querying = Querying::new(limits, Some(&tool("Words.")), kept.dir.path(), SCHEMA);
    let cancel = Arc::new(Cancel::default());
    let told = cancel.clone();
    let stopper = std::thread::spawn(move || {
        let began = Instant::now();
        while told.handle.lock().expect("the handle is read").is_none() {
            assert!(began.elapsed() < Duration::from_secs(10), "the query never ran");
            std::thread::sleep(Duration::from_millis(1));
        }
        std::thread::sleep(Duration::from_millis(50));
        told.tell();
    });
    let began = Instant::now();
    let answer = querying
        .answer(
            &json!({"sql": "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 10000000) \
                        SELECT sum(length(part('things', 'name', 1, 5000000 + i, 40000))) AS n FROM n"})
            .to_string(),
            &cancel,
        )
        .text;
    stopper.join().unwrap();
    assert_eq!(answer, "Stopped after 60000 ms.");
    assert!(began.elapsed() < Duration::from_secs(10), "{:?}", began.elapsed());
}

// A writer of the store, which the engine always is, does not stop `part` or make it read the wrong thing: while another
// connection holds an open write transaction and then commits a new row between two calls of one query, every call is
// answered, and a row of the query's own is read whole by its id. Reference: SQLite's write-ahead log
// (https://sqlite.org/wal.html), under which a reader neither blocks a writer nor is blocked by it. Fails where `part`'s
// own connection waits for a lock that the query's connection holds, or reads a row of another value.
#[test]
fn part_reads_while_the_engine_writes() {
    let kept = named(&["first"]);
    let writer = Connection::open(&kept.file).unwrap();
    writer.execute_batch("BEGIN IMMEDIATE").unwrap();
    writer
        .execute("INSERT INTO things (name) VALUES ('second')", [])
        .unwrap();
    let began = Instant::now();
    let answer = ask(
        &kept.querying,
        "SELECT id, part('things', 'name', id, 1, 10) AS p FROM things ORDER BY id",
    );
    assert_eq!(rows(&answer), [json!({"id": 1, "p": "first"})], "{answer}");
    writer.execute_batch("COMMIT").unwrap();
    let answer = ask(
        &kept.querying,
        "SELECT id, part('things', 'name', id, 1, 10) AS p FROM things ORDER BY id",
    );
    assert_eq!(
        rows(&answer),
        [json!({"id": 1, "p": "first"}), json!({"id": 2, "p": "second"})],
        "{answer}"
    );
    assert!(began.elapsed() < Duration::from_secs(4), "{:?}", began.elapsed());
}

// A name with a NUL in it is no table or column, and the refusal says so in its own words: SQLite's text of a function's
// error ends at a NUL, and the library gives no text at all where one holds it, so that the agent would be told only
// "constraint failed". Reference: the same refusal of the same name without the NUL, in the words the tool's other
// refusals of `part` have. Fails where a refusal of `part` repeats the name it was given.
#[test]
fn part_refuses_a_name_with_a_nul_in_the_words_of_every_other_refusal() {
    let kept = named(&["thing"]);
    for sql in [
        "SELECT part('things' || char(0), 'name', 1, 1, 5)",
        "SELECT part('things', 'name' || char(0), 1, 1, 5)",
        "SELECT part('things' || char(0) || 'x', 'name', 1, 1, 5)",
    ] {
        let answer = ask(&kept.querying, sql);
        assert!(answer.contains("is no column that can be read"), "{sql}: {answer}");
    }
}

// What came of an answer: whether it is the tool's words of an error, and the tables and columns the query named, only
// names of the schema whatever names the query gives its own, and of a view the view alone. Fails where an error is kept
// as an answer, a name of the query's or what a view reads inside itself is kept, or a hidden name is.
#[test]
fn an_answer_says_whether_it_failed_and_which_tables_and_columns_of_the_schema_it_named() {
    let schema = format!(
        "{SCHEMA}\n-- The names.\nCREATE VIEW named (\n    id,\n    name\n) AS\nSELECT id, name FROM things;\n"
    );
    let dir = tempfile::tempdir().unwrap();
    let db = Connection::open(dir.path().join(store::FILE)).unwrap();
    db.execute_batch(&schema).unwrap();
    db.execute("INSERT INTO things (name, size) VALUES ('a', 1)", [])
        .unwrap();
    let querying = Querying::new(on(), Some(&tool("Words. {store}")), dir.path(), &schema);
    let came = |sql: &str| {
        let said = querying.answer(&json!({ "sql": sql }).to_string(), &Arc::new(Cancel::default()));
        let reads: Value = serde_json::from_str(&said.outcome.reads).unwrap();
        (said.outcome.failed, reads)
    };
    assert_eq!(
        came("SELECT name FROM things WHERE size > 0"),
        (false, json!({"things": ["name", "size"]}))
    );
    assert_eq!(came("SELECT count(*) FROM things"), (false, json!({"things": []})));
    assert_eq!(
        came(r#"WITH "/home/somebody" AS (SELECT name AS "/home/other" FROM things) SELECT * FROM "/home/somebody""#),
        (false, json!({"things": ["name"]}))
    );
    assert_eq!(
        came("SELECT part('things', 'name', 1, 1, 1)"),
        (false, json!({"things": ["name"]}))
    );
    assert_eq!(
        came("SELECT id, name FROM named"),
        (false, json!({"named": ["id", "name"]}))
    );
    assert!(came("SELECT nothing FROM things").0, "an unknown column fails");
    assert!(came("SELECT place FROM things").0, "a hidden column fails");
    assert!(!came("SELECT place FROM things").1.to_string().contains("place"));
    assert!(
        querying.answer("not json", &Arc::new(Cancel::default())).outcome.failed,
        "a request that is not read fails"
    );
}

/// A store of the real schema open to queries, held open as the engine holds its store.
struct Real {
    querying: Querying,
    _store: store::Store,
    _dir: tempfile::TempDir,
}

impl Real {
    fn new() -> Real {
        let dir = tempfile::tempdir().unwrap();
        let _store = store::Store::open(dir.path().join(store::FILE)).unwrap();
        let querying = Querying::new(on(), Some(&tool("Words.")), dir.path(), store::SCHEMA);
        Real {
            querying,
            _store,
            _dir: dir,
        }
    }

    /// The tables and columns the records keep of an answered query.
    fn reads(&self, sql: &str) -> Value {
        let input = json!({ "sql": sql }).to_string();
        let said = self.querying.answer(&input, &Arc::new(Cancel::default()));
        assert!(!said.outcome.failed, "{sql}: {}", said.text);
        serde_json::from_str(&said.outcome.reads).unwrap()
    }
}

/// [`Real::reads`] of a store of its own.
fn real_reads(sql: &str) -> Value {
    Real::new().reads(sql)
}

// Reference: the comment of `query_outcomes.reads` in `db/schema.sql`: a view is kept by its own name and not by what it
// reads inside. Every view of the schema, as its views are written, each with its own tables in a WITH. Fails where a
// table under a view is kept as read, or the view itself is not.
#[test]
fn a_query_of_each_view_of_the_real_store_keeps_the_view_and_not_what_it_reads_inside() {
    let real = Real::new();
    let mut wrong = Vec::new();
    let views: Vec<Table> = tables(store::SCHEMA).into_iter().filter(|t| t.view).collect();
    assert!(!views.is_empty());
    for view in views {
        let mut columns: Vec<String> = view.columns.iter().map(|c| c.name.clone()).collect();
        columns.sort();
        for (sql, named) in [
            (format!("SELECT count(*) FROM {}", view.name), Vec::new()),
            (format!("SELECT * FROM {}", view.name), columns),
        ] {
            let kept = real.reads(&sql);
            let expected = Value::Object(Map::from_iter([(view.name.clone(), json!(named))]));
            if kept != expected {
                wrong.push(format!("{sql}: kept {kept}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

// Reference: SQL names in USING the columns of both tables the join compares. Fails where a table or a column named
// only there is left out, as a table of which nothing else is named would be wholly.
#[test]
fn a_join_by_using_keeps_the_tables_and_columns_it_names() {
    let both = json!(["run", "work"]);
    assert_eq!(
        real_reads("SELECT count(*) FROM finished JOIN started USING (work, run)"),
        json!({"finished": both, "started": both})
    );
}

// Reference: the comment of `query_outcomes.reads`: the tables the statement names. A query's own table of a name is
// that name's there. Fails where the table of the schema it takes the name of is kept as named.
#[test]
fn a_query_of_its_own_table_of_a_name_keeps_no_table_of_the_schema() {
    assert_eq!(
        real_reads("WITH items AS (SELECT 1) SELECT count(*) FROM items"),
        json!({})
    );
}

// Reference: SQL's join by USING or NATURAL is the equality of the columns it names, and a column the schema hides, or
// any column of a table it hides whole, is not for a query to read, as `halts.what` is refused in a WHERE. Fails where
// such a join compares one of them with words the query chose, which tells a query whether a hidden text is those
// words.
#[test]
fn a_join_by_using_or_natural_cannot_compare_a_column_the_schema_hides() {
    let dir = tempfile::tempdir().unwrap();
    let _store = store::Store::open(dir.path().join(store::FILE)).unwrap();
    let querying = Querying::new(on(), Some(&tool("Words.")), dir.path(), store::SCHEMA);
    let mut answered = Vec::new();
    for sql in [
        "SELECT count(*) FROM (SELECT 'guess' AS what) JOIN halts USING (what)",
        "SELECT count(*) FROM (SELECT 'guess' AS what) NATURAL JOIN halts",
        "SELECT count(*) FROM (SELECT 'guess' AS result) JOIN results USING (result)",
        "SELECT count(*) FROM (SELECT 'guess' AS evidence) JOIN call_progress USING (evidence)",
        "SELECT count(*) FROM (SELECT 'guess' AS evidence) NATURAL JOIN call_progress",
    ] {
        let said = ask(&querying, sql);
        if !said.starts_with("The query failed: ") {
            answered.push((sql, said));
        }
    }
    assert!(answered.is_empty(), "{answered:?}");
}

// Reference: SQLite's documentation of these two pragmas: each sets a limit of the whole process, and reading it gives
// the limit in force. A query is not to change the engine's process: SQLite carries such a pragma out as the statement
// is prepared, so no connection may prepare one that a query wrote. Fails where one does, so that another connection
// reads the value the query asked for.
#[test]
fn a_query_of_a_pragma_that_sets_a_limit_of_the_process_is_refused_and_sets_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let _store = store::Store::open(dir.path().join(store::FILE)).unwrap();
    let querying = Querying::new(on(), Some(&tool("Words.")), dir.path(), store::SCHEMA);
    let other = Connection::open_in_memory().unwrap();
    for pragma in ["soft_heap_limit", "hard_heap_limit"] {
        let read = || -> i64 {
            other
                .query_row(&format!("PRAGMA {pragma}"), [], |row| row.get(0))
                .unwrap()
        };
        let before = read();
        // A limit far past what the process uses, so that a pragma carried out fails the test and nothing else.
        let said = ask(&querying, &format!("PRAGMA {pragma}=1099511627776"));
        assert!(said.starts_with("The query failed: "), "{said}");
        assert_eq!(read(), before, "{pragma}");
    }
}

// Reference: the comment of `query_outcomes.reads`: the tables and columns the statement names, and only of a failed
// query maybe part of them or none. SQLite answers a statement that names the index it is to use, and one after a lone
// semicolon. Fails where such an answered query is kept as naming nothing.
#[test]
fn an_answered_query_naming_an_index_or_after_a_semicolon_keeps_what_it_names() {
    let real = Real::new();
    let mut wrong = Vec::new();
    for sql in [
        "SELECT tool FROM tool_calls INDEXED BY tool_calls_in_order WHERE work = 1",
        ";SELECT tool FROM tool_calls WHERE work = 1",
        "/* why */ ; EXPLAIN QUERY PLAN SELECT tool FROM tool_calls WHERE work = 1",
    ] {
        let kept = real.reads(sql);
        if kept != json!({"tool_calls": ["tool", "work"]}) {
            wrong.push(format!("{sql}: kept {kept}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

// Reference: the comment of `query_outcomes.reads`: only of a failed query may the names kept be part of what it names.
// SQLite names a table's own index of its key, which the copy a query's names are learnt on cannot be given. Fails where
// such a query is answered, so that it is kept as naming less than it does.
#[test]
fn a_query_whose_names_cannot_be_learnt_is_refused() {
    let real = Real::new();
    let sql = "SELECT tool FROM tool_calls INDEXED BY sqlite_autoindex_tool_calls_1 WHERE work = 1";
    let said = ask(&real.querying, sql);
    assert!(said.starts_with("The query failed: "), "{said}");
}

// Reference: the comment of `query_outcomes.reads`: each table the query named, with the columns it named of it, here
// none. SQLite counts the rows of a table with an index by the index, and opens no table. Fails where such a query is
// kept as naming nothing.
#[test]
fn a_query_that_only_counts_the_rows_of_a_table_with_an_index_keeps_the_table() {
    assert_eq!(real_reads("SELECT count(*) FROM tool_calls"), json!({"tool_calls": []}));
}

// Reference: SQLite itself, on a plain read-only connection to the same store. Since a query is refused where its names
// cannot be learnt from the copy of the tables, each select of readable names that SQLite answers must still be
// answered: by each index of the store, with table-valued functions, windows, a recursive table and the like. Fails
// where the copy lacks something such a query needs.
#[test]
fn a_select_sqlite_answers_on_the_store_is_not_refused_for_the_copy_of_the_tables() {
    let real = Real::new();
    let plain = Connection::open_with_flags(
        real._dir.path().join(store::FILE),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap();
    let readable = tables(store::SCHEMA);
    let mut queries: Vec<String> = [
        "SELECT t.number, j.value FROM items t, json_each(t.title) j",
        "SELECT key FROM json_tree('{}')",
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 3) \
         SELECT i, row_number() OVER (ORDER BY i) FROM n",
        "VALUES (1), (2)",
        "SELECT number FROM main.items i NOT INDEXED WHERE i.rowid IN (SELECT rowid FROM items)",
        "SELECT number FROM items UNION SELECT number FROM items ORDER BY 1 LIMIT 1 OFFSET 0",
        "SELECT max(number), count(*) FILTER (WHERE title LIKE 'a%') FROM items",
    ]
    .map(str::to_string)
    .to_vec();
    let mut listed = plain
        .prepare("SELECT name, tbl_name FROM sqlite_schema WHERE type = 'index' AND sql IS NOT NULL")
        .unwrap();
    let indexes: Vec<(String, String)> = (listed.query_map([], |row| Ok((row.get(0)?, row.get(1)?))))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    for (index, table) in indexes {
        if readable.iter().any(|t| t.name == table && !t.hidden()) {
            queries.push(format!("SELECT count(*) FROM {table} INDEXED BY {index}"));
        }
    }
    let mut refused = Vec::new();
    for sql in &queries {
        let mut statement = plain.prepare(sql).unwrap_or_else(|why| panic!("{sql}: {why}"));
        let mut rows = statement.query([]).unwrap();
        while rows.next().unwrap().is_some() {}
        let said = ask(&real.querying, sql);
        if !said.starts_with("{\"rows\":") {
            refused.push(format!("{sql}: {said}"));
        }
    }
    assert!(refused.is_empty(), "{}", refused.join("\n"));
}

/// The comments of the schema that hide what they are of by words that are not the marker: they contain the words that
/// hide ([`HIDDEN`]) without saying them as a sentence of their own, `Hidden from agents` at the start of the comment or
/// after a full stop, with a full stop or a colon after it.
fn hidden_by_chance(schema: &str) -> Vec<String> {
    let marks = |comment: &str| {
        let lower = comment.to_lowercase();
        lower.match_indices(HIDDEN).all(|(at, words)| {
            let exact = comment.get(at..at + words.len()) == Some("Hidden from agents");
            let starts = at == 0 || comment[..at].ends_with(". ");
            let ends = comment[at + words.len()..].starts_with(['.', ':']);
            exact && starts && ends
        })
    };
    let mut found = Vec::new();
    for table in tables(schema) {
        if !marks(&table.comment) {
            found.push(table.name.clone());
        }
        found.extend(
            (table.columns.iter())
                .filter(|column| !marks(&column.comment))
                .map(|column| format!("{}.{}", table.name, column.name)),
        );
    }
    found
}

// Any comment that holds the words that hide, in any case, keeps its table or column from the agents, so that a plain
// sentence that happens to use them, or one split over two lines, hides what nobody meant to. Every such comment of the
// real schema says them as the marker sentence; `hides` stays as it is, so that nothing now hidden is shown. Fails where
// a comment uses the words in passing.
#[test]
fn every_comment_of_the_schema_that_hides_says_so_as_a_sentence_of_its_own() {
    assert_eq!(hidden_by_chance(store::SCHEMA), Vec::<String>::new());
    for plain in [
        "-- A note about what is hidden from agents and why.\nCREATE TABLE t (\n    a TEXT\n);\n",
        "-- Kept apart, hidden from\n-- agents.\nCREATE TABLE t (\n    a TEXT\n);\n",
        "CREATE TABLE t (\n    a TEXT -- Hidden from agents too\n);\n",
    ] {
        assert_eq!(hidden_by_chance(plain).len(), 1, "{plain}");
    }
}
