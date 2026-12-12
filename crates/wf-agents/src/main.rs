//! The `wf-agents` command. Each part of the system adds its subcommands here.
//!
//! - `reference`: `wf-agents help`, the whole reference of the command line.
//! - `running`: `wf-agents run`, the engine as a process.
//! - `installing`: `wf-agents install`, the build of main's head put in the place of this program.
//! - `carried`: the flows the program carries, which `wf-agents run` takes out to run.
//! - `talk`: the commands that talk to a running engine.
//! - `situations`: `wf-agents flow situations`, what each agent's cell is sent in every situation a search of works of
//!   the flow found it in.
//! - `names`, a test: no source names a cell, a line, a group or a block of a flow. It gives the crate `repo_rules`,
//!   which holds that check and the other three guards of the repository's sources, manifests and test programs, what
//!   the engine itself declares.

#![cfg_attr(
    test,
    allow(clippy::disallowed_methods, reason = "the tests start programs of their own")
)]
#[cfg(test)]
#[macro_use]
extern crate test_support;

mod carried;
#[allow(clippy::print_stderr)] // the command line's own output, not the engine's log
mod installing;
#[cfg(test)]
#[path = "tests/names.rs"]
mod names;
mod processor;
mod reference;
mod running;
mod situations;
#[allow(clippy::print_stderr)] // the command line's own output, not the engine's log
mod talk;

use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use clap::{Args, Parser, Subcommand};
use flow::{Fault, FaultKind, Has, Reminder, Source};
use web::works::{Act, ChangeAsked, NewItem, SpokenTo};

use crate::talk::Asked;

/// The port the engine serves the owner's pages on, on the loopback address, unless another is given.
const PORT: u16 = 7470;

/// What `wf-agents --version` says: the program's version and the commit it was built from, as the installation gave it
/// to the build, or `unknown`.
pub const VERSION: &str = concat!(env!("CARGO_PKG_VERSION"), " (", env!("WF_COMMIT"), ")");

/// The commit the program was built from, as `wf-agents --version` says it; `unknown` where the build was given none.
pub const COMMIT: &str = env!("WF_COMMIT");

