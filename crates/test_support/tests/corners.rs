//! The corners of the assertions and of the histories report that `shadow.rs` and the unit tests do not reach: the
//! enclosing fields of a difference at the end of a collection and in a deeply nested value, values equal for
//! `PartialEq` that print differently, operands that are not sized, names the macro uses itself, multi-byte text at
//! every cut, and the hold on the panic hook with many threads and with a catch inside a catch.
//!
//! Each verdict rests on the standard library's macros, which these take the place of (what compiles, what passes, what
//! the first line says), and on what the task asks of the message: it names where the two first differ and the fields
//! that enclose that place, and holds within its bound.

#[macro_use]
extern crate test_support;

use std::panic::{self, AssertUnwindSafe};
use std::thread;

use test_support::{Cases, Panics};

/// What the panic of `f` said.
fn panic_message(f: impl FnOnce()) -> String {
    let caught = panic::catch_unwind(AssertUnwindSafe(f)).expect_err("it failed");
    caught.downcast_ref::<String>().cloned().expect("a message")
}

#[derive(Debug, PartialEq)]
struct Two {
    first: Vec<u32>,
    second: Vec<u32>,
}

fn two(second: u32) -> Two {
    Two {
        first: (0..40).collect(),
        second: (0..second).collect(),
    }
}

#[test]
fn a_collection_that_is_longer_on_the_right_is_said_by_its_field() {
    let said = panic_message(|| assert_eq!(two(40), two(41)));
    assert!(said.len() <= 1_500, "{} bytes", said.len());
    assert!(
        said.contains("second: ["),
        "the field of the collection is not said:\n{said}"
    );
}

#[test]
fn a_collection_that_is_longer_on_the_left_is_said_by_its_field() {
    let said = panic_message(|| assert_eq!(two(41), two(40)));
    assert!(said.len() <= 1_500, "{} bytes", said.len());
    assert!(
        said.contains("second: ["),
        "the field of the collection is not said:\n{said}"
    );
}

#[derive(Debug, PartialEq)]
struct Node {
    next: Option<Box<Node>>,
    tag: &'static str,
}

/// A chain of `depth` nodes above a last node with `tag`: it prints with each level eight columns further in.
fn chain(depth: usize, tag: &'static str) -> Node {
    let mut node = Node { next: None, tag };
    for _ in 0..depth {
        node = Node {
            next: Some(Box::new(node)),
            tag: "link",
        };
    }
    node
}

#[test]
fn a_difference_in_a_deeply_nested_value_says_the_fields_around_it_and_not_only_blanks() {
    // The last node is 40 levels in, more than 300 columns.
    let said = panic_message(|| assert_eq!(chain(40, "leaf-a"), chain(40, "leaf-b")));
    assert!(said.len() <= 1_500, "{} bytes", said.len());
    assert!(
        said.contains("tag: \"leaf-a\"") && said.contains("tag: \"leaf-b\""),
        "{said}"
    );
    let enclosing = said
        .split("inside:")
        .nth(1)
        .and_then(|rest| rest.split("\nleft:").next())
        .expect("the message lists what encloses the difference");
    assert!(
        enclosing.contains("Node {") && enclosing.contains("next: Some("),
        "the enclosing lines show nothing but blanks:\n{said}"
    );
}

/// Equal for `PartialEq` by the key alone, and printing the rest.
#[derive(Debug)]
struct Loose {
    key: u32,
    detail: Vec<String>,
}

impl Loose {
    fn items(&self) -> usize {
        self.detail.len()
    }
}

impl PartialEq for Loose {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}

#[test]
fn values_equal_for_partial_eq_that_print_differently_are_both_said_cut_by_assert_ne() {
    let (left, right) = (
        Loose {
            key: 1,
            detail: (0..3_000).map(|i| format!("left-{i}")).collect(),
        },
        Loose {
            key: 1,
            detail: (0..3_000).map(|i| format!("right-{i}")).collect(),
        },
    );
    assert_eq!(left.items() + right.items(), 6_000);
    let said = panic_message(|| assert_ne!(left, right));
    assert!(said.len() <= 1_500, "{} bytes", said.len());
    assert!(said.starts_with("assertion `left != right` failed\n"), "{said}");
    assert!(
        said.contains("left: Loose {") && said.contains("right: Loose {"),
        "{said}"
    );
    assert!(said.contains("left-0") && said.contains("right-0"), "{said}");
    assert!(said.matches("more bytes cut]").count() == 2, "{said}");
}

#[test]
fn a_number_that_is_not_equal_to_itself_says_that_it_prints_the_same() {
    let (one, other) = (f64::NAN, f64::NAN);
    let said = panic_message(|| assert_eq!(one, other));
    assert!(said.contains("the two print the same but are not equal"), "{said}");
}

