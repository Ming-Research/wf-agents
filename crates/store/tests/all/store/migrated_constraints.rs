//! A file brought to the schema by the migrations holds what a new file holds beyond what `PRAGMA table_info`, the index
//! list and the key list say of a table: its `CHECK` constraints, how each table is stored, and every object that is
//! not a table. The reference is the schema itself, `db/schema.sql`, which is what a new file is made with.

use store::SCHEMA;

use super::opening::SCHEMA_1;
use super::*;

/// The text of every `CHECK (...)` of this SQL, in the order written, with the white space and the quotes taken out and
/// the letters lowercase, so that two ways of setting out the same condition are the same; comments are not read.
fn checks_of(sql: &str) -> Vec<String> {
    let without_comments: String = (sql.lines())
        .map(|line| line.split("--").next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n");
    let text: Vec<char> = without_comments.chars().collect();
    let mut found = Vec::new();
    let mut at = 0;
    while at < text.len() {
        let word = |from: usize, to: usize| -> String { text[from..to.min(text.len())].iter().collect() };
        let starts_a_word = at == 0 || !(text[at - 1].is_alphanumeric() || text[at - 1] == '_');
        if starts_a_word && word(at, at + 5).eq_ignore_ascii_case("check") {
            let mut open = at + 5;
            while open < text.len() && text[open].is_whitespace() {
                open += 1;
            }
            if open < text.len() && text[open] == '(' {
                let (mut depth, mut quoted, mut end) = (0, false, open);
                while end < text.len() {
                    match text[end] {
                        '\'' => quoted = !quoted,
                        '(' if !quoted => depth += 1,
                        ')' if !quoted => {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        _ => {}
                    }
                    end += 1;
                }
                let body: String = text[open..=end.min(text.len() - 1)]
                    .iter()
                    .filter(|c| !c.is_whitespace() && **c != '"')
                    .collect();
                found.push(body.to_ascii_lowercase());
                at = end;
            }
        }
        at += 1;
    }
    found
}

/// The `CHECK` constraints of each table of a file, as it keeps the text of the table.
fn checks(path: &Path) -> BTreeMap<String, Vec<String>> {
    let db = Connection::open(path).expect("the database opens");
    let mut query = db
        .prepare("SELECT name, sql FROM sqlite_master WHERE type = 'table' AND sql IS NOT NULL")
        .expect("the tables are read");
    let rows = query
        .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))
        .expect("the tables are read");
    let mut out = BTreeMap::new();
    for row in rows {
        let (name, sql) = row.expect("a table");
        let mut found = checks_of(&sql);
        found.sort();
        out.insert(name, found);
    }
    out
}

/// A file of the first schema, brought to the schema as it is opened.
fn migrated() -> Db {
    let old = Db::new();
    {
        let file = Connection::open(&old.path).expect("the database opens");
        file.execute_batch(SCHEMA_1).expect("the first schema is made");
        file.execute("INSERT INTO schema_version (version) VALUES (1)", [])
            .expect("its version is written");
    }
    old.open();
    old
}

// The finder of `CHECK` reads the schema right, so that the comparison below is of something: the schema's own text and
// a new file give the same constraints, and there are as many as the schema writes (a count of the word, made here
// apart from the finder). Fails where the finder misses a constraint or reads one that is not there.
#[test]
fn the_check_constraints_of_a_new_file_are_those_the_schema_writes() {
    let db = Db::new();
    db.open();
    let in_a_new_file: usize = checks(&db.path).values().map(Vec::len).sum();
    let written: usize = (SCHEMA.lines())
        .map(|line| line.split("--").next().unwrap_or("").to_ascii_lowercase())
        .map(|line| line.matches("check (").count())
        .sum();
    assert!(written >= 19, "the schema holds only {written} constraints");
    assert_eq!(in_a_new_file, written);
    assert_eq!(checks_of(SCHEMA).len(), written);
    // A condition that holds a bracket between quotes that is not closed or not opened reads whole, and a `check` in a
    // comment is not read.
    assert_eq!(
        checks_of("CREATE TABLE t (a TEXT CHECK (a <> ')'), b TEXT CHECK (b <> '(')) -- check (nothing)"),
        ["(a<>')')", "(b<>'(')"]
    );
}

/// How each table is stored, as `PRAGMA table_list` says: its rowid or none, strict or not, and how many columns.
fn kinds(path: &Path) -> BTreeSet<(String, String, i64, i64, i64)> {
    let db = Connection::open(path).expect("the database opens");
    let mut query = db
        .prepare("SELECT name, type, ncol, wr, strict FROM pragma_table_list WHERE schema = 'main'")
        .expect("the tables are listed");
    let rows = query
        .query_map([], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?))
        })
        .expect("the tables are listed");
    rows.collect::<Result<_, _>>().expect("the tables are listed")
}

/// Every object of the file that is not a table and that a statement made, by its type, its name and the table it is on:
/// an index, a trigger, a view.
fn objects(path: &Path) -> BTreeSet<(String, String, String)> {
    let db = Connection::open(path).expect("the database opens");
    let mut query = db
        .prepare("SELECT type, name, tbl_name FROM sqlite_master WHERE type != 'table' AND sql IS NOT NULL")
        .expect("the objects are listed");
    let rows = query
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .expect("the objects are listed");
    rows.collect::<Result<_, _>>().expect("the objects are listed")
}

// A migrated file holds what a new file holds of what the columns, the indexes and the keys of its tables (`shape`) do
// not say, read from one migrated file, which is the cost of the test: the `CHECK` constraints of each table (a
// migration that makes a table anew without one leaves rows that a new file would refuse); how each table is stored,
// with its rowid or without, strict or not (a migration that makes a table anew another way leaves its columns, indexes
// and keys as they were); and every object that is not a table, by name and by the table it is on (a migration that
// leaves a trigger behind leaves every table as it was; a view is told by the list of how tables are stored as well,
// which holds views).
#[test]
fn a_migrated_file_holds_what_a_new_file_holds_beyond_the_columns_indexes_and_keys_of_its_tables() {
    let new = Db::new();
    new.open();
    let in_a_new_file = kinds(&new.path);
    assert!(in_a_new_file.len() > 60, "{in_a_new_file:?}");
    let migrated = migrated();
    assert_eq!(checks(&migrated.path), checks(&new.path), "the CHECK constraints");
    assert_eq!(kinds(&migrated.path), in_a_new_file, "how the tables are stored");
    assert_eq!(
        objects(&migrated.path),
        objects(&new.path),
        "the objects that are not tables"
    );
}