/// Runs coding agents through a defined flow.
///
/// A command that changes an item or a work is made by a session, which names itself in the environment variable
/// `WF_AGENTS_SESSION` (such as `overseer`). The engine keeps who made it with it, and refuses the command of a session
/// that has not named itself.
#[derive(Parser)]
#[command(version = VERSION, disable_help_subcommand = true)]
struct Cli {
    // Required: with none, clap fails with the usage and the names of the subcommands.
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// With no command named, prints the whole reference at once: the program's description, then every command with
    /// its long help, each under a line with its full name. With commands named, prints the long help of that one,
    /// as its `--help` does.
    Help {
        /// The command, and the command under it, to print the help of.
        command: Vec<String>,
    },
    /// A flow's definition: a directory holding `flow.toml` and one file for each cell.
    #[command(subcommand)]
    Flow(FlowCommand),
    /// The installation's settings, which the engine reads as it starts.
    #[command(subcommand)]
    Settings(SettingsCommand),
    /// Installs the build of main's head in the place of this program, and starts the engine on it, in one command: it
    /// finds the build of main's head on GitHub and takes it only where it succeeded; checks the installation's
    /// settings, the flows the new program carries and the declarations with the new program, and goes on only where
    /// nothing is wrong; has the engine stop once the rounds under way have ended and waits until its process has
    /// ended, which is when the data directory's lock is let go; puts the new program in place and keeps this one
    /// beside it as `<program>.before-<its commit>`; and waits for the engine, which the system's own restart starts
    /// again, to answer as the new program.
    /// It never rolls back: where the engine does not start, it says what it sees and where the kept program is.
    Install {
        /// The data directory the engine runs on.
        #[arg(long)]
        data: PathBuf,
        /// The installation's settings; `install.toml` in the data directory where none is given.
        #[arg(long)]
        settings: Option<PathBuf>,
        #[command(flatten)]
        at: At,
    },
    /// Runs the engine: drives every work of the store in the data directory on the flows given, and serves the
    /// owner's pages on the loopback address. Its agents run with the command line, its acts with git in the project's
    /// repository, as the installation's settings say; or, with a script, the agents, the acts and the tools follow
    /// it. It stops when the engine stops, saying why; started again, it goes on from the store.
    Run {
        /// The data directory, which holds the store.
        #[arg(long)]
        data: PathBuf,
        /// The directory of a flow's definition; given once for each flow, in the order the flow page lists them.
        /// Where none is given, the engine runs every flow the program carries, those of the source the program was
        /// built from, which it takes out into the data directory's `flows/` as it starts, in the order of their names.
        #[arg(long = "flow")]
        flows: Vec<PathBuf>,
        /// A script the agents, the engine's acts and the tools follow, in place of the real ones.
        #[arg(long, conflicts_with = "settings")]
        script: Option<PathBuf>,
        /// The installation's settings; `install.toml` in the data directory where none is given.
        #[arg(long)]
        settings: Option<PathBuf>,
        /// The port of the pages; 0 for any free one.
        #[arg(long, default_value_t = PORT)]
        port: u16,
        /// Makes the data directory's store in it: given where it holds none, and refused where it holds one. Without
        /// it a directory that holds no store is refused, so that a directory that is no data directory is never made
        /// into one by being named; the directory itself, and git in it, are the owner's to make.
        #[arg(long)]
        new: bool,
    },
    /// Adds an item with its work, which is added paused: it begins nothing until it is let on with `wf-agents
    /// resume`. Given --why and --waits-for, the pause says why it is kept, and the items it waits for to merge or be
    /// cancelled, as `wf-agents pause` does. It says where it stands: --under the item of its own project that waits
    /// for it, or --root where its project has no root yet.
    Add {
        #[arg(long)]
        title: String,
        /// The level of the item, among those the settings name; the settings' default level where none is given.
        #[arg(long)]
        level: Option<String>,
        /// The project it belongs to, among those the settings name, whose repository its works run in.
        #[arg(long)]
        project: String,
        /// The name of the flow its work runs on.
        #[arg(long)]
        flow: String,
        /// An item it depends on, by number, of its own project or another; given once for each.
        #[arg(long = "depends-on", value_name = "ITEM")]
        depends_on: Vec<u64>,
        /// The item of its own project it stands under, which comes to depend on it as it is added, in the same step;
        /// given once for each. An item is added under at least one, or as a root: an item that only items of other
        /// projects depend on stands at a root of its own project, and is refused.
        #[arg(long = "under", value_name = "ITEM", conflicts_with = "root")]
        under: Vec<u64>,
        /// Adds it as the root of its project's tree: only an item whose flow says its items stand at a root (`root =
        /// true` in its `flow.toml`) may be one, only where the project has none, and no other may stand with no item
        /// of its own project that depends on it.
        #[arg(long)]
        root: bool,
        /// A tag it carries, which classifies it; given once for each.
        #[arg(long = "tag", value_name = "TAG")]
        tags: Vec<String>,
        /// A branch its work continues: the work starts from that branch's head, not from the head of main.
        #[arg(long = "continue-branch", value_name = "BRANCH", conflicts_with = "continue_pull")]
        continue_branch: Option<String>,
        /// A pull request its work continues, by number: the work starts from that pull request's head.
        #[arg(long = "continue-pull", value_name = "PULL")]
        continue_pull: Option<u64>,
        /// A block written for it, with this text.
        #[arg(long = "write", value_name = "BLOCK=TEXT")]
        texts: Vec<String>,
        /// A block written for it, with the content of this file.
        #[arg(long = "write-file", value_name = "BLOCK=FILE")]
        files: Vec<String>,
        /// A block that is a choice, written for it with this value.
        #[arg(long = "choose", value_name = "BLOCK=VALUE")]
        choices: Vec<String>,
        /// Why it is paused as it is added, in a sentence, such as what it waits for.
        #[arg(long)]
        why: Option<String>,
        /// An item its pause waits for to merge or be cancelled, by number; given once for each.
        #[arg(long = "waits-for", value_name = "ITEM")]
        waits_for: Vec<u64>,
        #[command(flatten)]
        at: At,
    },
    /// Makes several changes of items at once, for one reason: in the order given, each judged against what those
    /// before it make, all of them or none. Each is ITEM:KIND or ITEM:KIND=VALUE, the kind one of title=TEXT,
    /// level=LEVEL, depends-on=ITEM, no-longer-depends-on=ITEM, main=ITEM, tag=TAG, untag=TAG, continue-branch=BRANCH,
    /// continue-pull=PULL, no-longer-continues, account=ACCOUNT (every round of the item's work runs under that
    /// account, of whichever agents' program it was added for, with that program's model of the item's level; where
    /// its usage limit stands the work waits for it and takes no other account), no-account, hold-before-merge (the work
    /// stops before the check that precedes the merge, and goes on once the owner lets it merge) and
    /// no-hold-before-merge, cancel, merged-outside=PULL (the item's work was done and merged
    /// outside the engine by that pull request, which the host of the item's project must say is merged into its main:
    /// where the host could not answer for now, nothing is made and the refusal says in how many seconds to ask again)
    /// and reopen. Every refusal is said at once, by the change's place among them. The changes together are judged by
    /// what they leave: they are refused where an item is left with no item depending on it, or, where it has not
    /// ended, none that has not ended (give it another parent in the same call).
    Change {
        #[command(flatten)]
        why: Why,
        #[arg(required = true, value_name = "ITEM:KIND[=VALUE]")]
        changes: Vec<String>,
        #[command(flatten)]
        at: At,
    },
    /// Puts an item at another level, among those the settings name and at most the highest an item may be at: its
    /// work's rounds run on it from their next.
    SetLevel {
        item: u64,
        level: String,
        #[command(flatten)]
        why: Why,
        #[command(flatten)]
        at: At,
    },
    /// Gives an item another title, in the owner's language, as the page and the item's agents know it: its merge is
    /// named by a line its work writes in the repository's language, never by its title. The title it had is kept, as
    /// every change of an item is, with why: `wf-agents show` of its work says the latest, and with `history` each.
    SetTitle {
        item: u64,
        title: String,
        #[command(flatten)]
        why: Why,
        #[command(flatten)]
        at: At,
    },
    /// Makes an item depend on another, until its work ends: its work then waits for that one to merge as well, unless
    /// that one is cancelled, when it waits for nothing. A work that has started finishes the round it has under way
    /// and waits where it stands. Refused where that one depends on it already, by way of any items, and, for a work
    /// whose merge is under way, where that one has not ended. The first dependency on that one is its main one, under
    /// which the owner's page draws it whole; with --main, this one is, in place of the one before, as `wf-agents
    /// set-main` makes it.
    AddDependency {
        item: u64,
        /// The item it comes to depend on.
        on: u64,
        /// Makes the dependency the main one of the item it is on.
        #[arg(long)]
        main: bool,
        #[command(flatten)]
        why: Why,
        #[command(flatten)]
        at: At,
    },
    /// Makes an item's dependency on another that other's main one, in place of the one before, until the item's work
    /// ends: the owner's page draws the other whole under the item, and a shadow of it under each other item that
    /// depends on it. Every item some item depends on has exactly one main dependency. The store keeps it: the first
    /// dependency on an item is its main one. Where the main one is taken away, or, of an item not cancelled, is of a
    /// cancelled item while an item not cancelled depends on it, or, of a cancelled item, is of another project while
    /// an item of its own depends on it, the earliest made of those left takes its place: of an item not cancelled, of
    /// an item not cancelled and then of its own project first; of a cancelled item, of its own project and then of an
    /// item not cancelled first. `wf-agents show` and `graph` say which dependency is the main one.
    SetMain {
        item: u64,
        /// The item it depends on whose main dependency its own becomes.
        on: u64,
        #[command(flatten)]
        why: Why,
        #[command(flatten)]
        at: At,
    },
    /// Makes an item no longer depend on another, until its work ends.
    RemoveDependency {
        item: u64,
        /// The item it no longer depends on.
        on: u64,
        #[command(flatten)]
        why: Why,
        #[command(flatten)]
        at: At,
    },
    /// Has an item carry a tag, which classifies it: a name with no space and no comma.
    Tag {
        item: u64,
        tag: String,
        #[command(flatten)]
        why: Why,
        #[command(flatten)]
        at: At,
    },
    /// Has an item no longer carry a tag.
    Untag {
        item: u64,
        tag: String,
        #[command(flatten)]
        why: Why,
        #[command(flatten)]
        at: At,
    },
    /// Reopens a cancelled item: its work is paused, and goes on from its records once it is let on with `wf-agents
    /// resume`, making its place again on the branch it kept; the items that depend on it wait for it again, a work
    /// that has started where it stands. Refused while an item that merged, or one whose merge is under way, depends on
    /// it, or while its cancel still lets go of what its work held.
    Reopen {
        item: u64,
        #[command(flatten)]
        why: Why,
        #[command(flatten)]
        at: At,
    },
    /// Says how many works are paused together and how many slots of each project are taken, how many items of each
    /// project are in each state, and lists the items that have not ended, each with what its work does now, at most a
    /// hundred from the first given, and how many that ended it leaves out. A line gives the first line of each text it holds, cut to 240
    /// characters, and says where more is: `wf-agents show` of the work.
    List {
        /// Only the items that carry this tag.
        #[arg(long)]
        tag: Option<String>,
        /// Only the items of this project.
        #[arg(long)]
        project: Option<String>,
        /// The item to list from, the first where none is given.
        #[arg(long, value_name = "ITEM")]
        from: Option<u64>,
        /// The items that ended, merged or cancelled, as well.
        #[arg(long)]
        all: bool,
        /// Only the items the owner follows, those that ended among them: each says how many messages of its
        /// conversation the owner has not read.
        #[arg(long)]
        followed: bool,
        #[command(flatten)]
        at: At,
    },
    /// What changed in the plan since the mark the last call gave: each item added, each change of an item, each cancel
    /// and reopen, with when and why, oldest first, and the mark to give next time. With no mark, from the start.
    Changes {
        /// The mark the last call gave.
        #[arg(long)]
        since: Option<String>,
        #[command(flatten)]
        at: At,
    },
    /// The pull requests open on the hosts of the projects' repositories, each with its number, title, whether it is a
    /// draft and when it was last updated, and the work that keeps it, what that work does now and how long ago
    /// something last happened to it, or that no work keeps it; at most a hundred pull requests, and what is left out
    /// is said by project, with the command that gives it. A project whose host could not say is said by itself with
    /// why, and is never taken for one with no pull requests.
    Pulls {
        /// Only the pull requests of this project.
        #[arg(long)]
        project: Option<String>,
        /// Only the pull requests numbered this or more.
        #[arg(long, value_name = "NUMBER")]
        from: Option<u64>,
        #[command(flatten)]
        at: At,
    },
    /// The items that could be let on now: paused, every item they depend on merged or cancelled, and every item their
    /// pause waits for (`wf-agents pause --waits-for`) merged or cancelled. Those more open items wait for come first;
    /// the choice is yours. How many more paused items wait for items that have not ended is said.
    Candidates {
        #[command(flatten)]
        at: At,
    },
    /// Where a text is mentioned, ignoring case: in titles, in the blocks people wrote, and in why changes were made.
    Search {
        text: String,
        /// The most hits to give.
        #[arg(long, default_value_t = 20)]
        limit: usize,
        #[command(flatten)]
        at: At,
    },
    /// The observations, the newest first: each with its number, when it was kept and where it came from (the item,
    /// work, cell, run and round of one an agent reported, or the project that reported one an architect added), what
    /// project it is of, its title, tags and the item that took it in where it has them, then its whole text. Those an
    /// item that is not cancelled took in are left out unless --all. At most twenty are given; the line after them says
    /// how many more there are and the command to give them.
    Observations {
        /// The number of the observation to give from, going down to the older ones; the newest where none is given.
        #[arg(long, value_name = "NUMBER")]
        from: Option<u64>,
        /// The most observations to give.
        #[arg(long, default_value_t = 20)]
        limit: usize,
        /// Only the observations that carry this tag.
        #[arg(long)]
        tag: Option<String>,
        /// Only the observations of this project.
        #[arg(long)]
        project: Option<String>,
        /// The observations an item took in as well.
        #[arg(long)]
        all: bool,
        #[command(flatten)]
        at: At,
    },
    /// Adds an observation: what an architect came across, of the project whose items may take it in, and reported
    /// by the project it came from, which may be the same; both among those the settings name. A fault of the flow or
    /// the engine found in another project is added as of wf-agents. It is given a title and tags as it is added, or
    /// later with `wf-agents change-observations`, and has the next number.
    AddObservation {
        /// The project it is of.
        #[arg(long)]
        project: String,
        /// The project that reported it.
        #[arg(long = "reported-by", value_name = "PROJECT")]
        reported_by: String,
        /// Its title, in the owner's language, as long as an item's may be.
        #[arg(long)]
        title: Option<String>,
        /// A tag it carries, a name with no space and no comma; given once for each. The same names classify items.
        #[arg(long = "tag", value_name = "TAG")]
        tags: Vec<String>,
        /// What it says.
        #[arg(long, conflicts_with = "file", required_unless_present = "file")]
        text: Option<String>,
        /// A file that holds what it says.
        #[arg(long)]
        file: Option<PathBuf>,
        #[command(flatten)]
        at: At,
    },
    /// Makes several changes of observations at once, for one reason: in the order given, each judged against what
    /// those before it make, all of them or none. Each is OBSERVATION:KIND or OBSERVATION:KIND=VALUE, the observation
    /// its number with or without the O, the kind one of title=TEXT, tag=TAG, untag=TAG, taken-in-by=ITEM and delete.
    /// An item of the project the observation is of, whose work is not cancelled, takes an observation in, whatever
    /// it is doing; a deleted observation is listed no more, and its text and why stay in the records. Every refusal is
    /// said at once, by the change's place.
    ChangeObservations {
        #[command(flatten)]
        why: Why,
        #[arg(required = true, value_name = "OBSERVATION:KIND[=VALUE]")]
        changes: Vec<String>,
        #[command(flatten)]
        at: At,
    },
    /// What an item waits for and what waits for it: up, the items it depends on, each with those it depends on in
    /// turn; down, the items that depend on it, likewise; to a depth. Each dependency that is the main one of the item
    /// depended on is said to be.
    Graph {
        item: u64,
        /// Only up: what it depends on.
        #[arg(long, conflicts_with = "down")]
        up: bool,
        /// Only down: what depends on it.
        #[arg(long)]
        down: bool,
        /// How many steps to walk.
        #[arg(long, default_value_t = 3)]
        depth: usize,
        #[command(flatten)]
        at: At,
    },
    /// The items the owner follows that have a talk between the owner and the architect, the items whose owner's words
    /// the architect has not answered first, the one that waited longest first, then the others, the newest talk first;
    /// an item that is not followed is left out. Each is a line with the item, its title, how many messages its talk
    /// holds, who spoke last and when, and what is unanswered; the architect's first step in a session is to read it and
    /// answer what the owner said. Twenty are given, or as many as asked up to a hundred; the line after them says how
    /// many more there are and the command that gives them.
    Talks {
        /// The number in the list to give from, the first being one; the first where none is given.
        #[arg(long, value_name = "NUMBER")]
        from: Option<usize>,
        /// The most items to give, at most a hundred.
        #[arg(
            long,
            default_value_t = 20,
            value_parser = clap::builder::RangedU64ValueParser::<usize>::new().range(0..=talk::LISTED as u64)
        )]
        limit: usize,
        /// Only the items of this project.
        #[arg(long)]
        project: Option<String>,
        #[command(flatten)]
        at: At,
    },
    /// One item's talk between the owner and the architect: each message with its number, who said it, when, how far into
    /// the talk its speaker had read, whether the other side has answered it, and its text, the first 2,000 characters
    /// of it where it is longer, with the command that gives it whole. The latest twenty messages are given, or as many
    /// as asked up to a hundred, read from the engine a page at a time; the line before them says how many earlier there
    /// are and the command that gives them.
    Talk {
        item: u64,
        /// The number of the message to give from, going on to the latest.
        #[arg(long, value_name = "NUMBER")]
        from: Option<u64>,
        /// The most messages to give, at most a hundred, as one page of a talk holds.
        #[arg(
            long,
            default_value_t = 20,
            value_parser = clap::builder::RangedU64ValueParser::<usize>::new().range(0..=web::talks::MOST)
        )]
        limit: usize,
        /// Each message whole, however long.
        #[arg(long)]
        whole: bool,
        #[command(flatten)]
        at: At,
    },
    /// Says something in an item's talk, as the architect, with a work that goes on or none: what it answers is what the
    /// message says it read, up to the message numbered `--after`, which is the latest the architect has read with
    /// `wf-agents talk`; a message the owner said after that stays unanswered, as `wf-agents talks` and `wf-agents wait`
    /// say. The talk is the owner's and the architect's alone: no agent is given it and no cell reads it. Its message
    /// has the next number, and is new to the owner where the owner follows the item.
    TalkSay {
        item: u64,
        /// The number of the latest message of the talk the architect has read, none (0) where it has read none.
        #[arg(long)]
        after: u64,
        /// What it says.
        #[arg(long, conflicts_with = "file", required_unless_present = "file")]
        text: Option<String>,
        /// A file that holds what it says.
        #[arg(long)]
        file: Option<PathBuf>,
        #[command(flatten)]
        at: At,
    },
    /// The messages between the overseer and the architect of a project: the architect's requests, which it makes of
    /// the overseer with the act `tell`, and the overseer's words to it, oldest first, each with its number, who said
    /// it (the architect's work, run and call, or who said the overseer's words and how far it had read), when, whether
    /// a request is answered, and its text, the first 2,000 characters of it where it is longer, with the command that
    /// gives it whole. The latest twenty are given, or as many as asked up to a hundred, read from the engine a page at
    /// a time; the line before them says how many earlier there are and the command that gives them. `wf-agents wait`
    /// names each project whose architect asked what the overseer has not answered.
    OverseerMessages {
        /// The project, by the name the installation gives it.
        project: String,
        /// The number of the message to give from, going on to the latest.
        #[arg(long, value_name = "NUMBER")]
        from: Option<u64>,
        /// The most messages to give, at most a hundred, as one page of them holds.
        #[arg(
            long,
            default_value_t = 20,
            value_parser = clap::builder::RangedU64ValueParser::<usize>::new().range(0..=web::overseer_messages::MOST)
        )]
        limit: usize,
        /// Each message whole, however long.
        #[arg(long)]
        whole: bool,
        #[command(flatten)]
        at: At,
    },
    /// The overseer tells the architect of a project something: an entry of what the architect is told, "The overseer:"
    /// and the words, which its next round is given. What it answers is what the words say they read, up to the
    /// message numbered `--after`, the latest the overseer has read with `wf-agents overseer-messages`; a request the
    /// architect made after that stays unanswered, as `wf-agents wait` says. The words take their number among the
    /// project's messages, and are held to the bound of what one `tell` of an architect takes.
    Tell {
        /// The project, by the name the installation gives it.
        project: String,
        /// The number of the latest of the project's messages the overseer has read, none (0) where it has read none.
        #[arg(long)]
        after: u64,
        /// What it says.
        #[arg(long, conflicts_with = "file", required_unless_present = "file")]
        text: Option<String>,
        /// A file that holds what it says.
        #[arg(long)]
        file: Option<PathBuf>,
        #[command(flatten)]
        at: At,
    },
    /// The tags items and observations carry, each with how many items carry it and how many of those have not ended,
    /// and how many observations carry it and how many of those are not handled: one list of the names in use.
    Tags {
        #[command(flatten)]
        at: At,
    },
    /// The text of an item's blocks, as the latest version of each says it, in short: of each section, its heading and
    /// first paragraph, cut. With a block, that block alone; with --whole, that block whole.
    Text {
        item: u64,
        block: Option<String>,
        #[arg(long, requires = "block")]
        whole: bool,
        #[command(flatten)]
        at: At,
    },
    /// Shows a work: what it does now, what its item depends on and what depends on it, each dependency that is the main
    /// one of the item depended on said to be, its cells and its blocks, and the latest ten of what happened to its
    /// item, of its runs and of its sessions, and ten of its questions, those not answered first, saying how many more
    /// there are. Each free text of it (a reason, a fault, a question, the input of a tool's call) is given up to 2,000
    /// characters, saying how many were left out; with --whole, each is given whole. Its history and its item's record
    /// are read from the engine a part at a time.
    /// With a part, that part alone, a hundred at a time: its questions from the first; what happened to its item, its
    /// runs and its sessions the latest first, back from a time or a place of its history.
    Show {
        work: u64,
        /// The part to give alone.
        part: Option<talk::Part>,
        /// The place in the questions to give them from, the first being one.
        #[arg(long, requires = "part", value_name = "N")]
        from: Option<usize>,
        /// The place of the work's history to give its runs or its sessions back from, those before it; the latest
        /// where none is given. Each answer says the place to give the earlier ones from.
        #[arg(long, requires = "part", conflicts_with = "from", value_name = "PLACE")]
        before: Option<u64>,
        /// The time, in milliseconds since the start of 1970, to give what happened to its item back from, what came
        /// before it; the latest where none is given. Each answer says the time to give the earlier ones from.
        #[arg(long, requires = "part", conflicts_with_all = ["from", "before"], value_name = "TIME")]
        before_time: Option<u64>,
        /// Give each free text of the work whole.
        #[arg(long, conflicts_with = "part")]
        whole: bool,
        #[command(flatten)]
        at: At,
    },
    /// Lets a work on: its rounds begin again. The letting on may say why: `wf-agents show` says it with who let the
    /// work on. With --all, lets on every work whose latest pause is one of a batch's, the one `pause --all` wrote or
    /// the engine's as it started with works going on, instead; a work paused or let on by hand since stays as it is.
    Resume {
        #[arg(required_unless_present = "all")]
        work: Option<u64>,
        #[arg(long, conflicts_with = "work")]
        all: bool,
        /// Why the work is let on, in a sentence, such as the item its pause waited for that has merged.
        #[arg(long, conflicts_with = "all")]
        why: Option<String>,
        #[command(flatten)]
        at: At,
    },
    /// Pauses a work: no round of it begins but those of a run that answers a note, a person's words to its cell, and
    /// the one under way ends. The pause may say why it is kept, and the items it waits for to merge or be cancelled:
    /// `wf-agents list`, `show` and `candidates` say them, `wf-agents wait` says once that each has ended, and only
    /// `wf-agents resume` lets the work on. With --all, pauses every work that is going on instead, each by its own pause,
    /// together in one batch, until `wf-agents resume --all` or until each is let on with `wf-agents resume`; a work
    /// that is paused or has ended is left as it is.
    Pause {
        #[arg(required_unless_present = "all")]
        work: Option<u64>,
        #[arg(long, conflicts_with = "work")]
        all: bool,
        /// Why the work is paused, in a sentence, such as what it waits for.
        #[arg(long, conflicts_with = "all")]
        why: Option<String>,
        /// An item the pause waits for to merge or be cancelled, by number; given once for each.
        #[arg(long = "waits-for", value_name = "ITEM", conflicts_with = "all")]
        waits_for: Vec<u64>,
        #[command(flatten)]
        at: At,
    },
    /// Stops the engine, as for installing a new build: no round of any work begins from then, and the engine ends,
    /// with status 0, once the rounds under way have ended and their returns are kept. Says each round it waits for,
    /// how long it has taken and how much longer it is expected to take. With --now, says the rounds a stop at once
    /// would cut off and stops nothing; with --now --yes, stops the engine at once, cutting them off.
    Stop {
        /// Stop at once, cutting off the rounds under way.
        #[arg(long)]
        now: bool,
        /// Confirms a stop at once.
        #[arg(long, requires = "now")]
        yes: bool,
        #[command(flatten)]
        at: At,
    },
    /// Cancels a work's item, saying why: nothing of the work goes on. The items that depend on it keep that
    /// dependency, and no longer wait for it; `wf-agents change` cancels several at once, by item.
    Cancel {
        work: u64,
        /// Why it is cancelled, in a sentence, such as the item it was joined into; kept with the cancel.
        #[arg(long)]
        why: String,
        #[command(flatten)]
        at: At,
    },
    /// Follows a work's item for the owner: what is written to it from now on is new to them, counted by area, and stays
    /// new until it is cleared. An item added with `wf-agents add` is followed already. Follow what the owner should
    /// look at; an item that is followed already is left as it is.
    Follow {
        work: u64,
        /// Why it is followed, in a sentence: kept with the follow.
        #[arg(long)]
        why: Option<String>,
        #[command(flatten)]
        at: At,
    },
    /// Stops following a work's item: nothing in it is new to the owner any more. Unfollowing is the owner's alone: the
    /// architect never does it, and the owner's assistant does it on the owner's word.
    Unfollow {
        work: u64,
        /// Why it is not followed any more, in a sentence: kept with the unfollow.
        #[arg(long)]
        why: Option<String>,
        #[command(flatten)]
        at: At,
    },
    /// Clears what is new in the sections of a work's item's card: everything written up to the place given, or up to
    /// what the work holds now where none is, is read. What is written after stays new. The conversation of the item is
    /// read message by message on the owner's page, and no clear reads it.
    Clear {
        work: u64,
        /// The place to clear up to, as `wf-agents show` says the work's latest.
        #[arg(long, value_name = "PLACE")]
        upto: Option<u64>,
        #[command(flatten)]
        at: At,
    },
    /// Writes a block of a work that people write: with a text, the content of a file, or nothing but a value. A text
    /// or a file is written with the reason for it, which `wf-agents show` and `wf-agents changes` say beside who wrote
    /// it; a value alone needs none.
    Write {
        work: u64,
        block: String,
        #[arg(long, conflicts_with = "file")]
        text: Option<String>,
        #[arg(long)]
        file: Option<PathBuf>,
        /// The block's value, where it is a choice.
        #[arg(long)]
        value: Option<String>,
        /// Why the text is written, in a sentence.
        #[arg(long, value_name = "SENTENCE")]
        why: Option<String>,
        #[command(flatten)]
        at: At,
    },
    /// Says something to a work: to a cell of its flow, or to a line of it. The engine chooses the cell it reaches, the
    /// cell itself or the one the line has reached, and refuses it, saying why, where no cell can take it.
    Say {
        work: u64,
        words: String,
        /// The line of the work's flow it is said to.
        #[arg(long, conflicts_with = "cell", required_unless_present = "cell")]
        line: Option<String>,
        /// The cell of the work's flow it is said to, by its id.
        #[arg(long)]
        cell: Option<String>,
        #[command(flatten)]
        at: At,
    },
    /// Asks a fork of the session a round of a work ran in a question, through the running engine: with the round's own
    /// system prompt, form of return, tools, model and effort, so that its first request is read from the cache; begun
    /// at the round's end where the session went on past it or the work goes on; every use of a tool refused, so that
    /// nothing of the work changes; its answer in the return's form. Prints each field of the answer, what the fork
    /// cost, and the share of the session its first request read from the cache.
    Fork {
        work: u64,
        run: u64,
        /// The round of the run whose session is forked; the run's last that ended where none is given; one that has
        /// not ended is refused.
        #[arg(long)]
        round: Option<usize>,
        /// The file that holds the question.
        #[arg(long)]
        question: PathBuf,
        /// The block of the session's return that holds a text, in which the fork writes its answer, and says why
        /// where it has nothing to point out.
        #[arg(long)]
        into: String,
        #[command(flatten)]
        at: At,
    },
    /// Answers a version of a question of a work, by its number among the versions of its cell's questions, taking an
    /// option, counted from one.
    Answer {
        work: u64,
        question: String,
        version: u64,
        option: u64,
        #[command(flatten)]
        at: At,
    },
    /// Writes the architect's remark on a version of a question of a work, its latest, by its number among the versions
    /// of its cell's questions: what the architect says of it, such as which option to take and why, which the owner
    /// reads on the question's card. It answers nothing, runs no cell and is given to no agent. Written again on the
    /// same version, the later one stands; a question asked anew has none until one is written on its new version, as
    /// `wf-agents wait` says. A question that is withdrawn or answered, a version that is not the latest, a remark that
    /// says nothing and a work that has ended are refused. `wf-agents show` of the work says each question's version
    /// and remark.
    Remark {
        work: u64,
        question: String,
        version: u64,
        /// What it says.
        #[arg(long, conflicts_with = "file", required_unless_present = "file")]
        text: Option<String>,
        /// A file that holds what it says.
        #[arg(long)]
        file: Option<PathBuf>,
        #[command(flatten)]
        at: At,
    },
    /// Waits for what needs whoever plans the work and says it, a line each, with how long each has stood: everything
    /// the owner's page shows as needing someone, counted as the page counts it, each thing a work waits on the owner
    /// for, by why, and each question the owner may answer ahead; a work at fault, stalled, or whose state cannot be
    /// worked out; a project's red main, the works paused together and the wait every work shares; and what holds work
    /// back with no one asked: a project's turn to check and merge held by a work whose round or call has been under
    /// way longer than `wait.turn_minutes` while others wait for it, a round or call that has waited for a runner
    /// longer than `wait.queued_minutes`, slots of a project free while items of it could be let on, an item that
    /// stands at a root of its project and is no deliverable, a work the owner paused with no reason, and one whose pause waited for items
    /// (`wf-agents pause --waits-for`) each of which has merged or been cancelled; and an item whose talk holds words of the owner's that
    /// the architect has not answered (`wf-agents talks`), and a work with questions the owner may answer whose latest
    /// version has no remark of the architect's (`wf-agents remark`). A work that ended, and one that came to wait for
    /// items none of which is going on, are said once, as they come. With no mark, it gives everything that stands, most
    /// pressing first, at once where something stands. With the mark of the last call, it answers as soon as there is
    /// something that mark has not seen, a thing that came to stand or that changed in what is to be done about it, and
    /// never again for a thing that stands as it did; it says the mark to give next time, and nothing that happens
    /// between two calls is lost. `--for 0` with no mark says everything that stands and does not wait.
    Wait {
        /// The mark the last call gave, which starts with the letter m; with none, everything that stands is given.
        #[arg(long)]
        since: Option<String>,
        /// The longest time to wait, in seconds; it then says that nothing came. With none, it waits as long as it
        /// takes.
        #[arg(long = "for", value_name = "SECONDS")]
        longest: Option<u64>,
        #[command(flatten)]
        at: At,
    },
    /// Lets what reached its limit go on: with a cell, the cell the work waits at past its limit, which runs again; with
    /// --halt, the run whose halt at its limit waits for the owner, which the engine gives its own result, so that the
    /// run's next round begins. A cell or a halt that is not at its limit is refused. `wf-agents show` of the work says
    /// which cell or halt waits.
    LetGo {
        work: u64,
        /// The cell that reached its limit, by its id.
        #[arg(conflicts_with = "halt", required_unless_present = "halt")]
        cell: Option<String>,
        /// The halt at its limit that waits for the owner, by its number.
        #[arg(long)]
        halt: Option<u64>,
        #[command(flatten)]
        at: At,
    },
    /// Shows how the system ran over the last days: what its rounds took; the rounds whose cost or time, and the calls
    /// of tools whose time, went past the lines of their history, the latest first; and the rounds and calls under way,
    /// the oldest first, each against its own lines. At most so many of each are listed, and how many more there are
    /// is said.
    System {
        /// How many days the span goes back from now.
        #[arg(long, default_value_t = 7)]
        days: u64,
        /// The most listed of each.
        #[arg(long, default_value_t = 10)]
        limit: usize,
        #[command(flatten)]
        at: At,
    },
}

