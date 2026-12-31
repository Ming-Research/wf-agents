//! The tool `query`: one read-only SQL query on the engine's store, run here by the engine, which holds the store; the
//! agent only asks for it in its return and is answered in its next message. The connection refuses every write itself
//! (it is opened read-only, its `query_only` is on, and its authorizer allows nothing but a select of what agents may
//! read), and a query is bounded in rows, in time and in bytes. The words an agent is told, and each place the tool
//! speaks of its own answers, are the tool's file in the flow (`agents/tools/query.toml`); what the code makes is JSON
//! and a query.
//!
//! A stored value longer than a value may be fails the query that reads it, so that every function costs what a value of
//! that length costs, however the value is made; the function `part` reads such a value in parts on a connection of its
//! own (see [`register_part`]).
//!
//! The answer is `{"rows": [...]}`, each row an object by the column names. Where the rows past a bound were not kept,
//! it holds `"cut": {"count": n, "rest": "<query>"}` too; and a message gives a result longer than the tool's file
//! says cut to its first rows, with `"cut": {"count": n, "bytes": <the whole's size>, "file": "<path>", "rest":
//! "<query>"}`, and `"trimmed": true` where the first row alone was too long and its long values were shortened. The
//! whole is held by the work as it is answered here, which keeps none of it in the records, as the tool's file says
//! (`kept = false`), and kept in the file the cut names ([`super::keep_wholes`]).

mod named;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use flow::agents::{Tool, fill};
use rusqlite::functions::FunctionFlags;
use rusqlite::hooks::{AuthAction, AuthContext, Authorization};
use rusqlite::limits::Limit;
use rusqlite::types::ValueRef;
use rusqlite::{Connection, ErrorCode, InterruptHandle, OpenFlags, OptionalExtension};
use serde_json::{Map, Value, json};

/// The name of the tool.
pub const QUERY: &str = "query";

/// What the comment of a table or of a column says to keep it from the agents: it is not described to them and a query
/// of theirs may not read it. Matched without regard to case.
pub const HIDDEN: &str = "hidden from agents";

/// The name of the function of a query that gives part of a stored value, of any length: `part(table, column, rowid,
/// from, length)`.
pub const PART: &str = "part";

/// The name of the table the engine makes on each query's connection, which holds the description of each table agents
/// may read: one row for each, by its `name`, with its `description`. It is a temporary table, so that it is not in the
/// store, and what the connection allows (a select of what is not hidden) lets a query read it and nothing write it.
pub const DESCRIPTIONS: &str = "table_descriptions";

/// The answer to a `query`: the text the agent is given and what came of it, which the records keep.
#[derive(Debug)]
pub struct Answered {
    pub text: String,
    pub outcome: work::QueryOutcome,
}

impl Answered {
    fn failed(text: String, reads: String) -> Answered {
        Answered {
            text,
            outcome: work::QueryOutcome { failed: true, reads },
        }
    }
}

/// The tables and columns a query named, as its connection was asked to read them.
#[derive(Debug, Default)]
struct Reads(BTreeMap<String, BTreeSet<String>>);

impl Reads {
    /// Notes a read of the column of the table, kept only where the schema has a table of the name that agents may read,
    /// spelled as the schema spells it, so that no name a query made up is kept. A column of none names the table alone.
    fn note(&mut self, tables: &[Table], table: &str, column: &str) {
        let Some(table) = tables
            .iter()
            .find(|t| !t.hidden() && t.name.eq_ignore_ascii_case(table))
        else {
            return;
        };
        let columns = self.0.entry(table.name.clone()).or_default();
        if let Some(column) = table
            .columns
            .iter()
            .find(|c| !c.hidden() && c.name.eq_ignore_ascii_case(column))
        {
            columns.insert(column.name.clone());
        }
    }

    fn json(&self) -> String {
        let map: Map<String, Value> = (self.0.iter())
            .map(|(table, columns)| (table.clone(), Value::from_iter(columns.iter().cloned())))
            .collect();
        Value::Object(map).to_string()
    }
}

/// A table of the store, or a view of it, as `db/schema.sql` says it. A view is written with the list of its columns
/// (`CREATE VIEW name (` and a column to a line, then `) AS` and its select), and is described to agents as a table is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Table {
    pub name: String,
    /// Whether it is a view: a view has no row id, and what it reads is read through the authorizer of a query, which
    /// [`PART`] has none of, so that [`PART`] reads no view.
    pub view: bool,
    /// Its comment, the lines joined by a space.
    pub comment: String,
    pub columns: Vec<Column>,
}

