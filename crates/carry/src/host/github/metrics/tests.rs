use std::collections::BTreeMap;

use flow::agents::Resolution;

use super::*;

/// A measurement whose run writes `compare.csv`: the sides `base` (the reference), `twin` and `head`, the requests a
/// second deciding to 2 in a hundred and the 99th percentile reported.
fn compare() -> Measurement {
    let pairs = |pairs: &[(&str, &str)]| -> BTreeMap<String, String> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    };
    Measurement {
        about: "the commit's image against where its change began".to_string(),
        workflow: "redis-bench.yml".to_string(),
        runners: vec!["14900k".to_string()],
        too_long: "1h".to_string(),
        slice_rounds: None,
        sides: vec!["base".to_string(), "twin".to_string(), "head".to_string()],
        reference: "base".to_string(),
        twin: "twin".to_string(),
        resolution: BTreeMap::from([("rps".to_string(), Resolution(0.02))]),
        inputs: pairs(&[
            ("call", "{call}"),
            ("commit", "{commit}"),
            ("slice", "{first} {rounds} {pieces}"),
        ]),
        open: Vec::new(),
        artifact: "measurement".to_string(),
        file: "compare.csv".to_string(),
        metrics: pairs(&[("rps", "requests/s"), ("p99_ms", "ms")]),
        cores: None,
    }
}

fn files(text: &str) -> Vec<File> {
    vec![
        ("host.txt".to_string(), b"kernel".to_vec()),
        ("compare.csv".to_string(), text.as_bytes().to_vec()),
    ]
}

/// The first slice: rounds 1 and 2 here, of every piece.
fn first() -> Slice {
    Slice {
        first: 1,
        rounds: 2,
        pieces: Vec::new(),
    }
}

fn read_as(text: &str, slice: &Slice) -> Result<Table, String> {
    let deciding = ["rps".to_string()];
    read(
        &files(text),
        &compare(),
        &Asked {
            slice,
            deciding: &deciding,
        },
    )
}

/// The header of the files below, with a column of its own beside the contract's.
const HEADER: &str = "side,round,piece,took,cpus,rps,p99_ms\n";

/// Rows of every side for the rounds and pieces, each round's requests a second those given.
fn rows(rounds: std::ops::RangeInclusive<u32>, pieces: &[&str]) -> String {
    let mut text = String::new();
    for round in rounds {
        for piece in pieces {
            for side in ["base", "twin", "head"] {
                text.push_str(&format!("{side},{round},\"{piece}\",2.5,2,150000,0.31\n"));
            }
        }
    }
    text
}

// A file of a row of every side for each round and piece of the slice is read into rows, its metrics in the order of
// the declaration's (`p99_ms` before `rps`), a column of its own kept with the text and in the row's cells, a number as written where it is one; a later slice that names its
// pieces is read against them, and a piece with a comma in its name, quoted as CSV quotes one, is a name. Under a
// millisecond; the one test of a file read whole.
#[test]
fn a_file_of_every_side_for_each_round_and_piece_of_the_slice_is_read_into_rows() {
    let text = format!("{HEADER}{}\n\n", rows(1..=2, &["set,16", "get"]));
    let table = read_as(&text, &first()).expect("read");
    assert_eq!(table.text, text.trim_end());
    assert_eq!(table.rows.len(), 2 * 2 * 3);
    assert_eq!(
        table.rows[0],
        Row {
            side: "base".to_string(),
            round: 1,
            piece: "set,16".to_string(),
            took: 2.5,
            values: vec![0.31, 150000.0],
        }
    );
    assert_eq!(table.columns, ["cpus", "rps", "p99_ms"]);
    assert_eq!(table.cells.len(), table.rows.len());
    assert_eq!(table.cells[0], "[2,150000,0.31]");
    let noted = format!("{HEADER}{}", rows(1..=2, &["get"])).replace(",2.5,2,", ",2.5,a \"b,");
    let noted = read_as(&noted, &first());
    assert!(
        noted.is_err(),
        "a quote inside a value that is not quoted is refused: {noted:?}"
    );
    let noted = format!("{HEADER}{}", rows(1..=2, &["get"])).replace(",2.5,2,", ",2.5,02,");
    assert_eq!(
        read_as(&noted, &first()).expect("read").cells[0],
        r#"["02",150000,0.31]"#
    );
    let later = Slice {
        first: 3,
        rounds: 2,
        pieces: vec!["get".to_string()],
    };
    let table = read_as(&format!("{HEADER}{}", rows(3..=4, &["get"])), &later).expect("read");
    assert_eq!(table.rows.len(), 2 * 3);
}