/// Why a change is made, kept with it.
#[derive(Args)]
struct Why {
    /// Why the change is made, in a sentence; kept with it.
    #[arg(long = "why", value_name = "SENTENCE")]
    why: String,
}

/// Where the running engine is.
#[derive(Args)]
struct At {
    /// The port the engine serves on, on the loopback address.
    #[arg(long, default_value_t = PORT)]
    port: u16,
}

#[derive(Subcommand)]
enum SettingsCommand {
    /// Checks, without starting the engine, what the engine would find wrong as it starts, and what it would read of
    /// the outside with this program: the settings file, the flows, each project's declaration (`wf-agents.toml` on its
    /// main), the files outside the flows that the carriers need, and that the store holds no work of a flow the
    /// engine would not run, every fault said at once; then, of each project on GitHub that is not held, the reads the
    /// engine makes of GitHub, how many requests the GitHub App may still make, and whether the agents' program starts
    /// and its service answers under an account, with the account's usage. It fails where it found a fault or a
    /// project would be held. It only reads: nothing is written to the data directory, GitHub or a project's
    /// repository, and the program's own flows are taken out into a temporary directory. The agents' service answers
    /// one short request, which a little of the account's usage pays for.
    Check {
        /// The data directory the engine runs on, whose installation id, store and the agents' program's directory are
        /// read.
        #[arg(long)]
        data: PathBuf,
        /// The directory of a flow's definition; given once for each flow, in the order the flow page lists them.
        /// Where none is given, every flow the program carries is checked, as `wf-agents run` would run them.
        #[arg(long = "flow")]
        flows: Vec<PathBuf>,
        /// The installation's settings; `install.toml` in the data directory where none is given.
        #[arg(long)]
        settings: Option<PathBuf>,
        /// The account the agents' program is asked under; the account the data directory's store says is in use where
        /// none is given.
        #[arg(long)]
        account: Option<String>,
    },
}