/// A column of a table of the store.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Column {
    pub name: String,
    /// Its type as the schema writes it, empty where it has none.
    pub kind: String,
    /// The comment above it and the comment after it on its line, joined by a space.
    pub comment: String,
}

impl Table {
    /// Whether its comment keeps it from the agents.
    pub fn hidden(&self) -> bool {
        hides(&self.comment)
    }
}

impl Column {
    /// Whether its comment keeps it from the agents.
    pub fn hidden(&self) -> bool {
        hides(&self.comment)
    }
}

fn hides(comment: &str) -> bool {
    comment.to_lowercase().contains(HIDDEN)
}

/// The tables and views of a schema, with the comment above each and above and after each of its columns. A comment is
/// the lines of `--` directly above what it is of, with no blank line between. A column is a line that starts outside
/// any parenthesis of the table's body and does not start a constraint, so that the lines of a constraint that goes over
/// several lines are no columns, and the table ends at the `)` that closes its body. A view ends there too: what follows
/// its `) AS` is its select, read as no part of the schema's tables.
pub fn tables(schema: &str) -> Vec<Table> {
    let mut found = Vec::new();
    let mut comment: Vec<String> = Vec::new();
    let mut open: Option<Table> = None;
    let mut depth = 0usize;
    for line in schema.lines() {
        let line = line.trim();
        if let Some(table) = open.as_mut() {
            if depth == 0 && line.starts_with(')') {
                found.extend(open.take());
            } else if let Some(said) = line.strip_prefix("--") {
                comment.push(said.trim().to_string());
            } else {
                let (code, after) = line
                    .split_once("--")
                    // default: a line with no word is no column, a column with no type has an empty type as SQLite
                    // allows, and the schema is the engine's own text.
                    .map_or((line, None), |(c, a)| (c.trim(), Some(a.trim())));
                let mut words = code.split_whitespace();
                // default: a line with no word is no column, a column with no type has an empty type as SQLite allows,
                // and the schema is the engine's own text.
                let name = words.next().unwrap_or_default();
                let constraint = ["PRIMARY", "UNIQUE", "FOREIGN", "CHECK", "CONSTRAINT"].contains(&name);
                if depth == 0 && !name.is_empty() && !constraint {
                    comment.extend(after.map(str::to_string));
                    table.columns.push(Column {
                        // A column of a view has no type, so that its name is the end of its line, with a comma.
                        name: name.trim_end_matches(',').to_string(),
                        // default: a line with no word is no column, a column with no type has an empty type as SQLite
                        // allows, and the schema is the engine's own text.
                        kind: words.next().unwrap_or_default().trim_end_matches(',').to_string(),
                        comment: comment.join(" "),
                    });
                }
                comment.clear();
                let (opened, closed) = (code.matches('(').count(), code.matches(')').count());
                depth = (depth + opened).saturating_sub(closed);
            }
            continue;
        }
        if let Some(said) = line.strip_prefix("--") {
            comment.push(said.trim().to_string());
        } else if let Some((rest, view)) = line
            .strip_prefix("CREATE TABLE ")
            .map(|rest| (rest, false))
            .or_else(|| line.strip_prefix("CREATE VIEW ").map(|rest| (rest, true)))
        {
            let name = rest
                .split(|c: char| c.is_whitespace() || c == '(')
                .next()
                // default: a line with no word is no column, a column with no type has an empty type as SQLite allows,
                // and the schema is the engine's own text.
                .unwrap_or_default();
            open = Some(Table {
                name: name.to_string(),
                view,
                comment: comment.join(" "),
                columns: Vec::new(),
            });
            depth = 0;
            comment.clear();
        } else {
            comment.clear();
        }
    }
    found
}

/// What the schema says in its opening: its first lines of `--`, joined by a space, where a blank line follows them, so
/// that the comment of its first table is not taken for it. It holds what is true of every table (what a time is, what
/// an enum or a boolean is kept as), which no table's comment says.
pub fn opening(schema: &str) -> String {
    let lines: Vec<&str> = schema.lines().map(str::trim).collect();
    // default: a schema of only comment lines has all of them as its opening.
    let end = lines.iter().position(|l| !l.starts_with("--")).unwrap_or(lines.len());
    if end < lines.len() && !lines[end].is_empty() {
        return String::new();
    }
    let said: Vec<&str> = (lines[..end].iter())
        .map(|line| line.trim_start_matches('-').trim())
        .filter(|line| !line.is_empty())
        .collect();
    said.join(" ")
}

