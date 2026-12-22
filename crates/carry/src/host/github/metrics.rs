//! What a slice of a measurement measured, as the CSV file its run uploads holds it: a header line naming the columns,
//! then one row for each side, round and piece the slice ran. The columns are `side`, one of the sides the declaration
//! names; `round`, a whole number within the slice asked for; `piece`, a name of letters, digits and `_-.,/:=+`;
//! `took`, the seconds the row took by the clock, above zero; and each metric the declaration names, a finite number
//! in every row, above zero where the metric decides for the request. Each round and piece the slice asked for has
//! exactly one row for every side. Other columns may say more of a row, and are kept with the text and in each row's cells.
//!
//! A file that is not so is refused, none of it given (principle nothing-passes-for-normal), and the refusal names
//! every fault found in one pass (principle report-all-at-once), since a file refused costs its author a whole slice.
//! A check is left out only where an earlier one it rests on failed: a file that is absent, not UTF-8 or has no header
//! is that one fault; with a fault of the header no row is read; a line that is no CSV, or has not as many values as
//! the header names, has its values left unread; and what is checked of the rows together (a round and piece without
//! a row of every side, a side written twice, a round or piece asked for that no row holds) is checked only where
//! every line gave a row, its side, round and piece as the contract says and its time and values numbers, since a row
//! left out for one of those would show again as a row missing. Each kind of fault names its first five places and
//! how many more hold it.
//!
//! A value holds no comma, or is quoted as CSV quotes one, a quote inside it doubled; no value spans two lines.

use std::collections::{BTreeMap, BTreeSet};

use flow::agents::{Measurement, Slice};

use super::api::File;
use crate::comparing::Row;

/// What a slice of a measurement measured: the file's lines, without the blank lines at its end, and its rows.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Table {
    pub(super) text: String,
    /// Each row, its metrics' values in the order of the declaration's metrics.
    pub(super) rows: Vec<Row>,
    /// The columns but `side`, `round`, `piece` and `took`, in the file's order.
    pub(super) columns: Vec<String>,
    /// The values of `columns` of each row of `rows`, as a JSON array: a number as the file writes it, else its text.
    pub(super) cells: Vec<String>,
}

/// What the slice asked for, which its file is read against: its rounds and pieces, and the metrics that decide for
/// the request, whose values must be above zero.
pub(super) struct Asked<'a> {
    pub(super) slice: &'a Slice,
    pub(super) deciding: &'a [String],
}

/// The columns every file has besides its metrics.
const COLUMNS: [&str; 4] = ["side", "round", "piece", "took"];

/// How many places of one kind of fault are named; the rest are counted.
const PLACES: usize = 5;

/// The faults of a file, each kind with the places it was found at, in the order each kind was first found.
#[derive(Default)]
struct Faults {
    kinds: Vec<(String, Vec<String>, usize)>,
}

impl Faults {
    fn add(&mut self, what: String, place: String) {
        match self.kinds.iter_mut().find(|(kind, _, _)| *kind == what) {
            Some((_, places, count)) => {
                if places.len() < PLACES {
                    places.push(place);
                }
                *count += 1;
            }
            None => self.kinds.push((what, vec![place], 1)),
        }
    }

    fn is_empty(&self) -> bool {
        self.kinds.is_empty()
    }

    /// Every fault, one kind to a line: what it is, its places, and how many more hold it.
    fn said(&self, file: &str) -> String {
        let lines: Vec<String> = (self.kinds.iter())
            .map(|(what, places, count)| {
                let places: Vec<&str> = places.iter().map(String::as_str).filter(|p| !p.is_empty()).collect();
                let more = match count.saturating_sub(PLACES) {
                    0 => String::new(),
                    more => format!(", and {more} more"),
                };
                match places.is_empty() {
                    true => format!("- {what}"),
                    false => format!("- {what}: {}{more}", places.join("; ")),
                }
            })
            .collect();
        format!(
            "{file} is not as the measurement's contract says:\n{}",
            lines.join("\n")
        )
    }
}

/// Whether a piece's name is one: letters, digits and `_-.,/:=+`, as what the engine gives a workflow of the pieces a
/// slice measures may hold.
fn is_a_piece(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | ',' | '/' | ':' | '=' | '+'))
}