#[derive(Subcommand)]
enum FlowCommand {
    /// Compiles the definition in a directory: prints each fault with its file and field and fails, or prints a line
    /// saying what it compiled to.
    Check {
        /// The definition's directory.
        dir: PathBuf,
    },
    /// Serves the owner's flow page for the definitions in these directories, on the loopback address: the list of the
    /// flows, in the order given, and each flow as a chart, or its faults when it does not compile. Each directory is
    /// read again for every request, so an edit shows when the page is loaded again.
    Page {
        /// The definitions' directories, one for each flow.
        #[arg(required = true)]
        dirs: Vec<PathBuf>,
        /// The port of the page on the loopback address.
        #[arg(long, default_value_t = 7490)]
        port: u16,
    },
    /// Writes what each agent's cell of the definition in a directory is sent in every situation a search of works of
    /// the flow found an entry of it in, a file for each situation in a directory for the cell: the situation, the
    /// system prompt of its line, the message and the form of a return, what a run fills left open as `{name}`. The
    /// search runs works of the definition in memory, which takes time; it reads nothing of an installation or a work,
    /// and prints for each cell how many situations it wrote.
    Situations {
        /// The definition's directory.
        dir: PathBuf,
        /// The directory each cell's directory is made in; a cell's that holds files already is refused.
        #[arg(long)]
        out: PathBuf,
        /// Only this cell, by its id.
        #[arg(long)]
        cell: Option<String>,
        /// The project's checkout, whose declaration (`wf-agents.toml`) and files the system prompt holds; they are left
        /// out where none is given.
        #[arg(long)]
        project: Option<PathBuf>,
        /// Only the situation each cell is first entered in, and how many words and characters it is first sent: the
        /// search ends once each cell was entered, and a cell it found no first entry of is said and fails the command.
        #[arg(long)]
        first: bool,
    },
}

