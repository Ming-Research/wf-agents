//! What the tests of the other crates share.
//!
//! The assertions `assert_eq!` and `assert_ne!` take the standard library's names and arguments, and say less when they
//! fail: where two values first differ and what is around that place, never both values whole. A crate takes them in
//! with `#[macro_use] extern crate test_support;` at the root of the crate or of each of its tests, which puts them
//! before the standard library's in every module under that root, so no call changes; `clippy.toml` forbids the
//! standard library's, so a root that lacks the line fails the lint.
//!
//! [`short`] cuts a value printed into the message of another kind of failure, and [`Panics`] lets a test catch a panic
//! and read what it said and where it was, as the tests of the assertions do. [`by_rank`] tells a printed value without
//! the numbers of the places of its entries, to compare two histories of one work that differ in entries one has more
//! of. [`without_tables`] leaves tables out of a TOML text, as the tests that give a project the repository's own
//! declaration need where it holds a table the project cannot have. [`texts`] gives the files and cells of a flow's
//! source as owned texts by their paths and ids.

mod difference;
mod panics;
mod places;
mod tables;
mod texts;

pub use difference::{Short, cut, short};
#[doc(hidden)]
pub use difference::{failed_eq, failed_ne};
pub use panics::{Panicked, Panics};
pub use places::by_rank;
pub use tables::without_tables;
pub use texts::texts;

/// Asserts that two values are equal, as the standard library's `assert_eq!` does, and says where they first differ.
#[macro_export]
macro_rules! assert_eq {
    ($left:expr, $right:expr $(,)?) => {
        match (&$left, &$right) {
            (left, right) => {
                if !(*left == *right) {
                    $crate::failed_eq(left, right, ::core::option::Option::None)
                }
            }
        }
    };
    ($left:expr, $right:expr, $($arg:tt)+) => {
        match (&$left, &$right) {
            (left, right) => {
                if !(*left == *right) {
                    $crate::failed_eq(left, right, ::core::option::Option::Some(::core::format_args!($($arg)+)))
                }
            }
        }
    };
}

/// Asserts that two values are not equal, as the standard library's `assert_ne!` does, and says the value, cut.
#[macro_export]
macro_rules! assert_ne {
    ($left:expr, $right:expr $(,)?) => {
        match (&$left, &$right) {
            (left, right) => {
                if *left == *right {
                    $crate::failed_ne(left, right, ::core::option::Option::None)
                }
            }
        }
    };
    ($left:expr, $right:expr, $($arg:tt)+) => {
        match (&$left, &$right) {
            (left, right) => {
                if *left == *right {
                    $crate::failed_ne(left, right, ::core::option::Option::Some(::core::format_args!($($arg)+)))
                }
            }
        }
    };
}