/// The file the measurement's declaration names, among the files of the artifact, read and checked against the slice
/// asked for; or every fault found, as this module's opening says.
pub(super) fn read(files: &[File], measurement: &Measurement, asked: &Asked<'_>) -> Result<Table, String> {
    let file = &measurement.file;
    let Some((_, bytes)) = files.iter().find(|(path, _)| path == file) else {
        let held: Vec<&str> = files.iter().map(|(path, _)| path.as_str()).collect();
        return Err(format!("it holds no file {file}, but {}", held.join(", ")));
    };
    let text = std::str::from_utf8(bytes).map_err(|_| format!("{file} is not UTF-8"))?;
    let text = text.trim_end();
    let mut lines = text.lines().enumerate();
    let header = match lines.next() {
        Some((_, line)) if !line.trim().is_empty() => values(line).map_err(|why| format!("{file}, line 1: {why}"))?,
        _ => return Err(format!("{file} is empty: it has no header line naming its columns")),
    };
    let mut faults = Faults::default();
    for (at, column) in header.iter().enumerate() {
        if header[..at].contains(column) {
            faults.add(format!("its header names a column twice: {column}"), String::new());
        }
    }
    let metrics: Vec<&String> = measurement.metrics.keys().collect();
    let mut at_column = BTreeMap::new();
    for column in COLUMNS.iter().copied().chain(metrics.iter().map(|m| m.as_str())) {
        match header.iter().position(|named| named == column) {
            Some(at) => {
                at_column.insert(column, at);
            }
            None => faults.add(
                format!("it has no column {column}, which every file of a measurement, or its declaration, names"),
                String::new(),
            ),
        }
    }
    if !faults.is_empty() {
        return Err(faults.said(file));
    }
    let column = |name: &str| at_column[name];
    let last = asked.slice.first + asked.slice.rounds - 1;
    let named: BTreeSet<&str> = asked.slice.pieces.iter().map(String::as_str).collect();
    let others: Vec<usize> = (0..header.len())
        .filter(|at| !COLUMNS.contains(&header[*at].as_str()))
        .collect();
    let mut rows = Vec::new();
    let mut cells = Vec::new();
    // Whether every line gave a row, one whose side, round and piece are as the contract says, which the checks of the
    // rows together rest on.
    let mut whole = true;
    for (at, line) in lines {
        let number = at + 1;
        let place = |value: &str| format!("line {number}, {value:?}");
        let row = match values(line) {
            Ok(row) => row,
            Err(why) => {
                faults.add("a line that is no CSV".to_string(), format!("line {number}, {why}"));
                whole = false;
                continue;
            }
        };
        if row.len() != header.len() {
            faults.add(
                format!("a line whose values are not the {} the header names", header.len()),
                format!("line {number}, {} values", row.len()),
            );
            whole = false;
            continue;
        }
        let side = row[column("side")].trim();
        if !measurement.sides.iter().any(|named| named == side) {
            faults.add(format!("a side none of {}", measurement.sides.join(", ")), place(side));
            whole = false;
        }
        let round_text = row[column("round")].trim();
        // default: a round that is no whole number is said so below, and the row is not read further.
        let round = round_text.parse::<u32>().ok();
        let round = round.filter(|round| (asked.slice.first..=last).contains(round));
        if round.is_none() {
            faults.add(
                format!(
                    "a round that is no whole number from {} to {last}, the slice asked for",
                    asked.slice.first
                ),
                place(round_text),
            );
            whole = false;
        }
        let piece = row[column("piece")].trim();
        if !is_a_piece(piece) {
            faults.add(
                "a piece that is no name of letters, digits and `_-.,/:=+`".to_string(),
                place(piece),
            );
            whole = false;
        } else if !named.is_empty() && !named.contains(piece) {
            faults.add(
                format!(
                    "a piece the slice did not ask for, which asked for {}",
                    asked.slice.pieces.join(", ")
                ),
                place(piece),
            );
            whole = false;
        }
        let took_text = row[column("took")].trim();
        let took = took_text.parse::<f64>();
        if !took.as_ref().is_ok_and(|took| took.is_finite() && *took > 0.0) {
            faults.add(
                "a time `took` that is no number of seconds above zero".to_string(),
                place(took_text),
            );
        }
        let mut values = Vec::new();
        for metric in &metrics {
            let value_text = row[column(metric)].trim();
            match value_text.parse::<f64>() {
                Ok(value) if value.is_finite() => {
                    if value <= 0.0 && asked.deciding.contains(metric) {
                        faults.add(
                            format!("a value of {metric} that is not above zero, which a metric that decides must be"),
                            place(value_text),
                        );
                    }
                    values.push(value);
                }
                // default: a value that is no number is said a fault, and the file is refused with it.
                _ => faults.add(format!("a value of {metric} that is no number"), place(value_text)),
            }
        }
        match (round, took) {
            (Some(round), Ok(took)) if values.len() == metrics.len() => {
                cells.push(cells_of(others.iter().map(|at| row[*at].as_str())));
                rows.push(Row {
                    side: side.to_string(),
                    round,
                    piece: piece.to_string(),
                    took,
                    values,
                });
            }
            // default: a row whose round, time or a value is no number is not kept, and the rows are not checked
            // together; each was named a fault above, and the file is refused with it.
            _ => whole = false,
        }
    }
    if whole {
        together(&rows, measurement, asked, &named, &mut faults);
    }
    if !faults.is_empty() {
        return Err(faults.said(file));
    }
    Ok(Table {
        text: text.to_string(),
        rows,
        columns: others.iter().map(|at| header[*at].clone()).collect(),
        cells,
    })
}