/// What fills `{store}` where the store is open: the schema's opening and each table agents may read that `lists` names,
/// every one where it names none, with the names of the columns they may read, as the tool's file lays it out (`store`, with `{opening}` and `{tables}`, which are each
/// `store_table`, with `{table}` and `{columns}`). What a table and its columns are is not told here but is read from
/// [`DESCRIPTIONS`].
pub fn listed(schema: &str, texts: &BTreeMap<String, String>, lists: &[String]) -> String {
    // default: the texts the tool's file must hold are required by `TOOL_TEXTS`, and with no file nothing is told, as
    // the doc says.
    let text = |name: &str| texts.get(name).map_or("", String::as_str);
    let lines: Vec<String> = (tables(schema).iter())
        .filter(|t| !t.hidden() && (lists.is_empty() || lists.contains(&t.name)))
        .map(|table| {
            let columns: Vec<&str> = (table.columns.iter().filter(|c| !c.hidden()))
                .map(|c| c.name.as_str())
                .collect();
            let slots = [("table", table.name.as_str()), ("columns", &columns.join(", "))];
            fill(text("store_table"), &slots)
        })
        .collect();
    let (opening, lines) = (opening(schema), lines.join("\n"));
    fill(text("store"), &[("opening", &opening), ("tables", &lines)])
}

/// What each table agents may read is, as the schema's comments tell it: its name and its description, which is the
/// table's comment and each column they may read with its type and comment, as the tool's file lays it out
/// (`description`, with `{comment}` and `{columns}`, which are each `description_column`, or
/// `description_column_commented` where the column has a comment, with `{column}`, `{type}` and `{comment}`).
pub fn descriptions(schema: &str, texts: &BTreeMap<String, String>) -> Vec<(String, String)> {
    // default: the texts the tool's file must hold are required by `TOOL_TEXTS`, and with no file nothing is told.
    let text = |name: &str| texts.get(name).map_or("", String::as_str);
    (tables(schema).iter().filter(|t| !t.hidden()))
        .map(|table| {
            let columns: Vec<String> = (table.columns.iter().filter(|c| !c.hidden()))
                .map(|column| {
                    let which = if column.comment.is_empty() {
                        "description_column"
                    } else {
                        "description_column_commented"
                    };
                    let slots = [
                        ("column", column.name.as_str()),
                        ("type", column.kind.as_str()),
                        ("comment", column.comment.as_str()),
                    ];
                    fill(text(which), &slots)
                })
                .collect();
            let slots = [("comment", table.comment.as_str()), ("columns", &columns.join("\n"))];
            (table.name.clone(), fill(text("description"), &slots))
        })
        .collect()
}

/// The bounds of a query.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub max_rows: usize,
    pub timeout: Duration,
    /// The most bytes a result is kept with, and the most one row may take.
    pub max_bytes: usize,
    /// The longest a string or a blob may be, whatever makes it. A function's cost grows with the length of what it is
    /// given, and the progress handler that holds a query to its time runs between the VM's instructions, so that one
    /// call over very long values is not stopped by it: no value is longer than this, which holds every call to what
    /// such values cost, however it is made, with no function named. A stored value longer than this is read in parts by
    /// [`PART`], whose connection has no such bound and runs no query of the agent's.
    pub max_value_bytes: usize,
}

impl Limits {
    /// The bounds every installation has: 200 rows, 5 seconds, a megabyte of rows and 64 KiB for one value.
    pub const FIXED: Limits = Limits {
        max_rows: 200,
        timeout: Duration::from_millis(5_000),
        max_bytes: 1 << 20,
        max_value_bytes: 1 << 16,
    };
}

/// Stops a query that runs: told, it interrupts the connection, which stops it at the VM's next instruction.
#[derive(Default)]
pub struct Cancel {
    told: AtomicBool,
    /// Set when a call of [`PART`] was refused, because the query's time had run out or the query was told to stop.
    part_stopped: AtomicBool,
    handle: Mutex<Option<InterruptHandle>>,
}

impl Cancel {
    /// The query is to stop.
    pub fn tell(&self) {
        self.told.store(true, Ordering::SeqCst);
        // default: a poisoned lock of the interrupt handle is recovered, and the stop is told either way.
        let handle = self.handle.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(handle) = handle.as_ref() {
            handle.interrupt();
        }
    }

    fn told(&self) -> bool {
        self.told.load(Ordering::SeqCst)
    }

    fn part_stopped(&self) -> bool {
        self.part_stopped.load(Ordering::SeqCst)
    }

