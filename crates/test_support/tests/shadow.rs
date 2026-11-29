//! The assertions of this crate, taken in as a crate takes them, with `#[macro_use] extern crate`, stand where the
//! standard library's `assert_eq!` and `assert_ne!` stand: a call that names neither path says where two values first
//! differ, and not both values whole.

#[macro_use]
extern crate test_support;

use std::panic::{self, AssertUnwindSafe};

#[derive(Debug, PartialEq)]
struct Row {
    id: u32,
    name: String,
}

#[derive(Debug, PartialEq)]
struct State {
    rows: Vec<Row>,
    label: &'static str,
}

/// A state of `count` rows, four lines each as printed, the name of row `changed` being other than the rest.
fn rows(count: u32, changed: Option<u32>) -> State {
    let rows = (0..count)
        .map(|id| Row {
            id,
            name: if changed == Some(id) {
                "changed".to_string()
            } else {
                format!("r{id}")
            },
        })
        .collect();
    State { rows, label: "state" }
}

/// What the panic of `f` said.
fn panic_message(f: impl FnOnce()) -> String {
    // The hook of the process prints the message; it is only kept out of the output of a passing test.
    let caught = panic::catch_unwind(AssertUnwindSafe(f)).expect_err("it failed");
    caught.downcast_ref::<String>().cloned().expect("a message")
}

#[test]
fn a_failed_comparison_of_a_huge_state_says_where_it_first_differs_within_the_bound() {
    // 25,000 rows are some 100,000 lines printed.
    let (left, right) = (rows(25_000, None), rows(25_000, Some(17_777)));
    let said = panic_message(|| assert_eq!(left, right, "the state after {} steps", 12));
    assert!(said.len() <= 1_500, "{} bytes", said.len());
    assert!(
        said.starts_with("assertion `left == right` failed: the state after 12 steps\n"),
        "{said}"
    );
    // `State {` is line 1, `rows: [` line 2, and each row four lines from line 3: the name is its third.
    assert!(
        said.contains(&format!("first difference at line {}, column 20", 3 + 4 * 17_777 + 2)),
        "{said}"
    );
    assert!(
        said.contains("inside:\n  State {\n      rows: [\n          Row {"),
        "{said}"
    );
    assert!(said.contains("name: \"r17777\","), "{said}");
    assert!(said.contains("name: \"changed\","), "{said}");
}

#[test]
fn a_failed_comparison_of_a_state_with_a_changed_label_says_the_label() {
    let (left, mut right) = (rows(3, None), rows(3, None));
    right.label = "other";
    let said = panic_message(|| assert_eq!(left, right));
    assert!(said.starts_with("assertion `left == right` failed\n"), "{said}");
    assert!(said.contains("label: \"state\","), "{said}");
    assert!(said.contains("label: \"other\","), "{said}");
}

#[test]
fn equal_values_and_values_of_different_types_pass() {
    assert_eq!(rows(3, None), rows(3, None));
    assert_eq!(String::from("a"), "a");
    assert_eq!(vec![1, 2], [1, 2]);
    let (one, two) = (1, 2);
    assert_eq!(one, 1,);
    assert_eq!(two, 2, "never said {}", one);
    assert_ne!(one, two);
    assert_ne!(String::from("a"), "b", "never said");
}

#[test]
fn an_operand_is_evaluated_once() {
    let mut times = 0;
    assert_eq!(
        {
            times += 1;
            times
        },
        1
    );
    assert!(times == 1);
    let mut said_times = 0;
    let said = panic_message(|| {
        assert_ne!(
            {
                said_times += 1;
                5
            },
            5
        )
    });
    assert!(said.contains("both: 5"), "{said}");
    assert!(said_times == 1);
}

#[test]
fn a_failed_assert_ne_says_the_value_cut_and_the_message() {
    // Some 1,600 lines printed, far above the bound; the huge state is the other test's.
    let built = rows(400, None);
    let said = panic_message(|| assert_ne!(built, rows(400, None), "it must change: {}", "x".repeat(2_000)));
    assert!(said.len() <= 1_500, "{} bytes", said.len());
    assert!(
        said.starts_with("assertion `left != right` failed: it must change: xxxxxxxxx"),
        "{said}"
    );
    assert!(said.contains("more bytes cut]"), "{said}");
    assert!(said.contains("both: State {"), "{said}");
}

#[test]
fn the_message_of_the_test_is_cut_to_what_leaves_room_for_the_difference() {
    let said = panic_message(|| assert_eq!(1, 2, "{}", "m".repeat(100_000)));
    assert!(said.len() <= 1_500, "{} bytes", said.len());
    assert!(said.contains("more bytes cut]\n"), "{said}");
    assert!(said.contains("first difference at line 1, column 1"), "{said}");
    assert!(said.contains(" 1 | 1") && said.contains(" 1 | 2"), "{said}");
}

#[test]
fn a_failed_comparison_is_reported_where_it_was_made() {
    // The panic of the standard library's macro is at the call, and this one must be too, not inside this crate.
    let panics = test_support::Panics::hold();
    let line = line!() + 1;
    let caught = panics.catch(|| assert_eq!(1, 2)).expect_err("it failed");
    assert!(caught.place.ends_with(&format!("shadow.rs:{line}")), "{}", caught.place);
}
