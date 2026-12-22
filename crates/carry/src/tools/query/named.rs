//! What a statement names and compares, learnt by preparing it on a copy of the store's tables with no rows, each view
//! among them as a table of its columns, so that a view is named by its own name and nothing it reads inside is. SQLite
//! asks its authorizer of no column that a join by `USING` or `NATURAL` compares, so the columns are read from the
//! program SQLite makes of the statement (`EXPLAIN`), which reads each column it compares. The copy has an index of each
//! name the store has, so that a statement naming one is prepared on it, and an index on nothing a query asks for, so
//! that no statement is answered from it in place of its table.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, PoisonError};

use rusqlite::Connection;
use rusqlite::functions::FunctionFlags;
use rusqlite::hooks::{AuthAction, AuthContext, Authorization};

use super::{Open, PART, Reads, keep_descriptions, read_only_file};

/// The copy of the store's tables with no rows.
#[derive(Debug)]
pub(super) struct Shadow {
    conn: Connection,
    /// Each table by its root page, which the program of a statement opens it by.
    roots: BTreeMap<i64, String>,
    /// The table of each index by the index's root page.
    indexed: BTreeMap<i64, String>,
}

impl Shadow {
    fn new(open: &Open) -> rusqlite::Result<Shadow> {
        let conn = Connection::open_in_memory()?;
        for table in open.tables.iter() {
            let columns: Vec<String> = table.columns.iter().map(|c| format!("\"{}\"", c.name)).collect();
            conn.execute_batch(&format!("CREATE TABLE \"{}\" ({})", table.name, columns.join(", ")))?;
        }
        for (index, table) in indexes_of(open)? {
            let columns = open.tables.iter().find(|t| t.name == table).map(|t| &t.columns);
            if let Some(column) = columns.and_then(|columns| columns.first()) {
                conn.execute_batch(&format!(
                    "CREATE INDEX \"{index}\" ON \"{table}\" (length(\"{}\") * 0)",
                    column.name
                ))?;
            }
        }
        keep_descriptions(&conn, &open.descriptions)?;
        conn.create_scalar_function(PART, 5, FunctionFlags::SQLITE_UTF8, |_| Ok(rusqlite::types::Null))?;
        let roots = roots_of(&conn, "table")?;
        let indexed = roots_of(&conn, "index")?;
        Ok(Shadow { conn, roots, indexed })
    }

    /// Notes in `reads` what the statement names and compares, and gives the first table or column it reads that agents
    /// may not, written `table` or `table.column`.
    fn read(&mut self, open: &Open, sql: &str, reads: &Arc<Mutex<Reads>>) -> rusqlite::Result<Option<String>> {
        let is = |name: &str, other: &str| name.eq_ignore_ascii_case(other);
        // A table named with no column of it, which is noted only where the program opens it: a query's own table of
        // the same name is named so too, and opens none.
        let bare: Arc<Mutex<BTreeSet<String>>> = Arc::default();
        let (tables, noted, seen) = (open.tables.clone(), reads.clone(), bare.clone());
        // SQLite carries some statements out as they are prepared, explained or not, as a pragma that sets a limit of
        // the whole process: only what the query's own connection allows is prepared here.
        self.conn
            .authorizer(Some(move |ctx: AuthContext<'_>| match ctx.action {
                AuthAction::Select | AuthAction::Recursive | AuthAction::Function { .. } => Authorization::Allow,
                AuthAction::Read {
                    table_name,
                    column_name,
                } => {
                    if column_name.is_empty() {
                        // default: a poisoned lock holds what was noted before, which is added to as it is.
                        (seen.lock().unwrap_or_else(PoisonError::into_inner)).insert(table_name.to_ascii_lowercase());
                    } else {
                        // default: a poisoned lock holds what was noted before, which is added to as it is.
                        (noted.lock().unwrap_or_else(PoisonError::into_inner)).note(&tables, table_name, column_name);
                    }
                    Authorization::Allow
                }
                _ => Authorization::Deny,
            }))?;
        let mut statement = self.conn.prepare(&format!("EXPLAIN {}", explained(sql)))?;
        let mut program = statement.query([])?;
        let mut cursors: BTreeMap<i64, &String> = BTreeMap::new();
        let mut opened: BTreeSet<String> = BTreeSet::new();
        let mut hidden = None;
        let hides = |table: &str| open.hidden.iter().any(|h| is(h, table));
        while let Some(step) = program.next()? {
            let opcode: String = step.get(1)?;
            let (p1, p2, p3): (i64, i64, i64) = (step.get(2)?, step.get(3)?, step.get(4)?);
            // Database 0 is the store's tables; the temporary one of the descriptions hides nothing.
            if opcode == "OpenRead" && p3 == 0 {
                if let Some(table) = self.roots.get(&p2) {
                    cursors.insert(p1, table);
                    opened.insert(table.to_ascii_lowercase());
                    if hidden.is_none() && hides(table) {
                        hidden = Some(table.clone());
                    }
                } else if let Some(table) = self.indexed.get(&p2) {
                    // An index holds no column a query reads: its table is opened by it where the query names it.
                    opened.insert(table.to_ascii_lowercase());
                    if hidden.is_none() && hides(table) {
                        hidden = Some(table.clone());
                    }
                }
            } else if opcode == "Column" {
                let read = cursors.get(&p1).and_then(|name| {
                    let table = open.tables.iter().find(|t| t.name == **name)?;
                    // default: a number that is no place among the columns names no column, as a rowid's does.
                    let column = table.columns.get(usize::try_from(p2).ok()?)?;
                    Some((&table.name, &column.name))
                });
                if let Some((table, column)) = read {
                    // default: a poisoned lock holds what was noted before, which is added to as it is.
                    (reads.lock().unwrap_or_else(PoisonError::into_inner)).note(&open.tables, table, column);
                    if hidden.is_none() && open.hidden_columns.iter().any(|(t, c)| is(t, table) && is(c, column)) {
                        hidden = Some(format!("{table}.{column}"));
                    }
                }
            }
        }
        // default: a poisoned lock holds what was noted before, which is read as it is.
        let bare = bare.lock().unwrap_or_else(PoisonError::into_inner);
        for table in bare.intersection(&opened) {
            // default: a poisoned lock holds what was noted before, which is added to as it is.
            (reads.lock().unwrap_or_else(PoisonError::into_inner)).note(&open.tables, table, "");
        }
        Ok(hidden)
    }
}