    /// The connection the query runs on, which is interrupted at once where it was told to stop already.
    fn on(&self, handle: InterruptHandle) {
        // default: a poisoned lock of the interrupt handle is recovered, and a query told to stop already is
        // interrupted.
        let mut held = self.handle.lock().unwrap_or_else(PoisonError::into_inner);
        if self.told() {
            handle.interrupt();
        }
        *held = Some(handle);
    }
}

/// The store as it is open to queries.
#[derive(Clone, Debug)]
struct Open {
    store: PathBuf,
    limits: Limits,
    /// The tables a query may not read.
    hidden: Vec<String>,
    /// The columns a query may not read, each of a table.
    hidden_columns: Vec<(String, String)>,
    /// The description of each table a query may read, by the table's name, as [`DESCRIPTIONS`] holds them.
    descriptions: Arc<Vec<(String, String)>>,
    /// Every table of the schema with its columns, of which [`PART`] reads only those not hidden.
    tables: Arc<Vec<Table>>,
    /// The copy of the tables with no rows that a statement is prepared on to learn what it reads ([`named`]).
    shadow: Arc<Mutex<Option<named::Shadow>>>,
}

/// The tool `query` on this installation: its file in the flow, and the store, which is always open to it.
#[derive(Clone, Debug)]
pub struct Querying {
    words: String,
    texts: BTreeMap<String, String>,
    /// The tables its words list, as [`Tool::lists`] says.
    lists: Vec<String>,
    schema: String,
    open: Open,
}

impl Querying {
    /// The tool as the flow's file for it says, on the store in this data directory, which `schema` describes, held to
    /// `limits`. What the agents may not see is what the schema's comments mark hidden. Without the tool's file nothing
    /// is told, and nothing is said of an answer.
    pub fn new(limits: Limits, tool: Option<&Tool>, data: &Path, schema: &str) -> Self {
        let all = tables(schema);
        let hidden_columns: Vec<(String, String)> = (all.iter())
            .flat_map(|t| {
                t.columns
                    .iter()
                    .filter(|c| c.hidden())
                    .map(|c| (t.name.clone(), c.name.clone()))
            })
            .collect();
        let hidden: Vec<String> = all.iter().filter(|t| t.hidden()).map(|t| t.name.clone()).collect();
        // default: with no file for the tool no texts or words are told, which is the documented meaning of none.
        let texts: BTreeMap<String, String> = tool.map(|t| t.texts.clone()).unwrap_or_default();
        let descriptions = Arc::new(descriptions(schema, &texts));
        Querying {
            // default: with no file for the tool no texts or words are told, which is the documented meaning of none.
            words: tool.map(|t| t.words.clone()).unwrap_or_default(),
            texts,
            // default: with no file for the tool nothing is told, so no table is named.
            lists: tool.map(|t| t.lists.clone()).unwrap_or_default(),
            schema: schema.to_string(),
            open: Open {
                store: data.join(store::FILE),
                limits,
                hidden,
                hidden_columns,
                descriptions,
                tables: Arc::new(all),
                shadow: Arc::default(),
            },
        }
    }

    /// What fills `{store}` in the tool's words: the schema's opening and each table with its columns' names, as the
    /// schema's comments say of the store. What a table is is read by a query of [`DESCRIPTIONS`].
    pub fn store(&self) -> String {
        listed(&self.schema, &self.texts, &self.lists)
    }

    /// The tool's words, `{store}` filled.
    pub fn words(&self) -> String {
        fill(&self.words, &[("store", &self.store())])
    }

    fn text(&self, name: &str, slots: &[(&str, &str)]) -> String {
        // default: every text the engine says is required to be in the tool's file, so none is missing where the file
        // is.
        fill(self.texts.get(name).map_or("", String::as_str), slots)
    }

    /// What is said where the query could not be run at all, which the library's own text is never.
    pub fn unavailable(&self) -> Answered {
        Answered::failed(self.text("unavailable", &[]), "{}".to_string())
    }