/// These values of a row as a JSON array: each a number as written where it is one, else its text.
fn cells_of<'a>(values: impl Iterator<Item = &'a str>) -> String {
    let cells: Vec<String> = values
        .map(|value| match value.trim().parse::<serde_json::Number>() {
            Ok(_) => value.trim().to_string(),
            // default: a value that is no number is kept as its text.
            Err(_) => serde_json::Value::String(value.to_string()).to_string(),
        })
        .collect();
    format!("[{}]", cells.join(","))
}

/// The faults of the rows together, each a line's row whose side, round and piece are as the contract says: a side
/// written twice for one round and piece, a round and piece without a row of every side, and a round or a piece asked
/// for that no row holds; the first slice asks for every piece its rows name.
fn together(rows: &[Row], measurement: &Measurement, asked: &Asked<'_>, named: &BTreeSet<&str>, faults: &mut Faults) {
    let mut held: BTreeMap<(u32, &str), Vec<&str>> = BTreeMap::new();
    for row in rows {
        let sides = held.entry((row.round, row.piece.as_str())).or_default();
        if sides.contains(&row.side.as_str()) {
            faults.add(
                "a side written twice for one round and piece".to_string(),
                format!("round {}, piece {}, side {}", row.round, row.piece, row.side),
            );
        }
        sides.push(row.side.as_str());
    }
    let pieces: BTreeSet<&str> = match named.is_empty() {
        true => rows.iter().map(|row| row.piece.as_str()).collect(),
        false => named.clone(),
    };
    let rounds: BTreeSet<u32> = rows.iter().map(|row| row.round).collect();
    let last = asked.slice.first + asked.slice.rounds - 1;
    for round in asked.slice.first..=last {
        if !rounds.contains(&round) {
            faults.add(
                "a round of the slice that no row holds".to_string(),
                format!("round {round}"),
            );
        }
    }
    if pieces.is_empty() {
        faults.add("no row: the slice measured no piece".to_string(), String::new());
    }
    for piece in &pieces {
        if !rows.iter().any(|row| row.piece == *piece) {
            faults.add(
                "a piece the slice asked for that no row holds".to_string(),
                piece.to_string(),
            );
            continue;
        }
        for round in (asked.slice.first..=last).filter(|round| rounds.contains(round)) {
            // default: a round and piece no row holds has no side, and each side is said missing.
            let sides = held.get(&(round, *piece)).map_or(&[][..], Vec::as_slice);
            let missing: Vec<&str> = (measurement.sides.iter())
                .map(String::as_str)
                .filter(|side| !sides.contains(side))
                .collect();
            if !missing.is_empty() {
                faults.add(
                    "a round and piece without a row of every side".to_string(),
                    format!("round {round}, piece {piece}, no {}", missing.join(" or ")),
                );
            }
        }
    }
}

/// The values of a line of CSV, each unquoted; or why the line is not one.
pub(super) fn values(line: &str) -> Result<Vec<String>, String> {
    let mut values = Vec::new();
    let mut chars = line.chars().peekable();
    loop {
        let mut value = String::new();
        if chars.peek() == Some(&'"') {
            chars.next();
            loop {
                match chars.next() {
                    Some('"') if chars.peek() == Some(&'"') => {
                        chars.next();
                        value.push('"');
                    }
                    Some('"') => break,
                    Some(c) => value.push(c),
                    None => return Err("a quoted value has no closing quote".to_string()),
                }
            }
            match chars.next() {
                None => {
                    values.push(value);
                    return Ok(values);
                }
                Some(',') => {}
                Some(c) => {
                    return Err(format!(
                        "{c:?} follows a quoted value, where a comma or the line's end goes"
                    ));
                }
            }
        } else {
            loop {
                match chars.next() {
                    None => {
                        values.push(value);
                        return Ok(values);
                    }
                    Some(',') => break,
                    Some('"') => return Err("a quote inside a value that is not quoted".to_string()),
                    Some(c) => value.push(c),
                }
            }
        }
        values.push(value);
    }
}

#[cfg(test)]
mod tests;