/// [`Shadow::read`] of the copy the open store keeps, made at its first query.
pub(super) fn read(open: &Open, sql: &str, reads: &Arc<Mutex<Reads>>) -> rusqlite::Result<Option<String>> {
    // default: a poisoned lock holds the copy, or none, and either is used as it is: each use sets its own authorizer.
    let mut kept = open.shadow.lock().unwrap_or_else(PoisonError::into_inner);
    let mut shadow = match kept.take() {
        Some(shadow) => shadow,
        None => Shadow::new(open)?,
    };
    let read = shadow.read(open, sql, reads);
    *kept = Some(shadow);
    read
}

/// The indexes the store has that were made by a statement, each with its table.
fn indexes_of(open: &Open) -> rusqlite::Result<Vec<(String, String)>> {
    let store = read_only_file(open)?;
    let mut listed =
        store.prepare("SELECT name, tbl_name FROM sqlite_schema WHERE type = 'index' AND sql IS NOT NULL")?;
    let rows = listed.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    rows.collect()
}

/// The name of each table of this kind of the schema's objects, `table` or `index`, by its root page.
fn roots_of(conn: &Connection, kind: &str) -> rusqlite::Result<BTreeMap<i64, String>> {
    let mut listed = conn.prepare("SELECT rootpage, tbl_name FROM sqlite_schema WHERE type = ?1")?;
    let rows = listed.query_map([kind], |row| Ok((row.get(0)?, row.get(1)?)))?;
    rows.collect()
}

/// The statement as it is explained: without what SQLite lets stand before it, which after `EXPLAIN` is no statement:
/// spaces, comments and semicolons, and an `EXPLAIN` or `EXPLAIN QUERY PLAN` of its own.
// external-format(plan): SQLite's `EXPLAIN QUERY PLAN`
fn explained(sql: &str) -> &str {
    let mut rest = sql;
    loop {
        rest = rest.trim_start_matches(|c: char| c.is_ascii_whitespace() || c == ';');
        if let Some(comment) = rest.strip_prefix("--") {
            // default: a comment that no line ends is the rest of the text.
            rest = comment.split_once('\n').map_or("", |(_, after)| after);
        } else if let Some(comment) = rest.strip_prefix("/*") {
            // default: a comment that nothing closes is the rest of the text.
            rest = comment.split_once("*/").map_or("", |(_, after)| after);
        } else if let Some(after) = ["explain", "query", "plan"].iter().find_map(|word| keyword(rest, word)) {
            rest = after;
        } else {
            return rest;
        }
    }
}

/// What follows this word where the text begins with it as a word of its own, in any case.
fn keyword<'a>(text: &'a str, word: &str) -> Option<&'a str> {
    let (first, after) = text.split_at_checked(word.len())?;
    let longer = after.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_');
    (first.eq_ignore_ascii_case(word) && !longer).then_some(after)
}