#[allow(clippy::print_stderr)] // the command line's own output, not the engine's log
fn main() -> ExitCode {
    match Cli::parse().command {
        Command::Help { command } => {
            let program = <Cli as clap::CommandFactory>::command();
            let said = if command.is_empty() {
                Some(reference::whole(&program))
            } else {
                reference::of(&program, &command)
            };
            match said {
                Some(said) => {
                    print!("{said}");
                    ExitCode::SUCCESS
                }
                None => {
                    eprintln!("no command `{}`", command.join(" "));
                    ExitCode::FAILURE
                }
            }
        }
        Command::Flow(FlowCommand::Check { dir }) => check(&dir),
        Command::Flow(FlowCommand::Page { dirs, port }) => page(dirs, port),
        Command::Flow(FlowCommand::Situations {
            dir,
            out,
            cell,
            project,
            first,
        }) => {
            let asked = situations::Asked {
                dir: &dir,
                out: &out,
                cell: cell.as_deref(),
                project: project.as_deref(),
                first,
                bounds: context::witness::BOUNDS,
            };
            match situations::write(&asked) {
                Ok(said) => {
                    said.iter().for_each(|line| println!("{line}"));
                    ExitCode::SUCCESS
                }
                Err(why) => {
                    eprintln!("{why}");
                    ExitCode::FAILURE
                }
            }
        }
        Command::Settings(SettingsCommand::Check {
            data,
            flows,
            settings,
            account,
        }) => {
            let flows = if flows.is_empty() {
                running::Flows::Carried
            } else {
                running::Flows::Directories(flows)
            };
            // default: an omitted `--settings` is the `install.toml` of the data directory, as the option documents.
            let settings = settings.unwrap_or_else(|| data.join(carry::settings::FILE));
            running::check(&data, &flows, &settings, account.as_deref())
        }
        Command::Install { data, settings, at } => {
            // default: an omitted `--settings` is the `install.toml` of the data directory, as the option documents.
            let settings = settings.unwrap_or_else(|| data.join(carry::settings::FILE));
            installing::run(&data, &settings, at.port)
        }
        Command::Run {
            data,
            flows,
            script,
            settings,
            port,
            new,
        } => {
            let carriers = match script {
                Some(script) => running::With::Script(script),
                // default: an omitted `--settings` is the `install.toml` of the data directory, as the option
                // documents.
                None => running::With::Settings(settings.unwrap_or_else(|| data.join(carry::settings::FILE))),
            };
            let flows = if flows.is_empty() {
                running::Flows::Carried
            } else {
                running::Flows::Directories(flows)
            };
            running::run(&data, &flows, carriers, port, new)
        }
        Command::Add {
            title,
            level,
            project,
            flow,
            depends_on,
            under,
            root,
            tags,
            continue_branch,
            continue_pull,
            texts,
            files,
            choices,
            why,
            waits_for,
            at,
        } => {
            let written = talk::Written {
                texts: &texts,
                files: &files,
                choices: &choices,
                paused: talk::Paused { why, waits_for },
            };
            match talk::new_item(title, level, project, flow, depends_on, tags, written) {
                Ok(item) => talk::ask(
                    at.port,
                    Asked::Add(NewItem {
                        continues: talk::continues(continue_branch, continue_pull),
                        under,
                        root,
                        ..item
                    }),
                ),
                Err(why) => {
                    eprintln!("{why}");
                    ExitCode::FAILURE
                }
            }
        }
        Command::Change { why, changes, at } => match talk::changes(&changes) {
            Ok(changes) => talk::ask(at.port, Asked::Change { why: why.why, changes }),
            Err(why) => {
                eprintln!("{why}");
                ExitCode::FAILURE
            }
        },
        Command::SetLevel { item, level, why, at } => one(at, why, ChangeAsked::Level { item, level }),
        Command::SetTitle { item, title, why, at } => one(at, why, ChangeAsked::Title { item, title }),
        Command::AddDependency {
            item,
            on,
            main,
            why,
            at,
        } => {
            let mut changes = vec![ChangeAsked::DependsOn { item, on }];
            if main {
                changes.push(ChangeAsked::Main { item, on });
            }
            talk::ask(at.port, Asked::Change { why: why.why, changes })
        }
        Command::SetMain { item, on, why, at } => one(at, why, ChangeAsked::Main { item, on }),
        Command::RemoveDependency { item, on, why, at } => one(at, why, ChangeAsked::NoLongerDependsOn { item, on }),
        Command::Tag { item, tag, why, at } => one(at, why, ChangeAsked::Tag { item, tag }),
        Command::Untag { item, tag, why, at } => one(at, why, ChangeAsked::Untag { item, tag }),
        Command::Reopen { item, why, at } => one(at, why, ChangeAsked::Reopen { item }),
        Command::List {
            tag,
            project,
            from,
            all,
            followed,
            at,
        } => talk::ask(
            at.port,
            Asked::List(talk::Listing {
                tag,
                project,
                from,
                all,
                followed,
            }),
        ),
        Command::Changes { since, at } => talk::ask(at.port, Asked::Changes { since }),
        Command::Pulls { project, from, at } => talk::ask(at.port, Asked::Pulls { project, from }),
        Command::Candidates { at } => talk::ask(at.port, Asked::Candidates),
        Command::Search { text, limit, at } => talk::ask(at.port, Asked::Search { text, limit }),
        Command::Observations {
            from,
            limit,
            tag,
            project,
            all,
            at,
        } => {
            let showing = talk::Showing { tag, project, all };
            talk::ask(at.port, Asked::Observations { from, limit, showing })
        }
        Command::AddObservation {
            project,
            reported_by,
            title,
            tags,
            text,
            file,
            at,
        } => match talk::new_observation(project, reported_by, title, tags, text, file.as_deref()) {
            Ok(observation) => talk::ask(at.port, Asked::AddObservation(observation)),
            Err(why) => {
                eprintln!("{why}");
                ExitCode::FAILURE
            }
        },
        Command::ChangeObservations { why, changes, at } => match talk::observation_changes(&changes) {
            Ok(changes) => talk::ask(at.port, Asked::ChangeObservations { why: why.why, changes }),
            Err(why) => {
                eprintln!("{why}");
                ExitCode::FAILURE
            }
        },
        Command::Talks {
            from,
            limit,
            project,
            at,
        } => talk::ask(at.port, Asked::Talks { from, limit, project }),
        Command::Talk {
            item,
            from,
            limit,
            whole,
            at,
        } => talk::ask(
            at.port,
            Asked::Talk {
                item,
                from,
                limit,
                whole,
            },
        ),
        Command::TalkSay {
            item,
            after,
            text,
            file,
            at,
        } => match talk::words_of(text, file.as_deref(), "A message") {
            Ok(text) => talk::ask(at.port, Asked::TalkSay { item, after, text }),
            Err(why) => {
                eprintln!("{why}");
                ExitCode::FAILURE
            }
        },
        Command::OverseerMessages {
            project,
            from,
            limit,
            whole,
            at,
        } => talk::ask(
            at.port,
            Asked::OverseerMessages {
                project,
                from,
                limit,
                whole,
            },
        ),
        Command::Tell {
            project,
            after,
            text,
            file,
            at,
        } => match talk::words_of(text, file.as_deref(), "What the overseer tells") {
            Ok(text) => talk::ask(at.port, Asked::Tell { project, after, text }),
            Err(why) => {
                eprintln!("{why}");
                ExitCode::FAILURE
            }
        },
        Command::Graph {
            item,
            down,
            up,
            depth,
            at,
        } => {
            let way = match (down, up) {
                (true, _) => Some("down"),
                (_, true) => Some("up"),
                _ => None,
            };
            talk::ask(at.port, Asked::Graph { item, way, depth })
        }
        Command::Tags { at } => talk::ask(at.port, Asked::Tags),
        Command::Text { item, block, whole, at } => talk::ask(at.port, Asked::Text { item, block, whole }),
        Command::Show {
            work,
            part,
            from,
            before,
            before_time,
            whole,
            at,
        } => talk::ask(
            at.port,
            Asked::Show {
                work,
                part,
                from,
                before,
                before_time,
                whole,
            },
        ),
        Command::Resume { work, all, why, at } => match (work, all) {
            (Some(work), false) => talk::ask(at.port, Asked::Act(work, Act::Resume { why })),
            _ => talk::ask(at.port, Asked::StartAll),
        },
        Command::Pause {
            work,
            all,
            why,
            waits_for,
            at,
        } => match (work, all) {
            (Some(work), false) => talk::ask(at.port, Asked::Act(work, Act::Pause { why, waits_for })),
            _ => talk::ask(at.port, Asked::PauseAll),
        },
        Command::Stop { now, yes, at } => talk::ask(at.port, Asked::Stop { now, yes }),
        Command::Cancel { work, why, at } => talk::ask(at.port, Asked::Cancel(work, why)),
        Command::Follow { work, why, at } => talk::ask(at.port, Asked::Act(work, Act::Follow { why })),
        Command::Unfollow { work, why, at } => talk::ask(at.port, Asked::Act(work, Act::Unfollow { why })),
        Command::Clear { work, upto, at } => talk::ask(at.port, Asked::Clear { work, upto }),
        Command::Write {
            work,
            block,
            text,
            file,
            value,
            why,
            at,
        } => {
            let content = match (text, file) {
                (Some(text), _) => text,
                (None, Some(file)) => match std::fs::read_to_string(&file) {
                    Ok(content) => content,
                    Err(e) => {
                        eprintln!("{}: {e}", file.display());
                        return ExitCode::FAILURE;
                    }
                },
                (None, None) if value.is_some() => String::new(),
                (None, None) => {
                    eprintln!("Nothing is given to write: write takes --text, --file or --value.");
                    return ExitCode::FAILURE;
                }
            };
            talk::ask(
                at.port,
                Asked::Act(
                    work,
                    Act::Write {
                        block,
                        content,
                        value,
                        why,
                    },
                ),
            )
        }
        Command::Fork {
            work,
            run,
            round,
            question,
            into,
            at,
        } => match std::fs::read_to_string(&question) {
            Ok(question) => talk::ask(
                at.port,
                Asked::Fork {
                    work,
                    run,
                    round,
                    question,
                    into,
                },
            ),
            Err(e) => {
                eprintln!("{}: {e}", question.display());
                ExitCode::FAILURE
            }
        },
        Command::Answer {
            work,
            question,
            version,
            option,
            at,
        } => {
            let act = Act::Answer {
                question,
                version,
                option,
            };
            talk::ask(at.port, Asked::Act(work, act))
        }
        Command::Remark {
            work,
            question,
            version,
            text,
            file,
            at,
        } => match talk::words_of(text, file.as_deref(), "A remark") {
            Ok(text) => {
                let act = Act::Remark {
                    question,
                    version,
                    text,
                };
                talk::ask(at.port, Asked::Act(work, act))
            }
            Err(why) => {
                eprintln!("{why}");
                ExitCode::FAILURE
            }
        },
        Command::Say {
            work,
            words,
            line,
            cell,
            at,
        } => {
            let to = match (line, cell) {
                (_, Some(cell)) => SpokenTo::Cell { cell },
                (Some(line), None) => SpokenTo::Line { line },
                (None, None) => unreachable!("the command line asks for a line or a cell"),
            };
            talk::ask(at.port, Asked::Act(work, Act::Say { to, words }))
        }
        Command::Wait { since, longest, at } => talk::ask(at.port, Asked::Wait { since, longest }),
        Command::LetGo { work, cell, halt, at } => {
            let act = match (cell, halt) {
                (_, Some(halt)) => Act::GoOn { halt },
                (Some(cell), None) => Act::LetGo { cell },
                (None, None) => unreachable!("the command line asks for a cell or a halt"),
            };
            talk::ask(at.port, Asked::Act(work, act))
        }
        Command::System { days, limit, at } => talk::ask(at.port, Asked::System { days, limit }),
    }
}