// A file that is not as the contract says is refused, saying where and why, and none of it is given: none in the
// artifact, empty, a column missing, a side not declared, a round outside the slice, a piece the slice did not ask
// for, a round and piece without a row of every side, a side written twice for one round and piece, a round or a piece
// asked for that no row holds, `took` not above zero, a metric that is no number, a deciding metric not above zero,
// and a quote left open. Under a millisecond; the one test of each kind of fault.
#[test]
fn a_file_that_is_not_as_the_contract_says_is_refused_saying_where_and_why() {
    let refused = |text: &str, slice: &Slice| read_as(text, slice).expect_err(text);
    let good = rows(1..=2, &["set"]);
    assert_eq!(
        read(
            &[("host.txt".to_string(), Vec::new())],
            &compare(),
            &Asked {
                slice: &first(),
                deciding: &[],
            }
        )
        .expect_err("no file"),
        "it holds no file compare.csv, but host.txt"
    );
    assert!(refused("", &first()).contains("compare.csv is empty"));
    let said = refused(&format!("side,round,piece,rps,p99_ms\n{good}"), &first());
    assert!(said.contains("- it has no column took"), "{said}");
    let said = refused(&format!("{HEADER}{}", good.replacen("head,", "tail,", 1)), &first());
    assert!(
        said.contains("- a side none of base, twin, head: line 4, \"tail\""),
        "{said}"
    );
    let said = refused(&format!("{HEADER}{good}{}", rows(3..=3, &["set"])), &first());
    assert!(
        said.contains("- a round that is no whole number from 1 to 2, the slice asked for: line 8, \"3\""),
        "{said}"
    );
    let later = Slice {
        first: 1,
        rounds: 2,
        pieces: vec!["set".to_string()],
    };
    let said = refused(&format!("{HEADER}{}", rows(1..=2, &["set", "get"])), &later);
    assert!(
        said.contains("- a piece the slice did not ask for, which asked for set: line 5, \"get\""),
        "{said}"
    );
    let both = Slice {
        pieces: vec!["set".to_string(), "get".to_string()],
        ..later
    };
    let said = refused(&format!("{HEADER}{good}"), &both);
    assert!(
        said.contains("- a piece the slice asked for that no row holds: get"),
        "{said}"
    );
    let lines: Vec<&str> = good.lines().collect();
    let said = refused(&format!("{HEADER}{}\n", lines[..5].join("\n")), &first());
    assert!(
        said.contains("- a round and piece without a row of every side: round 2, piece set, no head"),
        "{said}"
    );
    let said = refused(&format!("{HEADER}{good}{}\n", lines[0]), &first());
    assert!(
        said.contains("- a side written twice for one round and piece: round 1, piece set, side base"),
        "{said}"
    );
    let said = refused(&format!("{HEADER}{}", rows(1..=1, &["set"])), &first());
    assert!(
        said.contains("- a round of the slice that no row holds: round 2"),
        "{said}"
    );
    let said = refused(&format!("{HEADER}{}", good.replacen(",2.5,", ",0,", 1)), &first());
    assert!(
        said.contains("- a time `took` that is no number of seconds above zero: line 2, \"0\""),
        "{said}"
    );
    let said = refused(&format!("{HEADER}{}", good.replacen(",0.31", ",fast", 1)), &first());
    assert!(
        said.contains("- a value of p99_ms that is no number: line 2, \"fast\""),
        "{said}"
    );
    let said = refused(&format!("{HEADER}{}", good.replacen(",150000,", ",0,", 1)), &first());
    assert!(
        said.contains("- a value of rps that is not above zero, which a metric that decides must be: line 2, \"0\""),
        "{said}"
    );
    // A metric that only reports may be zero.
    assert!(read_as(&format!("{HEADER}{}", good.replace(",0.31", ",0")), &first()).is_ok());
    let said = refused(&format!("{HEADER}{}\"base,1\n", good), &first());
    assert!(
        said.contains("- a line that is no CSV: line 8, a quoted value has no closing quote"),
        "{said}"
    );
    assert!(
        read(
            &[("compare.csv".to_string(), vec![0xff])],
            &compare(),
            &Asked {
                slice: &first(),
                deciding: &[],
            }
        )
        .expect_err("bytes")
        .contains("not UTF-8")
    );
}

