//! The driver, subject by subject: each test opens a store of its own in a directory of its own, builds small flows,
//! and plays the part of everything outside the driver, answering what it gives to be done by telling it what came of
//! that. What each test expects is taken from the crate's documentation and the design tree, never from its
//! code. The harness in `support` checks after every call what must always hold. The tests are kept in modules by
//! subject, so that a new test goes into the module of what it tests.

use crate::support;

mod accounts_of_any_program;
mod acting;
mod adding;
mod ahead;
mod answering;
mod attention;
mod changing;
mod children;
mod clock_set_back;
mod closing;
mod continuing;
mod declarations;
mod delivering;
mod dependencies;
mod detours;
mod ended;
mod entries;
mod events;
mod faults;
mod following;
mod fork_history;
mod fork_runs;
mod gathering;
mod going;
mod happened;
mod judged;
mod kept;
mod launches;
mod lines;
mod loads;
mod long_texts;
mod lots;
mod machine_faults;
mod merge_first;
mod moving_on;
mod mq;
mod not_begun;
mod opening;
mod outage;
mod outside;
mod outside_step;
mod pinning;
mod precheck;
mod red_main_readings;
mod refusals;
mod requests;
mod roots;
mod scheduling;
mod sessions;
mod slow_steps;
mod slower;
mod starting;
mod stopped;
mod stopping;
mod stops;
mod test_runs;
mod test_times;
mod time_bar;
mod turn;
mod versions;

use decide::{Decision, End, HaltId, Outsider, Pauser, RunId, Waited, Who};
use driver::{Driver, Failed, Fault, Todo};
use engine::{Came, Effect, Event, Given, Halt, Spent, Time, Took};
use store::{ItemNumber, WorkNumber};
use support::*;