#[test]
fn operands_that_are_not_sized_compare_and_fail_as_the_standard_macros_do() {
    let numbers = [1, 2, 3];
    assert_eq!(numbers[..], [1, 2, 3][..]);
    assert_eq!(*"a", *"a");
    assert_ne!(*"a", *"b");
    let said = panic_message(|| assert_eq!(numbers[..], [1, 2, 4][..]));
    assert!(said.starts_with("assertion `left == right` failed\n"), "{said}");
    assert!(said.contains("3,") && said.contains("4,"), "{said}");
}

#[test]
fn a_message_may_name_variables_called_left_and_right() {
    // The macro's own `left` and `right` are not the test's: the message sees the test's.
    let (left, right) = (7, 8);
    let said = panic_message(|| assert_eq!(left, right, "{left} then {right}"));
    assert!(
        said.starts_with("assertion `left == right` failed: 7 then 8\n"),
        "{said}"
    );
    let said = panic_message(|| assert_ne!(left, 7, "{right}"));
    assert!(said.starts_with("assertion `left != right` failed: 8\n"), "{said}");
}

#[test]
fn a_difference_at_the_first_and_at_the_last_character_of_a_huge_line_is_said() {
    let long = |first: char, last: char| format!("{first}{}{last}", "x".repeat(1_000_000));
    let said = panic_message(|| assert_eq!(long('A', 'z'), long('B', 'z')));
    assert!(said.len() <= 1_500, "{} bytes", said.len());
    assert!(said.contains("first difference at line 1, column 2\n"), "{said}");
    assert!(said.contains("\"Axxx") && said.contains("\"Bxxx"), "{said}");
    let said = panic_message(|| assert_eq!(long('A', 'y'), long('A', 'z')));
    assert!(said.len() <= 1_500, "{} bytes", said.len());
    assert!(said.contains("xxxy\"") && said.contains("xxxz\""), "{said}");
}

#[test]
fn multi_byte_text_is_cut_and_windowed_on_characters() {
    // A message of 200,000 bytes of two-byte characters, and a line of 2 MB of them, with the difference past the middle.
    let message = "\u{e9}".repeat(100_000);
    let long = |last: char| format!("{}{last}{}", "\u{e9}".repeat(500_000), "\u{e9}".repeat(499_999));
    let said = panic_message(|| assert_eq!(long('A'), long('B'), "{message}"));
    assert!(said.len() <= 1_500, "{} bytes", said.len());
    assert!(said.contains("more bytes cut]\n"), "{said}");
    assert!(said.contains("first difference at line 1, column 500002"), "{said}");
    assert!(
        said.contains("\u{e9}A\u{e9}") && said.contains("\u{e9}B\u{e9}"),
        "{said}"
    );
}

#[test]
fn a_panic_caught_inside_a_catch_leaves_the_outer_catch_catching() {
    let panics = Panics::hold();
    let outer = panics.catch(|| {
        let inner = panics.catch(|| panic!("inner")).expect_err("the inner panicked");
        assert!(inner.message == "inner", "{}", inner.message);
        assert!(inner.place.contains("corners.rs:"), "{}", inner.place);
        panic!("outer");
    });
    let outer = outer.expect_err("the outer panicked");
    assert!(outer.message == "outer", "{}", outer.message);
    assert!(outer.place.contains("corners.rs:"), "{}", outer.place);
}

#[test]
fn many_threads_catching_many_panics_each_get_their_own_message_and_place() {
    let panics = Panics::hold();
    thread::scope(|scope| {
        for t in 0..8_u32 {
            let panics = &panics;
            scope.spawn(move || {
                for i in 0..150_u32 {
                    let line = line!() + 1;
                    let caught = panics.catch(|| panic!("t{t} i{i}"));
                    let caught = caught.expect_err("it panicked");
                    assert!(caught.message == format!("t{t} i{i}"), "{}", caught.message);
                    assert!(
                        caught.place.ends_with(&format!("corners.rs:{line}")),
                        "{} for {line}",
                        caught.place
                    );
                    assert!(panics.catch(|| i).ok() == Some(i));
                }
            });
        }
    });
}

#[test]
fn a_history_with_no_steps_is_reported_without_steps() {
    let mut cases = Cases::default();
    cases.add(3, "p", "broke at once", Vec::<String>::new());
    let report = cases.report(10).expect("one failed");
    assert!(
        report.starts_with("1 of 10 histories failed, at 1 place:\n"),
        "{report}"
    );
    assert!(report.contains("seed 3, at p:\nbroke at once"), "{report}");
    assert!(!report.contains("the steps of seed"), "{report}");
}

#[test]
fn messages_and_steps_of_multi_byte_text_are_cut_within_the_report_bound() {
    let mut cases = Cases::default();
    for seed in 0..20_u64 {
        let steps: Vec<String> = (0..400).map(|i| format!("{i} {}", "\u{e9}".repeat(300))).collect();
        cases.add(seed, "tests/a.rs:1", &"\u{e9}".repeat(5_000), steps);
    }
    let report = cases.report(20).expect("all failed");
    assert!(report.len() <= 4_000, "{} bytes", report.len());
    assert!(report.contains("the steps of seed 0, the last "), "{report}");
    assert!(report.contains("399 "), "{report}");
}