// A file's refusal names every fault found, in one pass, as a file refused costs a whole slice: faults of two rows are
// both named, each with its line; two columns missing are both named and no row is read; a fault every row holds is
// named at its first five lines with how many more; and a row whose side is not declared adds no fault of a row
// missing, though its round and piece then lack that side. Under a millisecond; the one test of what a refusal holds.
#[test]
fn a_refusal_names_every_fault_found_and_no_fault_that_rests_on_another() {
    let good = rows(1..=2, &["set"]);
    let both = good
        .replacen("twin,1,", "tail,1,", 1)
        .replacen("head,2,\"set\",2.5", "head,2,\"set\",-1", 1);
    let said = read_as(&format!("{HEADER}{both}"), &first()).expect_err("two faults");
    assert!(
        said.contains("- a side none of base, twin, head: line 3, \"tail\""),
        "{said}"
    );
    assert!(
        said.contains("- a time `took` that is no number of seconds above zero: line 7, \"-1\""),
        "{said}"
    );
    assert!(!said.contains("without a row of every side"), "{said}");
    let said = read_as(&format!("side,round,piece,rps\n{good}"), &first()).expect_err("columns");
    assert!(said.contains("- it has no column took"), "{said}");
    assert!(said.contains("- it has no column p99_ms"), "{said}");
    assert_eq!(said.lines().count(), 3, "{said}");
    let said = read_as(&format!("{HEADER}{}", good.replace(",0.31", ",slow")), &first()).expect_err("every row");
    assert!(
        said.contains(
            "- a value of p99_ms that is no number: line 2, \"slow\"; line 3, \"slow\"; line 4, \"slow\"; line 5, \
             \"slow\"; line 6, \"slow\", and 1 more"
        ),
        "{said}"
    );
}

// A row left out for a fault of its own, a time `took` or a metric's value that is no number, adds no fault of a row
// missing: what is checked of the rows together rests on every line having given a row, as this module's opening and
// the contract of the file say, so that a refusal names no fault that rests on another (principle report-all-at-once).
// Fails where the rows are checked together after a line gave no row: its round and piece then lack a side, and a file
// whose every row is left out lacks every round and piece. Under a millisecond; the one test of a row left out for its
// time or a value.
#[test]
fn a_row_left_out_for_its_time_or_a_value_adds_no_fault_of_a_row_missing() {
    let good = rows(1..=2, &["set"]);
    let said = read_as(&format!("{HEADER}{}", good.replacen(",2.5,", ",soon,", 1)), &first()).expect_err("took");
    assert!(
        said.contains("- a time `took` that is no number of seconds above zero: line 2, \"soon\""),
        "{said}"
    );
    assert_eq!(said.lines().count(), 2, "one fault alone: {said}");
    let said = read_as(&format!("{HEADER}{}", good.replacen(",0.31", ",fast", 1)), &first()).expect_err("value");
    assert!(
        said.contains("- a value of p99_ms that is no number: line 2, \"fast\""),
        "{said}"
    );
    assert_eq!(said.lines().count(), 2, "one fault alone: {said}");
    let said = read_as(&format!("{HEADER}{}", good.replace(",0.31", ",slow")), &first()).expect_err("every row");
    assert!(
        said.contains("- a value of p99_ms that is no number: line 2, "),
        "{said}"
    );
    assert_eq!(said.lines().count(), 2, "one fault alone: {said}");
}

// The values of a line of CSV: a quoted value may hold a comma and a doubled quote, and a value that is not quoted no
// quote. Microseconds.
#[test]
fn a_line_of_csv_is_its_values_unquoted() {
    assert_eq!(
        values("a,\"b, \"\"c\"\"\",d"),
        Ok(vec!["a".to_string(), "b, \"c\"".to_string(), "d".to_string()])
    );
    assert!(values("a\"b").is_err());
    assert!(values("\"a\"b").is_err());
}