    /// The answer to a request, as `{"sql": "..."}`. It blocks while the query runs, within its time limit, or until
    /// `cancel` is told.
    pub fn answer(&self, input: &str, cancel: &Arc<Cancel>) -> Answered {
        let open = &self.open;
        let unreadable = || Answered::failed(self.text("unreadable", &[]), "{}".to_string());
        let sql = match serde_json::from_str::<Value>(input) {
            Ok(Value::Object(request)) => match request.get("sql") {
                Some(Value::String(sql)) => sql.clone(),
                _ => return unreadable(),
            },
            // default: a request that is not an object with a text `sql` is answered with the "unreadable" words to the
            // agent.
            _ => return unreadable(),
        };
        let reads = Arc::new(Mutex::new(Reads::default()));
        let answer = run(open, &sql, cancel, &reads);
        // default: a poisoned lock holds what was noted before, which is kept as it is.
        let reads = reads.lock().unwrap_or_else(PoisonError::into_inner).json();
        let error = match answer {
            Ok(result) => {
                return Answered {
                    text: result.to_string(),
                    outcome: work::QueryOutcome { failed: false, reads },
                };
            }
            Err(Failed::Timeout) => self.text("timeout", &[("ms", &open.limits.timeout.as_millis().to_string())]),
            Err(Failed::Store) => self.text("unavailable", &[]),
            Err(Failed::Row) => self.text("row_too_long", &[("bytes", &open.limits.max_bytes.to_string())]),
            Err(Failed::TooBig) => self.text("too_big", &[("bytes", &open.limits.max_value_bytes.to_string())]),
            Err(Failed::Sql(why)) => self.text("error", &[("why", &why)]),
        };
        Answered::failed(error, reads)
    }

    /// What a message gives of a result: the result, or where it is longer than the tool's file says a message gives,
    /// the first of its rows that fit with the size of the whole and the query that reads the rest. Where the first
    /// row alone does not fit, it is given with its long values shortened, so that the rest is the query from the
    /// row after it and each cut makes progress. `file` is the file that holds the whole result.
    pub fn cut(result: &str, input: &str, given_bytes: usize, file: &str) -> String {
        if result.len() <= given_bytes {
            return result.to_string();
        }
        // default: a result or request that cannot be cut is given whole, which is more and not less, and both are the
        // engine's own well-formed JSON.
        let Ok(Value::Object(mut whole)) = serde_json::from_str::<Value>(result) else {
            return result.to_string();
        };
        let Some(Value::Array(rows)) = whole.remove("rows") else {
            return result.to_string();
        };
        // default: a result or request that cannot be cut is given whole, which is more and not less, and both are the
        // engine's own well-formed JSON.
        let Some(sql) = (serde_json::from_str::<Value>(input).ok()).and_then(|r| r["sql"].as_str().map(str::to_string))
        else {
            return result.to_string();
        };
        let mut room = given_bytes;
        let mut first: Vec<Value> = (rows.iter())
            .take_while(|row| {
                let size = row.to_string().len() + 1;
                let fits = size <= room;
                room = room.saturating_sub(size);
                fits
            })
            .cloned()
            .collect();
        let trimmed = first.is_empty() && !rows.is_empty();
        if trimmed {
            first.push(shortened(&rows[0], given_bytes));
        }
        let count = first.len();
        let mut cut = json!({ "count": count, "bytes": result.len(), "file": file, "rest": rest(&sql, count) });
        if trimmed {
            cut["trimmed"] = json!(true);
        }
        json!({ "rows": first, "cut": cut }).to_string()
    }
}

/// A row with each of its strings no longer than its share of these bytes, at least a few characters.
fn shortened(row: &Value, bytes: usize) -> Value {
    let Value::Object(fields) = row else {
        return row.clone();
    };
    let share = (bytes / fields.len().max(1)).saturating_sub(32).max(16);
    let short = |text: &str| {
        let mut end = share.min(text.len());
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text[..end].to_string()
    };
    let cut: Map<String, Value> = (fields.iter())
        .map(|(name, value)| match value {
            Value::String(text) => (short(name), Value::String(short(text))),
            other => (short(name), other.clone()),
        })
        .collect();
    Value::Object(cut)
}

/// Why a query gave no rows.
enum Failed {
    Timeout,
    /// The store could not be read: not the query's fault, and not the library's words to tell.
    Store,
    /// A row was longer than the bytes a result is kept with.
    Row,
    /// A value, read or made, was longer than the bytes a value may be: SQLite gives one code for both.
    TooBig,
    /// The SQL's own failure, in SQLite's words.
    Sql(String),
}

/// The query that reads the rows of this one from this many on.
fn rest(sql: &str, from: usize) -> String {
    format!("SELECT * FROM (\n{}\n) LIMIT -1 OFFSET {from}", statement(sql))
}

