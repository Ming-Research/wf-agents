//! The top-level commands and the parser Clap generates for them.

use super::{At, FlowCommand, PORT, SettingsCommand, Why, talk};
use clap::Subcommand;
use std::path::PathBuf;

#[derive(Subcommand)]
pub(super) enum Command {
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
    /// nothing is wrong; lets the engine finish its rounds and drain its merge queue, then waits until its process has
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
        /// The pause waits on the owner, and --why says what they are to decide: the owner's count of what waits on
        /// them has it, and only the owner or the overseer lets the work on.
        #[arg(long = "waits-on-owner", requires = "why")]
        waits_on_owner: bool,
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
    /// Send one message on the architect's side. Only the recipient is notified. Other participants can
    /// read the conversation in the item. The owner can receive messages even after work ends.
    TalkSay {
        item: u64,
        /// The owner (owner) or the name of one receiving line of this item.
        #[arg(long)]
        to: String,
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
    /// Withdraws an owner wait without releasing the work. Give the reference shown by `wf-agents show`.
    WithdrawOwnerWait {
        work: u64,
        reference: String,
        #[command(flatten)]
        at: At,
    },
    /// Pauses a work: no round of it begins but those of a run that answers a note, a person's words to its cell, and
    /// the one under way ends. The pause may say why it is kept, and the items it waits for to merge or be cancelled:
    /// `wf-agents list`, `show` and `candidates` say them, `wf-agents wait` says once that each has ended, and only
    /// `wf-agents resume` lets the work on. The work gives up its turn to merge once its round ends.
    /// With --all, pauses the works going on in one batch. Works already in line can still check and merge into main
    /// until they need an agent or a person. Use `wf-agents resume --all` to resume the batch.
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
        /// The pause waits on the owner, and --why says what they are to decide: the owner's count of what waits on
        /// them has it, and only the owner or the overseer lets the work on.
        #[arg(long = "waits-on-owner", requires = "why", conflicts_with = "all")]
        waits_on_owner: bool,
        #[command(flatten)]
        at: At,
    },
    /// Stops the engine after rounds under way finish and works already in line check and merge into main.
    /// No new agent round begins and no approval is skipped. Says each round it waits for,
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
    /// cost, and the share of the session its first request read from the cache. Gives one page of omitted rounds and
    /// the command for the next page when more remain.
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
    /// Reads the next page of omitted rounds of a fork already made.
    ForkLater {
        /// The continuation mark printed with the previous page.
        mark: String,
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
    /// worked out; a work that waits for the overseer, with the items it still waits for and where each stands; a
    /// project's red main, the works paused together and the wait every work shares; and what holds work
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
    /// Lets one stopped exchange continue. Only the owner or overseer may do so.
    /// Use the sender, receiving line and pending input version shown by `wf-agents show`.
    ReleaseExchange {
        work: u64,
        sender: String,
        recipient: String,
        version: u64,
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
