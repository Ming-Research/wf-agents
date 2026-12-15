//! The base of the carriers: each module of the carriers that, with its tests, uses nothing of the carriers outside
//! this crate. A module whose code or tests use the carriers above is in the crate `carry`, which is built on this one
//! and names its public modules again as its own. What is here is what a round of the agents' program is run with
//! and read as, and what a measurement's rows are judged by; nothing here runs git, reaches the project's host or
//! starts the agents' program.
//!
//! - [`settings`]: the installation's settings, read from `install.toml`, and the settings a text names given with
//!   their values.
//! - [`account`]: the account the agents' program makes its calls under: the variables it is given of it, the token
//!   or the login directory of the account in use, the program's directory, and the usage its stream says.
//! - [`keychain`]: the tokens of the accounts, kept in the login keychain.
//! - [`session`]: the sessions of each line of each work, worked out from the installation's id.
//! - [`permissions`]: what the agents of a line may run, and what they are told of it.
//! - [`programs`]: the one entry by which every program is started, for a purpose of its list, and what the
//!   children are given of the engine's environment.
//! - [`cli`]: the command line of a round, the same for every program: its environment, its session, the files its
//!   hooks read and write, and its stream, read by the program's reader, made into what came back and what it took.
//! - `cost`: what a call to the model cost, from its tokens.
//! - [`guard`]: the run guard, which says whether a round's calls are past what the history of its cell explains.
//! - [`failure`]: the kind of cause of a round that failed, told apart by the fields the program's stream names the
//!   service's errors in and by the words of what it reported.
//! - [`returns`]: what came back, read in the form of return of its flow against the cell it was entered for.
//! - [`comparing`]: what a measurement's rows are judged by: the interval of each comparison's ratios, when each piece
//!   ends, which rounds and pieces the next slice runs, and where the measurement stops for its time.

#![cfg_attr(
    test,
    allow(clippy::disallowed_methods, reason = "the tests start programs of their own")
)]
#[cfg(test)]
#[macro_use]
extern crate test_support;

pub mod account;
pub mod cli;
pub mod comparing;
mod cost;
pub mod failure;
pub mod guard;
pub mod keychain;
pub mod permissions;
pub mod programs;
pub mod returns;
pub mod session;
pub mod settings;

/// What is written beside the flows of this repository, for the tests: read once in a test's process, as no test
/// changes those files.
#[cfg(test)]
pub(crate) fn beside() -> flow::agents::Agents {
    repo_flows::beside()
}

/// What the engine says of the agents' program and of its rounds' cost, as the flows of this repository write it, for
/// the tests: only its file is read, as the engine reads it.
#[cfg(test)]
pub(crate) fn cost() -> flow::agents::Cost {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow");
    flow::agents::cost(&root).expect("what the engine says of the program's cost is read")
}