/// The text of a statement without what follows its last token: the whitespace, the semicolons and the comments there,
/// so that it can stand in a subquery.
fn statement(sql: &str) -> &str {
    let b = sql.as_bytes();
    let (mut at, mut end) = (0, 0);
    while at < b.len() {
        let next = b.get(at + 1).copied();
        match b[at] {
            quote @ (b'\'' | b'"' | b'`') => {
                at += 1;
                while at < b.len() {
                    if b[at] == quote {
                        if next_is(b, at + 1, quote) {
                            at += 2;
                            continue;
                        }
                        break;
                    }
                    at += 1;
                }
                at += 1;
                end = at.min(b.len());
            }
            b'[' => {
                while at < b.len() && b[at] != b']' {
                    at += 1;
                }
                at += 1;
                end = at.min(b.len());
            }
            b'-' if next == Some(b'-') => {
                while at < b.len() && b[at] != b'\n' {
                    at += 1;
                }
            }
            b'/' if next == Some(b'*') => {
                at += 2;
                while at < b.len() && !(b[at] == b'*' && next_is(b, at + 1, b'/')) {
                    at += 1;
                }
                at += 2;
            }
            b';' => at += 1,
            c if c.is_ascii_whitespace() => at += 1,
            _ => {
                at += 1;
                end = at;
            }
        }
    }
    sql[..end].trim_start()
}

fn next_is(b: &[u8], at: usize, byte: u8) -> bool {
    b.get(at) == Some(&byte)
}

/// The store's file opened read-only as SQLite opens a file, waiting as long as a query may for a lock.
fn read_only_file(open: &Open) -> rusqlite::Result<Connection> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = Connection::open_with_flags(&open.store, flags)?;
    conn.busy_timeout(open.limits.timeout)?;
    Ok(conn)
}

/// The store's file opened for a query, read-only as SQLite opens a file, with the temporary table [`DESCRIPTIONS`] made
/// and filled, and then with `query_only` on, which refuses every write by itself, the table's too; with nothing
/// attached, and no value longer than the bytes a value may be.
fn open_read_only(open: &Open) -> rusqlite::Result<Connection> {
    let conn = read_only_file(open)?;
    keep_descriptions(&conn, &open.descriptions)?;
    conn.pragma_update(None, "query_only", true)?;
    conn.set_limit(Limit::SQLITE_LIMIT_ATTACHED, 0)?;
    // default: a value limit larger than an i32 is clamped to the most SQLite takes.
    let value = i32::try_from(open.limits.max_value_bytes).unwrap_or(i32::MAX);
    conn.set_limit(Limit::SQLITE_LIMIT_LENGTH, value)?;
    // A pattern of LIKE and GLOB costs the length of the text it is matched to for every character of itself.
    conn.set_limit(Limit::SQLITE_LIMIT_LIKE_PATTERN_LENGTH, 100)?;
    Ok(conn)
}

/// Makes the temporary table [`DESCRIPTIONS`] on the connection and fills it with each table's description.
fn keep_descriptions(conn: &Connection, descriptions: &[(String, String)]) -> rusqlite::Result<()> {
    conn.execute_batch(&format!(
        "CREATE TEMP TABLE {DESCRIPTIONS} (name TEXT PRIMARY KEY, description TEXT NOT NULL)"
    ))?;
    let tx = conn.unchecked_transaction()?;
    {
        let mut insert = tx.prepare(&format!(
            "INSERT INTO {DESCRIPTIONS} (name, description) VALUES (?1, ?2)"
        ))?;
        for (name, description) in descriptions {
            insert.execute((name, description))?;
        }
    }
    tx.commit()
}

/// The connection of a query: [`open_read_only`], and an authorizer that allows only a select, the reading of what is
/// not hidden from agents, and functions; and the time and the stop the query is held to.
fn connect(open: &Open, cancel: &Arc<Cancel>, reads: &Arc<Mutex<Reads>>) -> rusqlite::Result<Connection> {
    let mut conn = open_read_only(open)?;
    let (hidden, hidden_columns) = (open.hidden.clone(), open.hidden_columns.clone());
    conn.authorizer(Some(move |ctx: AuthContext<'_>| match ctx.action {
        AuthAction::Select | AuthAction::Recursive | AuthAction::Function { .. } => Authorization::Allow,
        AuthAction::Read {
            table_name,
            column_name,
        } => {
            let is = |name: &str, other: &str| name.eq_ignore_ascii_case(other);
            let refused = table_name.starts_with("sqlite_")
                || hidden.iter().any(|h| is(h, table_name))
                || hidden_columns
                    .iter()
                    .any(|(t, c)| is(t, table_name) && is(c, column_name));
            if refused {
                Authorization::Deny
            } else {
                Authorization::Allow
            }
        }
        _ => Authorization::Deny,
    }))?;
    let (deadline, told) = (Instant::now() + open.limits.timeout, cancel.clone());
    conn.progress_handler(1000, Some(move || Instant::now() > deadline || told.told()))?;
    cancel.on(conn.get_interrupt_handle());
    register_part(&conn, open, deadline, cancel, reads)?;
    Ok(conn)
}