/// Asks for one change of an item, for its reason.
#[allow(clippy::print_stderr)] // the command line's own output, not the engine's log
fn one(at: At, why: Why, change: ChangeAsked) -> ExitCode {
    talk::ask(
        at.port,
        Asked::Change {
            why: why.why,
            changes: vec![change],
        },
    )
}

/// The names of the sources outside a work that write its blocks, which every definition is compiled against:
/// `dependencies`, `lot`, `start` and `session`, written by the engine's driver, `lot` as the work is given its
/// project's turn with the works checked and merged together with it, `start` as the owner starts the work and
/// `session` as it begins a new session of a line one of whose cells is given it;
/// `answer`, written by the engine's loop, a cell's own questions, as a question of it is asked, asked anew or
/// withdrawn and as the owner answers one; `asked`, as the questions and their answers come to stand otherwise;
/// `handed_in`, written by the engine's loop as the first run of a cell that dealt with something finishes; `main`,
/// written by the acts' watch of main on the host; `tree` and `head`, read by the carriers of the design tree and of the
/// work's head on a work's branch, written from outside or handed in with the round that committed them;
/// `expected_files`, handed in by the round of a line that may change the work as it ends, where the work's branch changes
/// a file of the project's expected values; `test_times`,
/// written by the engine's driver as a call of `run_tests` of the work ends, from what the work's runs of the project's
/// CI said of how long its tests took, `test_runs`, written by it as each of those calls ends, what the call asked
/// for and gave, and `fork_runs`, written by it as each call of `fork` ends, the same; and `words`, written by the engine's loop as the owner speaks to a cell, the
/// cell's own words. The records of entries the engine's driver keeps for a project's architect: `happened`, what in
/// the project needs the architect; `talks`, written as the owner says a message in the talk of one of the project's
/// items; `architects`, what the architects of other projects said to it; and `answering`, whether the architects
/// answer the owner's questions, written as the owner turns the switch of it. `overseer` is written by the overseer, the
/// session outside the engine, with `wf-agents write` ([`work::OVERSEER`]); the engine writes nothing of it.
const SOURCES: [&str; 20] = [
    "answer",
    "answering",
    "architects",
    "asked",
    "dependencies",
    "expected_files",
    "handed_in",
    "happened",
    "head",
    "lot",
    "main",
    "overseer",
    "session",
    "start",
    "fork_runs",
    "talks",
    "test_runs",
    "test_times",
    "tree",
    "words",
];

/// The names of the acts of the engine's own that carry out an engine cell: `start` makes the place a work is done
/// in, `check` checks the work before its merge, `mergeable` looks as the work's branch or main moves at whether the
/// work merges, `landable` looks at whether the commit the check passed lands as it is, `merge` merges it, `deliver`
/// says that a deliverable item, made of the items it depends on, is delivered, `conclude` says that a study is
/// concluded, `complete` says that a step outside the engine is done, `adopt` writes a version the owner answered that
/// the work is to follow as the cell's output, and `place` makes the directory of a work that follows main, at main's
/// head on no branch.
const ACTS: [&str; 10] = [
    "start",
    "check",
    "mergeable",
    "landable",
    "merge",
    "deliver",
    "conclude",
    "complete",
    "adopt",
    "place",
];

/// The names of the tools an agent may ask the engine for in its return: `query`, one read-only query on the engine's
/// records, `run_tests`, which runs named tests and checks, or all of them, where the host checks the work, `version`,
/// which gives a version of a datum the cell is given, `fork`, which asks a fork of a round of a work a
/// question, `look`, which gives views of the items as the engine works them out, and `act`, which changes a project's
/// items by a batch of acts. A cell may name them; the system prompt of its line tells of those its flow names, with
/// their words beside the flows (`agents/tools/`), and the form of the return holds them.
const TOOLS: [&str; 6] = ["act", "fork", "look", "query", "run_tests", "version"];

/// The agents' programs the engine may run its rounds with, by their names: Claude's command line, which is also the
/// program of every record kept before the records named a program, and Codex's command line.
fn programs() -> carry::Registry {
    carry::Registry::new(vec![Arc::new(claude::Claude), Arc::new(codex::Codex)], claude::NAME)
        .expect("each program has a name of its own")
}

/// What is written beside the flows, as the files a definition's source holds say it, which are the files compiling it
/// reads; or why they cannot be read. `dir` is the definition's directory, beside which `agents/` is: it only names
/// where the files were read from.
fn read_beside(dir: &Path, source: &Source) -> Result<flow::agents::Agents, String> {
    let root = dir
        .parent()
        .ok_or_else(|| format!("{}: no directory holds it", dir.display()))?;
    flow::agents::from_files(root, &flow::agents::held_in(&source.files))
}

/// What the engine has, by name, for a definition whose files beside the flows were read as `beside`. Of the parts of a
/// line's system prompt, the names of those that are not the line's own sets of rules, which no line names and no set of
/// rules takes, are those `agents/session.toml` beside the flows gives them (`flow::system::reserved`); where the files
/// beside the flows could not be read, none, and what would read them says why.
fn has(beside: Option<&flow::agents::Agents>) -> Has {
    let names = |names: &[&str]| names.iter().map(|n| n.to_string()).collect();
    let system = beside.map(flow::system::reserved);
    Has {
        sources: names(&SOURCES),
        texts: driver::texts(),
        cell_texts: driver::cell_texts(),
        values: driver::values(),
        acts: names(&ACTS),
        tools: names(&TOOLS),
        system: system.into_iter().flatten().collect(),
    }
}

/// What the engine has, by name, for the definition in this directory, whose source was read from it: [`has`] of what the
/// source's own files say is beside the flows.
fn has_of(dir: &Path, source: &Source) -> Has {
    // default: where what is beside the flows cannot be read there are no reserved names, as `has` says, and what would
    // read them says why.
    has(read_beside(dir, source).as_ref().ok())
}

#[allow(clippy::print_stderr)] // the command line's own output, not the engine's log
fn check(dir: &Path) -> ExitCode {
    let source = match flow::read(dir) {
        Ok(source) => source,
        Err(e) => {
            eprintln!("{}: {e}", dir.display());
            return ExitCode::FAILURE;
        }
    };
    // Where there is an `agents` directory beside the flows, what is in it names the parts of the system prompt the
    // definition may use: where it cannot be read, the parts are not checked, which the check does not say as it passes.
    // It is read once, from the files the source holds, which compiling the definition reads.
    let beside = read_beside(dir, &source);
    if let Some(root) = dir.parent().filter(|root| root.join("agents").is_dir())
        && let Err(why) = &beside
    {
        eprintln!(
            "{}: what is beside the flows cannot be read, so the parts of the system prompt are not checked: {why}",
            root.display()
        );
        return ExitCode::FAILURE;
    }
    // default: where what is beside the flows cannot be read there are no reserved names, as `has` says, and the check
    // above says why where there is an `agents` directory.
    match flow::compile(&source, &has(beside.as_ref().ok())) {
        Ok(compiled) => {
            let count = |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
            println!(
                "{} compiles: {}, {}, {}.",
                compiled.name,
                count(compiled.cells.len(), "cell", "cells"),
                count(compiled.blocks.len(), "block", "blocks"),
                count(compiled.tests.len(), "named test", "named tests"),
            );
            compiled.reminders.iter().for_each(|r| println!("{}", reminder_line(r)));
            ExitCode::SUCCESS
        }
        Err(faults) => {
            for fault in &faults {
                eprintln!("{}", line(fault));
            }
            ExitCode::FAILURE
        }
    }
}

/// A reminder as one line: its file, its field, and what the flow's writer may want to change there.
fn reminder_line(reminder: &Reminder) -> String {
    format!(
        "{} {}: the cell {} writes {} and neither reads nor watches it, so it is not given what it wrote before; read it where the cell brings it up to date",
        reminder.file, reminder.field, reminder.cell, reminder.block
    )
}

/// A fault as one line: its file, its field, and what is wrong there.
fn line(fault: &Fault) -> String {
    let at = if fault.field.is_empty() {
        fault.file.clone()
    } else {
        format!("{} {}", fault.file, fault.field)
    };
    format!("{at}: {}", words(&fault.what, &fault.field))
}

