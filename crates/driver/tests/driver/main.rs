//! The driver, subject by subject: each test opens a store of its own in a directory of its own, builds small flows,
//! and plays the part of everything outside the driver, answering what it gives to be done by telling it what came of
//! that. What each test expects is taken from the crate's documentation and the design tree, never from its
//! code. The harness in `support` checks after every call what must always hold. The tests are kept in modules by
//! subject, so that a new test goes into the module of what it tests.

#[macro_use]
extern crate test_support;

#[allow(dead_code)]
#[path = "../support/mod.rs"]
mod support;

mod adding;
mod attention;
mod batches;
mod changing;
mod children;
mod continuing;
mod delivering;
mod dependencies;
mod detours;
mod events;
mod faults;
mod following;
mod going;
mod judged;
mod kept;
mod lines;
mod moving_on;
mod opening;
mod outage;
mod outside;
mod refusals;
mod scheduling;
mod sessions;
mod slower;
mod starting;
mod stopped;
mod stopping;
mod stops;
mod test_runs;
mod test_times;
mod turn;
mod versions;

use decide::{CallId, Decision, End, Outsider, Pauser, RunId, Waited, Who};
use driver::{Driver, Failed, Fault, Todo};
use engine::{Call, Came, Effect, Event, Given, Spent, Time};
use store::{ItemNumber, WorkNumber};
use support::*;