/// Makes the function [`PART`] on the connection of a query. A value longer than the bytes a value may be cannot be read
/// by the query's own connection, whose bound holds the cost of every function however its value is made; so the
/// function reads it on a connection of its own with no such bound, opened at its first call and kept for the query's
/// later calls. That connection runs only the one statement the function makes, of a column the schema does not hide: a
/// lookup by row id whose cost is that of reading one value (about 8 ms for 16 MiB, measured in
/// `research/query-value-read-measured.md`). So it has no authorizer, which the names checked against the schema and
/// the fixed statement make needless, and no progress handler: the statement is 35 VM instructions, and a handler that
/// runs every 1000 is never called in it. It is held to the query's time at its edges instead: a call made after the
/// query's time or after the query was told to stop is refused, and the query is then answered as stopped, and the
/// connection waits for a lock no longer than the time that is left.
fn register_part(
    conn: &Connection,
    open: &Open,
    deadline: Instant,
    cancel: &Arc<Cancel>,
    reads: &Arc<Mutex<Reads>>,
) -> rusqlite::Result<()> {
    let (open, cancel, noted) = (open.clone(), cancel.clone(), reads.clone());
    let wide: Mutex<Option<Connection>> = Mutex::new(None);
    conn.create_scalar_function(PART, 5, FunctionFlags::SQLITE_UTF8, move |ctx| {
        let (table, column): (String, String) = (ctx.get(0)?, ctx.get(1)?);
        let (rowid, from, length): (i64, i64, i64) = (ctx.get(2)?, ctx.get(3)?, ctx.get(4)?);
        if Instant::now() >= deadline || cancel.told() {
            cancel.part_stopped.store(true, Ordering::SeqCst);
            return Err(rusqlite::Error::UserFunctionError("The query was stopped.".into()));
        }
        // default: a poisoned lock holds what was noted before, which is added to as it is.
        (noted.lock().unwrap_or_else(PoisonError::into_inner)).note(&open.tables, &table, &column);
        // default: a poisoned lock holds the connection, or none, and either is used as it is.
        let mut kept = wide.lock().unwrap_or_else(PoisonError::into_inner);
        let opened = match kept.take() {
            Some(conn) => Ok(conn),
            None => open_wide(&open, deadline),
        };
        let part = opened.and_then(|conn| {
            let part = read_part(&open, &conn, &table, &column, [rowid, from, length]);
            *kept = Some(conn);
            part
        });
        part.map_err(|why| rusqlite::Error::UserFunctionError(why.into()))
    })
}

/// The connection [`PART`] reads on: the store's file read-only, with no bound on the length of a value, and no
/// attached file, waiting for a lock no longer than until `deadline`.
fn open_wide(open: &Open, deadline: Instant) -> Result<Connection, String> {
    let wide = || -> rusqlite::Result<Connection> {
        let conn = read_only_file(open)?;
        conn.busy_timeout(deadline.saturating_duration_since(Instant::now()))?;
        conn.pragma_update(None, "query_only", true)?;
        conn.set_limit(Limit::SQLITE_LIMIT_ATTACHED, 0)?;
        conn.set_limit(Limit::SQLITE_LIMIT_LENGTH, i32::MAX)?;
        Ok(conn)
    };
    wide().map_err(|e| e.to_string())
}

/// The part of a value that [`PART`] gives: its `from`th character on, as many as `length`, as `substr` counts them;
/// none where the row is not there. `at` is the row's id, `from` and `length`.
fn read_part(
    open: &Open,
    conn: &Connection,
    table: &str,
    column: &str,
    at: [i64; 3],
) -> Result<Option<String>, String> {
    let readable = (open.tables.iter())
        .filter(|t| t.name == table && !t.view && !t.hidden())
        .any(|t| t.columns.iter().any(|c| c.name == column && !c.hidden()));
    if !readable {
        // The names are given as escaped text: a NUL in one would end the error's text in SQLite, and the agent would be
        // told no reason.
        return Err(format!("{table:?}.{column:?} is no column that can be read."));
    }
    let [rowid, from, length] = at;
    let sql = format!("SELECT substr(\"{column}\", ?1, ?2) FROM \"{table}\" WHERE rowid = ?3");
    let mut statement = conn.prepare_cached(&sql).map_err(|e| e.to_string())?;
    let found = statement.query_row((from, length, rowid), |row| row.get::<_, Option<String>>(0));
    found.optional().map(Option::flatten).map_err(|e| e.to_string())
}

