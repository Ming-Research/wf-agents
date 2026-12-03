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
    let mut tool: Tool = toml::from_str(&format!("words = {words:?}\n[request]\ntype = \"object\"\n")).unwrap();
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
    querying.answer(&json!({ "sql": sql }).to_string(), &Arc::new(Cancel::default()))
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
    let used = connect(&open, &Arc::new(Cancel::default())).unwrap();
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
    assert!(answer.starts_with("The query failed: "), "{answer}");
    for builder in [
        "SELECT zeroblob(1000000)",
        "SELECT randomblob(1000000)",
        "SELECT printf('%1000000d', 1)",
        "SELECT hex(zeroblob(40000))",
        "SELECT replace(hex(zeroblob(30000)), '0', hex(zeroblob(30000)))",
    ] {
        assert!(
            ask(&kept.querying, builder).starts_with("The query failed: "),
            "{builder}"
        );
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
    let answer = kept.querying.answer(
        &json!({"sql": "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n) SELECT count(*) FROM n"})
            .to_string(),
        &cancel,
    );
    stopper.join().unwrap();
    assert!(answer.starts_with("Stopped after "), "{answer}");
    assert!(began.elapsed() < Duration::from_secs(10), "{:?}", began.elapsed());
    // Told before it runs, it stops at once.
    let before = Arc::new(Cancel::default());
    before.tell();
    let began = Instant::now();
    let answer = kept.querying.answer(
        &json!({"sql": "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n) SELECT count(*) FROM n"})
            .to_string(),
        &before,
    );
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
    let said = kept.querying.unavailable();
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
        let said = kept.querying.answer(input, &Arc::new(Cancel::default()));
        assert_eq!(said, "Not read.", "{input}");
    }
}

#[test]
fn the_store_is_listed_with_the_schemas_opening_and_each_tables_columns_and_nothing_hidden() {
    let listed = listed(SCHEMA, &texts());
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
    assert_eq!(listed(&changed, &texts()), listed(SCHEMA, &texts()));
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
    assert_eq!(names.len(), store::SCHEMA.matches("CREATE TABLE ").count());
    assert!(names.contains(&"items") && names.contains(&"results"));
    let items = all.iter().find(|t| t.name == "items").unwrap();
    assert!(
        items.comment.starts_with("An item: a thing to be done"),
        "{}",
        items.comment
    );
}

// SQLite's own `PRAGMA table_info` of each table of a store made from the schema is the oracle of what the parser reads
// of it: the same tables, and for each the same columns in the same order. Fails where a line of a constraint is read
// as a column, or a table ends before its end.
#[test]
fn every_tables_columns_are_read_as_sqlite_keeps_them() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(store::FILE);
    let _store = store::Store::open(&file).unwrap();
    let conn = Connection::open_with_flags(&file, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let mut names = conn
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite%' ORDER BY name")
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
    for name in ["item_talk", "remarks"] {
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
            format!("SELECT text FROM {name}"),
            format!("SELECT * FROM {name}"),
            format!("SELECT count(*) FROM {name}"),
        ] {
            let said = ask(&querying, &sql);
            assert!(said.starts_with("The query failed: "), "{sql}: {said}");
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
fn a_query_of_the_real_store_naming_a_column_its_schema_hides_is_refused_and_one_of_the_others_is_answered() {
    let dir = tempfile::tempdir().unwrap();
    let store = store::Store::open(dir.path().join(store::FILE)).unwrap();
    let querying = Querying::new(on(), Some(&tool("Words.")), dir.path(), store::SCHEMA);
    for (table, column) in [
        ("ran", "directory"),
        ("backup_failures", "why"),
        ("results", "result"),
        ("back", "back"),
        ("calls", "what"),
        ("pinged", "failed"),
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
        ("calls", "what"),
        ("pinged", "failed"),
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

// The words that tell a round where the whole of a version left out of its message can be read say which versions
// `query` reads whole by a number of their own, since the flow crate cannot see this one's bound; the two are one fact.
#[test]
fn the_longest_version_the_message_words_say_query_reads_is_the_longest_value_it_reads() {
    let text = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../flow/agents/message/given.toml"
    ));
    let given: flow::agents::Given = toml::from_str(text).expect("the words of what a round is given read");
    assert_eq!(given.bound.readable_bytes, Limits::FIXED.max_value_bytes);
    assert!(given.bound.content_bytes <= given.bound.readable_bytes);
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
// above a table or a column, and the one after a column on its line, joined by a space, are the reference of its comment
// (the rule `db/schema.sql` is written by); a table or column whose comment says it is hidden from agents is left out.
// Fails where a table has no row, a row is not its comment and its visible columns, or a type is not the declared one.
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
        .filter(|&at| lines[at].starts_with("CREATE TABLE "))
        .collect();
    let mut expected: BTreeMap<String, String> = BTreeMap::new();
    for (n, &start) in starts.iter().enumerate() {
        let end = starts.get(n + 1).copied().unwrap_or(lines.len());
        let name = lines[start]["CREATE TABLE ".len()..]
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
        for (column, kind) in declared {
            let at = (start + 1..end)
                .find(|&j| lines[j].starts_with(&format!("{column} ")))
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