/// What is wrong, in words. Where it is wrong is told too, since a name given twice is one of two things: a name in a
/// list that stands in it again, and, at the field `tools` itself, a cell naming tools of its own where the flow's file
/// already gives them to every agent cell.
fn words(what: &FaultKind, field: &str) -> String {
    use FaultKind as F;
    match what {
        F::Unreadable { message } => format!("cannot be read: {}", message.trim_end()),
        F::OrderEmpty => "the order names no cell".to_string(),
        F::NoCellFile { cell } => format!("the order names {cell}, which has no file"),
        F::NotInOrder { cell } => format!("the cell {cell} has a file but is not named in the order"),
        F::Twice { name } if field == "tools" => {
            format!("the cell names {name} of its own, and the flow already gives its agent cells theirs")
        }
        F::Twice { name } if field.starts_with("reads[") || field.starts_with("every_agent.reads[") => {
            format!("{name} is watched already, and is given with what is watched")
        }
        F::Twice { name } => format!("{name} is named a second time in the same list"),
        F::TakenTwice { block, first, also } => {
            format!("{block} is taken by two names, {first} and {also}, which says twice how the cell takes it")
        }
        F::LimitOutOfRange { value } => {
            format!("the limit {value} is not a whole number from 1 to the largest count the engine keeps")
        }
        F::NoLine => "an agent's cell names no line to run in".to_string(),
        F::EngineHasLine { line } => format!("an engine's cell runs in no session, but names the line {line}"),
        F::NoSuchLine { line } => format!("the line {line} has no file lines/{line}.toml"),
        F::NoTask => {
            "an agent's cell has no task, or one of no words: its agent would be told nothing to do".to_string()
        }
        F::NoTaskFile { file } => format!("the task is written in {file}, which the flow's directory does not hold"),
        F::TaskFileEmpty { file } => format!("the task is written in {file}, which holds no words"),
        F::TaskFileOutside { file } => format!("the task is written in {file}, which is outside the flow's directory"),
        F::EngineHasTask => "an engine's cell has a task, which no agent reads".to_string(),
        F::NoAct => "an engine's cell names no act to carry it out".to_string(),
        F::AgentHasAct { act } => format!("an agent carries the cell out, but the cell names the act \"{act}\""),
        F::EngineHasEffort => "an engine's cell names a reasoning effort, which no agent runs at".to_string(),
        F::NoEffort => "an agent's cell names no reasoning effort for its rounds to run at".to_string(),
        F::EngineHasTools => "an engine's cell names tools, which no agent asks for".to_string(),
        F::UnknownAct { act } => format!("the engine has no act named \"{act}\""),
        F::UnknownTool { tool } => format!("the engine has no tool named \"{tool}\""),
        F::NoSuchRules { name } => {
            format!("the line names the rules {name}, but rules.toml beside the flows has no set {name}")
        }
        F::EnginePart { name } => {
            format!("the engine places {name} in every system prompt itself: a line names only its own sets of rules")
        }
        F::NoSuchEntryKind { name } => {
            format!("the line names the kind of entries {name}, but tree.toml beside the flows has no kind {name}")
        }
        F::ReadsOnlyAndTestsOnly => {
            "the line says its agents change only the project's tests, and that they only read, which changes no file"
                .to_string()
        }
        F::ValuesEmpty => "a choice has no values to choose from".to_string(),
        F::NoteNotByPeople { block } => format!("{block} is a note, but people do not write it"),
        F::NoteIsAChoice { block } => format!("{block} is a note, but it is a choice, and a note is words to a cell"),
        F::ChangedByWithoutSource { block } => {
            format!("{block} says who changes what its source writes, but no source outside the work writes it")
        }
        F::KeyWithoutSource { block, key } => {
            format!("{block} says {key}, how what its source writes is read, but no source outside the work writes it")
        }
        F::NoSuchBlock { block } => format!(
            "the block {block} is defined by no file of the flow: it has no blocks/{block}.toml and is not among the engine's data the flow names"
        ),
        F::NotAnOutput { block } => {
            format!("the cell must write {block} every time, but {block} is not among the blocks it may write")
        }
        F::NoSuchData { name } => {
            format!("the flow names {name} among the engine's own data, but no file of ../data/ defines {name}")
        }
        F::DefinedTwice { name, also } => format!("{name} is defined here and again in {also}"),
        F::MissingPlaceholder { placeholder } => format!("this must hold {placeholder}"),
        F::AsksWithNoAnswer { block } => {
            format!(
                "the cell writes {block}, its questions, but does not watch them: the owner's answer would run no cell"
            )
        }
        F::AsksAndCannotBeSpokenTo { block } => {
            format!(
                "the cell writes {block}, its questions, but watches no words of its own: the owner's words about its question would reach no cell"
            )
        }
        F::NotItsOwn { block } => {
            format!("the cell writes {block}, a block of the owner's answers or words that is not its own")
        }
        F::SpokenToAndAsksNothing { block } => {
            format!("the cell writes {block}, its words with the owner, but asks the owner nothing")
        }
        F::VerdictOfDialogues { verdict, dialogues } => format!(
            "the cell hands in {verdict}, its verdict, and judges in {}, so its points could go in more than one",
            dialogues.join(", ")
        ),
        F::VerdictWithoutDialogue { verdict } => {
            format!("the cell hands in {verdict}, its verdict, and judges in no dialogue its points could go in")
        }
        F::EntriesWithoutTree { block } => {
            format!("{block} names entries of the design tree, but no datum of the flow is the design tree")
        }
        F::EntriesNotLatest { block } => {
            format!("{block} names entries of the design tree, and is given only as its latest version")
        }
        F::NotARecord { block } => {
            format!("{block} is given as entries of a record, but is no record of entries, as a cell's words are")
        }
        F::CannotQueue { block } => format!(
            "{block} is given as the entries new to the cell, of which a run is told of the earliest so many, so the \
             cell must watch it, not write it, and no version of it may reach a round under way"
        ),
        F::LinesNotChecked { block } => format!(
            "{block} says the most lines a version holds, but no return is held to it: it is a choice, has a shape of \
             its own, or no agent's cell writes it"
        ),
        F::PageWordsEmpty { block } => {
            format!("{block} gives words the owner's page says of it, but they are empty")
        }
        F::PageWordsUnshown { block } => {
            format!("{block} gives words for a section of the card, but no section of the card draws it")
        }
        F::PageWordsPlace { block, place } => {
            format!(
                "{block} gives words the owner's page says of it that hold {{{place}}}, a place their key does not fill"
            )
        }
        F::WrittenByNoCell { block } => {
            format!("{block} gives words for the owner's page to show of a run's write of it, but no cell writes it")
        }
        F::NotQuestions { block } => {
            format!("{block} is given as its open and newly answered questions, but is no cell's questions")
        }
        F::CannotBeAskedIn { cell } => format!(
            "the engine cannot ask in {cell}: it must be an agent's cell, on a line that may change the work, with words of its own"
        ),
        F::CannotAskHowToSplit { question } => format!(
            "the cell names {question} as the question in which it asks how its work is to be split, but only an \
             agent's cell that writes questions of its own can ask it"
        ),
        F::SectionUntitled => "a section of the card has no title".to_string(),
        F::EmptySection { title } => format!("the section {title} of the card names no datum"),
        F::PartInSection { name } => {
            format!("a section of the card names {name}, a part the page shows of every work, and draws only data")
        }
        F::NoSuchCardPart { name } => {
            let parts: Vec<&str> = flow::CardPart::ALL.iter().map(|part| part.name()).collect();
            format!(
                "the card names {name}, which is no part the page shows of every work: those are {}",
                parts.join(", ")
            )
        }
        F::NeverNew {
            watched,
            block,
            needs,
            writers,
        } => {
            let writers: Vec<String> = writers.iter().map(|(cell, when)| format!("{cell} ({when})")).collect();
            format!(
                "the cell watches {watched}, but it runs only where {needs}, and each writer of {block} runs only where it cannot: {}; {watched} can never be new to it",
                writers.join("; ")
            )
        }
        F::EngineIsGiven { block } => {
            format!("an engine's cell says how it is given {block}, but it has no session")
        }
        F::RunByNothing => "nothing runs this agent's cell, so it would never be entered".to_string(),
        F::NoKind { block } => format!("the cell is given {block}, but does not say its kind"),
        F::NotWatched { block } => format!("there is a do for {block}, but {block} is not watched"),
        F::GatheredNotWatched { block } => format!("the cell gathers {block}, but {block} is not watched"),
        F::GatheredFromTheOwner { block } => {
            format!("the cell gathers {block}, by which the owner turns to it, which runs it at once")
        }
        F::NothingGathered => "the cell gathers nothing: gathers.data names no datum".to_string(),
        F::GatheringTakesTheTurn => {
            "the cell takes the turn of its project, and a work holding the turn lets it go while it waits to gather".to_string()
        }
        F::NoTime { text } => format!("{text:?} is no time such as 10m, longer than none"),
        F::NotGiven { block } => format!("the cell says how it is given {block}, but it is not given {block}"),
        F::NoWriter { block } => format!("nothing writes {block}: no cell of the order, no person and nothing outside"),
        F::NoReader { block } => {
            format!("nothing reads {block}: no cell, no condition, no test, and the page does not show it")
        }
        F::UnknownSource { block, source } => {
            format!("{block} is written by the source {source}, which the engine does not have")
        }
        F::MissingValue { block, source, values } => format!(
            "{block} is written by the source {source}, which writes {}, and it does not offer them as a choice",
            values.join(", ")
        ),
        F::MissingText { block, source, keys } => format!(
            "{block} is written by the source {source}, whose texts the engine fills, and its writes do not give {}",
            keys.join(", ")
        ),
        F::NotAChoice { block } => format!("a condition or a test reads {block}, which is not a choice"),
        F::NotAValue { block, is } => {
            format!("a condition or a test waits for {block} to be {is}, which is not one of its values")
        }
        F::DefaultNotAChoice { block } => {
            format!("{block} says what it counts as before it is written, and it is not a choice")
        }
        F::DefaultNotAValue { block, default } => {
            format!("{block} counts as {default} before it is written, which is not one of its values")
        }
        F::NothingButNotAValue { block, value } => {
            format!(
                "{block} says what a return with {value} holds nothing else but, and {value} is not one of its values"
            )
        }
        F::NothingButNotAnOutput { block, value, output } => {
            format!("{block} says a return with {value} may hold {output}, which no cell that writes {block} may write")
        }
        F::BlockNamedTest => {
            "a block is named test, which a cell's when and requires take for a named test".to_string()
        }
        F::EmptyCondition => "a table of no keys says nothing that must hold".to_string(),
        F::GroupNameTaken { group } => format!("the group {group} has the name of a block or a datum of the flow"),
        F::GroupEmpty { group } => format!("the group {group} names no block"),
        F::ConditionOnOwnOutput { block } => format!(
            "the condition reads {block}, which the cell itself writes and another writes too: the cell would decide \
             by what it writes itself, beside another, whether it runs"
        ),
        F::ConditionNotWrittenBefore { block } => {
            format!("the condition reads {block}, which neither a cell before this one, people nor the outside write")
        }
        F::EndHasCondition => {
            "the cell is the last that ends the work and has a condition: the walk, coming to the end of the flow, must \
             come to a cell that always runs; a cell that ends the work before it may have one"
                .to_string()
        }
        F::UndeclaredTest { test } => format!("the test {test} has no file tests/{test}.toml"),
        F::ReadsEmpty { test } => format!("the test {test} reads no block"),
        F::TestNamesNoValue { test } => format!("the test {test} names no value to look for: it has no is"),
        F::ContentTestNamesValue { test } => {
            format!("the test {test} looks for content, and names a value to look for, which it does not read")
        }
        F::AnswerNamesValue { test } => format!(
            "the test {test} looks for an answer, and names a value to look for in what it reads: what it looks for is \
             the option of its question"
        ),
        F::AnswerNamesNoQuestion { test } => {
            format!(
                "the test {test} looks for an answer and names no question: it has no question, or one with no name"
            )
        }
        F::QuestionOfAnotherKind { test } => {
            format!("the test {test} names a question, which only a test of the kind answered reads")
        }
        F::NoCellToAskIn { test, cell } => format!(
            "the test {test} has its question asked in {cell}, which is no cell of the order with questions of its own"
        ),
        F::NoSuchOption { test, option } => {
            format!("the test {test} looks for option {option}, which is none of its question's, counted from one")
        }
        F::QuestionUnworded { test } => format!(
            "the test {test} looks for an answer and leaves a word of its question out: its ask, its options, or an \
             option's does or follows is missing or empty"
        ),
        F::TooFewOptions { test, options } => {
            format!("the test {test} gives its question {options} options, and a question is a choice of two or more")
        }
        F::NotWrittenByCellAskedIn { test, block, cell } => format!(
            "the test {test} reads {block}, which {cell}, the cell its question is asked in, does not write: the \
             answer that asks for a change would run a cell that could not make it"
        ),
        F::AnswerReadsOutside { test, block } => format!(
            "the test {test} reads {block}, which a person or a source outside the work writes: no run finishes having \
             written it, so its question would not be asked"
        ),
        F::QuestionNamedTwice { test, question, also } => {
            format!("the test {test} names the question {question}, which the test {also} names as well")
        }
        F::ProtectedQuestion { test, question } => format!(
            "the test {test} names the question {question}, which is the name of the question the engine asks of a \
             change to the paths a project protects"
        ),
        F::AnswerRequired { test } => format!(
            "the cell requires the test {test}, of an answer: its question does not wait, so a precondition on it \
             would hold the work while the question says the work goes on"
        ),
        F::UnusedTest { test } => format!("no cell uses the test {test}"),
        F::TestOnOwnOutput { test, block } => format!(
            "the test {test} reads {block}, which the cell itself writes: the cell would decide by what it writes itself \
             whether the work waits before it, or, beside another writer, whether it runs"
        ),
        F::TestNotWrittenBefore { test, block } => {
            format!("the test {test} reads {block}, which neither a cell before this one, people nor the outside write")
        }
        F::TestWrittenAfter { test, block, cell } => {
            format!("the test {test} reads {block}, which {cell}, a cell after this one, writes")
        }
        F::StandingWrittenByTwo { test, block, cell } => format!(
            "the test {test}, of what stands, reads {block}, which {cell} writes as well as a cell before it: a \
             skipped cell's write would hide the other's word"
        ),
        F::NotACellId { id } => format!("{id} is no cell's id, its stage's initials and a number"),
        F::IdGivenTwice { id } => format!("the renumbering gives {id} to two cells"),
        F::IdToItself { id } => format!("the renumbering gives {id} the id it had"),
        F::MovedAndTakenOut { id } => format!("the renumbering both moves {id} and takes it out"),
        F::IdStillHeld { id } => format!(
            "the renumbering gives {id}, which a cell of its stage still had: the same renumbering moves or takes out \
             that cell"
        ),
        F::Flow(fault) => format!("the deciding code refuses the cells as a flow: {fault:?}"),
    }
}