/// Why a failure of the library is the query's or not: only SQL's own failures are told in SQLite's words.
fn failed(error: rusqlite::Error) -> Failed {
    let Some(code) = error.sqlite_error_code() else {
        return Failed::Sql(error.to_string());
    };
    match code {
        ErrorCode::OperationInterrupted => Failed::Timeout,
        ErrorCode::CannotOpen
        | ErrorCode::SystemIoFailure
        | ErrorCode::DatabaseBusy
        | ErrorCode::DatabaseLocked
        | ErrorCode::DatabaseCorrupt
        | ErrorCode::NotADatabase
        | ErrorCode::DiskFull
        | ErrorCode::OutOfMemory
        | ErrorCode::NotFound => Failed::Store,
        ErrorCode::TooBig => Failed::TooBig,
        _ => Failed::Sql(error.to_string()),
    }
}

/// Runs the query and gives its rows within the bounds. Where a call of [`PART`] was refused, the query failed with its
/// error, whatever code SQLite gives it: it is the query's own time that ran out, or the stop it was told.
fn run(open: &Open, sql: &str, cancel: &Arc<Cancel>, reads: &Arc<Mutex<Reads>>) -> Result<Value, Failed> {
    match rows_of(open, sql, cancel, reads) {
        Err(_) if cancel.part_stopped() => Err(Failed::Timeout),
        other => other,
    }
}

fn rows_of(open: &Open, sql: &str, cancel: &Arc<Cancel>, reads: &Arc<Mutex<Reads>>) -> Result<Value, Failed> {
    // Whatever goes wrong in opening the connection is not the query's.
    let conn = connect(open, cancel, reads).map_err(|_| Failed::Store)?;
    // Learnt before the statement is prepared, so that what a refused query names is kept too.
    let read = named::read(open, sql, reads);
    let mut statement = conn.prepare(sql).map_err(failed)?;
    match read {
        Ok(None) => {}
        // A column a join compares, which the authorizer was not asked of.
        Ok(Some(hidden)) => return Err(Failed::Sql(format!("access to {hidden} is prohibited"))),
        // What it reads cannot be told, so it is not answered: a hidden column it compares would not be refused, and it
        // would be kept as naming less than it does.
        Err(why) => return Err(failed(why)),
    }
    let names = columns(&statement);
    let mut found = statement.query([]).map_err(failed)?;
    let mut rows: Vec<Value> = Vec::new();
    let mut bytes = 0;
    let mut more = false;
    while let Some(row) = found.next().map_err(failed)? {
        let mut object = Map::new();
        let mut size = 2;
        for (at, name) in names.iter().enumerate() {
            let value = json_of(row.get_ref(at).map_err(failed)?);
            size += name.len() + value.to_string().len() + 4;
            // A row is bounded as it is built, so that columns past the bound are not read.
            if size > open.limits.max_bytes {
                return Err(Failed::Row);
            }
            object.insert(name.clone(), value);
        }
        if rows.len() == open.limits.max_rows || bytes + size > open.limits.max_bytes {
            more = true;
            break;
        }
        bytes += size;
        rows.push(Value::Object(object));
    }
    let count = rows.len();
    let mut result = json!({ "rows": rows });
    if more {
        result["cut"] = json!({ "count": count, "rest": rest(sql, count) });
    }
    Ok(result)
}

/// The names of a statement's columns as SQLite names them in a subquery: a name that comes again is followed by `:`
/// and how many of its name came before it, so that the rows of a query and those of the query for its rest are keyed
/// alike.
fn columns(statement: &rusqlite::Statement<'_>) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for name in statement.column_names() {
        let before = names
            .iter()
            .filter(|n| n.as_str() == name || n.strip_prefix(name).is_some_and(|r| r.starts_with(':')))
            .count();
        names.push(if before == 0 {
            name.to_string()
        } else {
            format!("{name}:{before}")
        });
    }
    names
}

fn json_of(value: ValueRef<'_>) -> Value {
    match value {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(i) => json!(i),
        ValueRef::Real(f) => json!(f),
        ValueRef::Text(t) => Value::String(String::from_utf8_lossy(t).into_owned()),
        ValueRef::Blob(b) => {
            let hex: String = b.iter().map(|byte| format!("{byte:02x}")).collect();
            Value::String(format!("x'{hex}'"))
        }
    }
}

#[cfg(test)]
mod tests;