/// The address the flow page is printed at: the page shows the view its address's hash names, and this server serves
/// the flow alone.
fn flow_page(address: SocketAddr) -> String {
    format!("http://{address}/#/flow")
}

/// The address a listener bound at `asked` is at, which is not `asked` where the port asked for is 0; why where the
/// address it is bound to cannot be read, and the one asked for is not printed in its place.
fn bound(asked: SocketAddr, read: std::io::Result<SocketAddr>) -> Result<SocketAddr, String> {
    read.map_err(|e| format!("{asked} is bound, and the address it is bound to cannot be read: {e}"))
}

#[test]
fn an_address_a_listener_cannot_say_is_why_and_not_the_one_asked_for() {
    let asked = SocketAddr::from((Ipv4Addr::LOCALHOST, 0));
    let at = SocketAddr::from((Ipv4Addr::LOCALHOST, 7490));
    assert_eq!(
        bound(asked, Ok(at)),
        Ok(at),
        "the address it is bound to is the one printed"
    );
    let why = bound(asked, Err(std::io::Error::other("no such socket"))).unwrap_err();
    assert_eq!(
        why,
        "127.0.0.1:0 is bound, and the address it is bound to cannot be read: no such socket"
    );
}

#[test]
fn a_name_given_twice_says_where_it_was_given_twice() {
    let twice = |name: &str, field: &str| words(&FaultKind::Twice { name: name.to_string() }, field);
    assert_eq!(
        twice("query", "tools[2]"),
        "query is named a second time in the same list"
    );
    assert_eq!(
        twice("tools", "tools"),
        "the cell names tools of its own, and the flow already gives its agent cells theirs"
    );
    assert_eq!(
        twice("brief", "reads[0]"),
        "brief is watched already, and is given with what is watched"
    );
}

#[test]
fn a_block_taken_by_two_names_says_both_names() {
    let taken = |block: &str, first: &str, also: &str| {
        let what = FaultKind::TakenTwice {
            block: block.to_string(),
            first: first.to_string(),
            also: also.to_string(),
        };
        words(&what, "reads[0]")
    };
    assert_eq!(
        taken("draft", "outline", "draft"),
        "draft is taken by two names, outline and draft, which says twice how the cell takes it"
    );
    assert_eq!(
        taken("note", "outline", "papers"),
        "note is taken by two names, outline and papers, which says twice how the cell takes it"
    );
}

// The names that no set of a flow's rules may take, those the parts of the system prompt that are not the line's own are
// given, are read from the files the definition's source holds and not from the directory again: a text of the engine's
// that the held `session.toml` names another way is reserved under that name, and the directory is as it was. Fails
// where the names are read from the disk.
#[test]
fn the_names_reserved_to_the_system_prompt_are_those_of_the_files_the_source_holds() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow/engineer");
    let mut source = flow::read(&dir).expect("the flow is read");
    let named = "words = \"how_you_work_here.md\"";
    let session = source
        .files
        .get_mut("../agents/session.toml")
        .expect("the source holds the parts of the session");
    assert!(session.contains(named), "{session}");
    *session = session.replace(named, "words = \"renamed.md\"");
    let text = source.files["../agents/how_you_work_here.md"].clone();
    source.files.insert("../agents/renamed.md".to_string(), text);
    let held = has_of(&dir, &source).system;
    assert!(
        held.contains("renamed.md") && !held.contains("how_you_work_here.md"),
        "{held:?}"
    );
    let disk = has_of(&dir, &flow::read(&dir).expect("the flow is read")).system;
    assert!(
        disk.contains("how_you_work_here.md") && !disk.contains("renamed.md"),
        "{disk:?}"
    );
}

#[test]
fn the_flow_page_is_printed_at_the_flow_view() {
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, 7490));
    assert_eq!(flow_page(address), "http://127.0.0.1:7490/#/flow");
}

/// The name a flow is listed under by `flow page`: the name its definition gives, or, where it does not compile, the
/// name of its directory.
fn listed_as(dir: &Path) -> String {
    let compiled = flow::read(dir)
        // default: the name is only a list label (documented as the directory's name where the flow does not compile),
        // and the page shows the unreadable or faulty definition itself when it is opened.
        .ok()
        // default: the name is only a list label (documented as the directory's name where the flow does not compile),
        // and the page shows the unreadable or faulty definition itself when it is opened.
        .and_then(|source| flow::compile(&source, &has_of(dir, &source)).ok());
    match compiled {
        Some(compiled) => compiled.name,
        None => dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            // default: the name is only a list label (documented as the directory's name where the flow does not
            // compile), and the page shows the unreadable or faulty definition itself when it is opened.
            .unwrap_or_default(),
    }
}

/// The flows `flow page` offers, one for each directory in the order given, or why two of them cannot be: the page
/// finds a flow by its name, so a name given twice would hide one of them.
fn offered(dirs: &[PathBuf]) -> Result<web::Flows, String> {
    let mut offered: Vec<web::Offered> = Vec::new();
    for dir in dirs {
        let name = listed_as(dir);
        if offered.iter().any(|earlier| earlier.name == name) {
            return Err(format!(
                "{}: another directory given holds a flow named {name}, and the page finds its flows by their names",
                dir.display()
            ));
        }
        let in_dir = dir.clone();
        offered.push(web::Offered::dir(
            name,
            dir.clone(),
            Box::new(move |source: &Source| has_of(&in_dir, source)),
        ));
    }
    Ok(web::Flows(offered))
}

#[allow(clippy::print_stderr)] // the command line's own output, not the engine's log
fn page(dirs: Vec<PathBuf>, port: u16) -> ExitCode {
    let flows = match offered(&dirs) {
        Ok(flows) => flows,
        Err(why) => {
            eprintln!("{why}");
            return ExitCode::FAILURE;
        }
    };
    let shown = (dirs.iter())
        .map(|dir| dir.display().to_string())
        .collect::<Vec<_>>()
        .join(", ");
    let runtime = match tokio::runtime::Builder::new_multi_thread().enable_all().build() {
        Ok(runtime) => runtime,
        Err(e) => {
            eprintln!("the server cannot start: {e}");
            return ExitCode::FAILURE;
        }
    };
    runtime.block_on(async move {
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let listener = match tokio::net::TcpListener::bind(address).await {
            Ok(listener) => listener,
            Err(e) => {
                eprintln!("{address}: {e}");
                return ExitCode::FAILURE;
            }
        };
        // The address bound, which is not the one asked for where the port asked for is 0.
        let address = match bound(address, listener.local_addr()) {
            Ok(bound) => bound,
            Err(why) => {
                eprintln!("{why}");
                return ExitCode::FAILURE;
            }
        };
        println!("The flow page of {shown} is at {}", flow_page(address));
        match web::serve(listener, web::router(flows), page::FILES).await {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("the server stopped: {e}");
                ExitCode::FAILURE
            }
        }
    })
}

// The build script's own code, which the tests of the program hold to what it should do: it is not part of the program.
#[cfg(test)]
#[path = "tests/commit.rs"]
mod commit;

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    // The binary registers each agents' program the installation may name: Claude's command line, which ran the
    // records kept before tries named their program, and Codex's. Fails where a program is left out, which an
    // installation could then not run its rounds with.
    #[test]
    fn the_binary_registers_claude_and_codex() {
        let registered = programs();
        assert_eq!(registered.names().collect::<Vec<_>>(), [claude::NAME, codex::NAME]);
        assert_eq!(registered.earlier().name(), claude::NAME);
    }

    #[test]
    fn the_version_says_the_commit_the_build_was_given_or_unknown() {
        let commit = commit::commit(option_env!("WF_BUILD_COMMIT"));
        assert_eq!(VERSION, format!("{} ({commit})", env!("CARGO_PKG_VERSION")));
        assert_eq!(Cli::command().get_version(), Some(VERSION));
    }
}
