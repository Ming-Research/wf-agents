//! The top-level commands and the parser Clap generates for them.

use super::{At, FlowCommand, HookCommand, PORT, SettingsCommand, Why, talk};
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
    /// Says of each path the project's declaration gives a ceiling (`[protected.ceilings]`) how many characters its
    /// agents are sent of it, the ceiling, by how many it grew, and the commits that changed it. It reads the
    /// repository alone, so that a change merged outside the engine is said as well.
    Texts {
        /// The project's repository.
        #[arg(long, default_value = ".")]
        repo: PathBuf,
        /// The branch whose head is read.
        #[arg(long, default_value = "main")]
        branch: String,
        /// Since when what grew is counted, as git reads a time.
        #[arg(long, default_value = "1 day ago")]
        since: String,
    },
    /// What the hooks of the agents' programs run, which the engine writes into each round.
    #[command(subcommand)]
    Hook(HookCommand),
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
    /// Adds an item with its work, which starts by itself once it is in the running scope (open, or depended on by a
    /// running item of its project), nothing it stands under holds it, and a slot of its project is free, in the order of its siblings: it goes last among them (`wf-agents
    /// order` moves it). It says where it stands: --under the item of its own project that waits for it, or --root where
    /// its project has no root yet.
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
        /// Adds it as the root of its project's tree: only an item on the architect's flow (`root = "architect"` in its
        /// `flow.toml`) may be one, only where the project has none, and no other may stand with no item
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
        #[command(flatten)]
        at: At,
    },
    /// Makes several changes of items at once, for one reason: in the order given, each judged against what those
    /// before it make, all of them or none. Each is ITEM:KIND or ITEM:KIND=VALUE, the kind one of title=TEXT,
    /// level=LEVEL, depends-on=ITEM, no-longer-depends-on=ITEM, main=ITEM (`ITEM:main=ON` makes ITEM the one ON is
    /// drawn under, and ITEM must already depend on ON), tag=TAG, untag=TAG, continue-branch=BRANCH,
    /// continue-pull=PULL, no-longer-continues, account=ACCOUNT (every round of the item's work runs under that
    /// account, of whichever agents' program it was added for, with that program's model of the item's level; where
    /// its usage limit stands the work waits for it and takes no other account), no-account, hold-before-merge (the work
    /// stops before the check that precedes the merge, and goes on once the owner lets it merge) and
    /// no-hold-before-merge, queue-first (the item's work goes first in its project's merge queue: the next lot lists it
    /// ahead of the works that wait, and it passes every check as they do) and no-queue-first, cancel, merged-outside=PULL (the item's work was done and merged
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
    /// Makes an item depend on another, until its work ends: its work then waits for that one to end as well, and for
    /// nothing where that one has ended already. A work that has started finishes the round it has under way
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
    /// dependency on an item is its main one. Where the main one is taken away, or another comes before it in the
    /// order, the earliest made of those left that come first takes its place: of an item of the item's own project
    /// first, and among those of an item not cancelled first. A dependency of an item of another project is the main
    /// one only where no item of the item's own project depends on it. `wf-agents show` and `graph` say which
    /// dependency is the main one.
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
    /// Reopens a cancelled item: its work goes on from its records while it is in the running scope and not on hold,
    /// making its place again on the branch it kept; the items that depend on it wait for it again, a work that has
    /// started where it stands. Refused while an item that merged, or one whose merge is under way, depends on
    /// it, or while its cancel still lets go of what its work held.
    Reopen {
        item: u64,
        #[command(flatten)]
        why: Why,
        #[command(flatten)]
        at: At,
    },
    /// Says which items are open in the running scope and how many slots of each project are held, how many items of each
    /// project are in each state, and lists the items that have not ended, each with what its work does now, at most a
    /// hundred from the first given, and how many that ended it leaves out. A work its item's hold keeps back says the
    /// hold first: the item it was put on where that is another, who put it on, since when and why, and then what else
    /// it waits for. A line gives the first line of each text it holds, cut to 240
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
        /// The items that ended as well.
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
        /// The number of the observation to give from, with or without the O, going down to the older ones; the newest
        /// where none is given.
        #[arg(long, value_name = "NUMBER", value_parser = talk::observation_from)]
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
    /// Adds an observation: what an architect came across, of the project whose architect is to sort it, and reported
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
    /// With --project instead of an item, the background of each item of the project that has not ended, with its title
    /// and what it depends on, a page at a time.
    Text {
        #[arg(required_unless_present = "project")]
        item: Option<u64>,
        block: Option<String>,
        #[arg(long, requires = "block")]
        whole: bool,
        /// The project whose unended items' backgrounds to give.
        #[arg(long, conflicts_with = "item")]
        project: Option<String>,
        /// The number of the item the page begins with, as the page before said.
        #[arg(long, requires = "project")]
        from: Option<u64>,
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
    /// runs and its sessions the latest first, back from a time or a place of its history. Its questions give the first
    /// line of what each asks; `show <work> questions --name NAME` gives one whole.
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
        /// With the part `questions`, the one question of this name, whole: every line of what it asks, its options,
        /// the answer and its reason, and the remark; of one withdrawn, what it last asked.
        #[arg(long, requires = "part", conflicts_with = "from", value_name = "NAME")]
        name: Option<String>,
        /// Give each free text of the work whole.
        #[arg(long, conflicts_with = "part")]
        whole: bool,
        #[command(flatten)]
        at: At,
    },
    /// Lets a work on from the engine's pause, as after a round that failed: its rounds begin again. The letting on
    /// may say why: `wf-agents show` says it with who let the work on.
    Resume {
        work: u64,
        /// Why the work is let on, in a sentence, such as what was mended.
        #[arg(long)]
        why: Option<String>,
        #[command(flatten)]
        at: At,
    },
    /// Puts an item on hold, for this reason: its work begins no round until it is let go on, nor does any item of its
    /// project that only items on hold wait for, which shows as on hold with this one. What items of other projects
    /// depend on changes nothing. A round under way ends, and gives back its slot. A
    /// project's root is put on hold as any item, and holds every item of the project, its architect's work too. An
    /// item on hold with another is put on a hold of its own the same way, and stays on hold when that one is let go.
    Hold {
        item: u64,
        #[command(flatten)]
        why: Why,
        #[command(flatten)]
        at: At,
    },
    /// Lets an item put on hold go on: only its own hold is lifted, and an item that depends on it and is on hold
    /// stays so. An item on hold only with another has no hold of its own to lift: it is let go on with that one.
    Unhold {
        item: u64,
        #[command(flatten)]
        why: Why,
        #[command(flatten)]
        at: At,
    },
    /// Moves an item among those the item it stands under depends on: before another of them, first or last. The free
    /// slots of a project go to its items in that order, depth first from its root.
    Order {
        item: u64,
        /// The item it stands under, whose order it moves in.
        #[arg(long, value_name = "ITEM")]
        under: u64,
        /// The item it goes before.
        #[arg(long, value_name = "ITEM", required_unless_present_any = ["first", "last"], conflicts_with_all = ["first", "last"])]
        before: Option<u64>,
        /// It goes before every other.
        #[arg(long, conflicts_with = "last")]
        first: bool,
        /// It goes after every other.
        #[arg(long)]
        last: bool,
        #[command(flatten)]
        why: Why,
        #[command(flatten)]
        at: At,
    },
    /// Puts the layer of an item, the items it depends on that have not ended, in an order: every one of them, each
    /// named once, the first to be done first. The free slots of a project go to its items in that order. Refused,
    /// naming them, where an item of the layer is left out or one named is not of it; only the items that must move
    /// are moved. `wf-agents layer` lists the layer in its order.
    OrderLayer {
        /// The item whose layer it is.
        item: u64,
        /// The items of the layer, in the order they are to stand in.
        #[arg(required = true, value_name = "ITEM")]
        items: Vec<u64>,
        #[command(flatten)]
        why: Why,
        #[command(flatten)]
        at: At,
    },
    /// The items an item depends on, in their order, a page of fifty: those that have not ended, each with its place in
    /// the order, its flow and level and how it stands (running, whether it holds a slot, waiting for items, on hold
    /// and by which item's hold, or outside the running scope), then those that have ended, which have no place. The
    /// line after them says how many more there are and the command that gives them.
    Layer {
        item: u64,
        /// The number in the list to give from, the first being one; the first where none is given.
        #[arg(long, value_name = "NUMBER")]
        from: Option<usize>,
        #[command(flatten)]
        at: At,
    },
    /// Opens an item in the running scope: it and every item of its project it depends on, directly or through items
    /// that run, run where they are not on hold. Items of other projects it depends on run only as their own project
    /// is opened. The answer says what came to run in each project and what it waits for elsewhere. With --all, opens
    /// the root of every project: everything runs that is not on hold, the architects among it. The owner opens items,
    /// or the overseer on their word.
    Open {
        #[arg(required_unless_present = "all", conflicts_with = "all")]
        item: Option<u64>,
        #[arg(long)]
        all: bool,
        #[command(flatten)]
        at: At,
    },
    /// Closes an item in the running scope: what it brought into the scope, within its project, runs no more unless
    /// another open item brings it. With
    /// --all, closes every item: nothing runs. A round under way ends, and a check or merge under way goes on to its
    /// end.
    Close {
        #[arg(required_unless_present = "all", conflicts_with = "all")]
        item: Option<u64>,
        #[arg(long)]
        all: bool,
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
    /// Ends the agent's round of a work that is under way, saying why: what it was doing is lost and the run is given
    /// it again. As after any round cut off, the work first waits for the owner where what the round cost is not known,
    /// or takes the work over its budget. The owner and the overseer do this, for a round that is stuck or goes wrong.
    /// An act of the engine's own, a check or a merge, is not ended.
    EndRound {
        work: u64,
        /// Why the round is ended, in a sentence; kept with the round.
        #[arg(long)]
        why: String,
        #[command(flatten)]
        at: At,
    },
    /// Cancels one measurement of a call of the tests under way, saying why: what is left of it is not run, and the
    /// call goes on with the rest. The owner and the overseer do this, for a measurement that was asked for more than
    /// is needed. `wf-agents show` gives the calls' halts.
    CancelMeasure {
        work: u64,
        /// The halt of the call of `run_tests`, as `wf-agents show` numbers it.
        call: u64,
        /// The measurement's name.
        name: String,
        /// Its place among those the call names, the first being 0, where it names it more than once.
        #[arg(long)]
        place: Option<usize>,
        /// Why it is cancelled, in a sentence; kept with the cancel and told to the agent.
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
        #[arg(long, required_unless_present = "preview")]
        question: Option<PathBuf>,
        /// The block of the session's return that holds a text, in which the fork writes its answer, and says why
        /// where it has nothing to point out.
        #[arg(long, required_unless_present = "preview")]
        into: Option<String>,
        /// Asks no fork: says whether the round can be forked, what its session held, whether the cache still holds it,
        /// what a fork may cost and the blocks `--into` may name.
        #[arg(long, conflicts_with_all = ["question", "into"])]
        preview: bool,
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
    /// option, counted from one. A question of the item's talk is answered by the name `item-question-N` and its own
    /// version, by the overseer for the owner, unless an option of it acts on whether the item starts.
    Answer {
        work: u64,
        /// The question's name; `item-question-N` is the question of message N in the item's talk.
        question: String,
        version: u64,
        option: u64,
        /// Why you answer for the owner, such as where the owner told you to: it is kept with the answer and shown.
        #[arg(long)]
        why: String,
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
    /// for, by why, and each question the owner may answer ahead; each question the architect left to the owner, in a
    /// line of its own, given as it is left whether or not it holds its work, and again only where it is asked in a new
    /// version and left again (`wf-agents reserved` gives them all); a work at fault, stalled, or whose state cannot be
    /// worked out; a work that waits for the overseer, with the items it still waits for and where each stands; a
    /// project's red main and the wait every work shares; and what holds work back with no one asked: a project's
    /// turn to check and merge held by a work whose round or call has been under way longer than `wait.turn_minutes`
    /// while others wait for it, a round or call that has waited for a runner longer than `wait.queued_minutes`, and an
    /// item that stands at a root of its project and is no deliverable; and an item whose talk holds words of the owner's
    /// that the architect has not answered (`wf-agents talks`), and a work with questions the owner may answer whose latest
    /// version has no remark of the architect's (`wf-agents remark`). A work that ended, and one that came to wait for
    /// items none of which is going on, are said once, as they come. A work its item's hold holds back is said only
    /// where it waits on the owner. A question is said again only where its words or options change, with how long it
    /// has stood since it was first asked so. With no mark, it gives everything that stands, most pressing first, at
    /// once where something stands. With the mark of the last call, it answers as soon as there is something that mark
    /// has not seen, a thing that came to stand or that changed in what is to be done about it, and never again for a
    /// thing that stands as it did; it says the mark to give next time, and nothing that happens between two calls is
    /// lost. `--for 0` with no mark says everything that stands and does not wait.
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
    /// The questions the architect left to the owner that the owner has not answered, of every work of every project
    /// that has not ended, those first asked longest ago first: each with its item and work, its name and version,
    /// whether it holds the work, how long ago it was first asked as it is asked now, and what the architect said. At
    /// most twenty are given; where there are more, the line after them says how many and the command that gives them.
    Reserved {
        /// The place to go on after, as the last answer gave it.
        #[arg(long, value_name = "PLACE")]
        after: Option<String>,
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
    /// is said. `system usage` and `system windows` say what they took, grouped, and against the accounts' windows.
    #[command(args_conflicts_with_subcommands = true)]
    System {
        #[command(subcommand)]
        of: Option<SystemOf>,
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

/// What `system` says besides how the system ran.
#[derive(Subcommand)]
pub(crate) enum SystemOf {
    /// What rounds, keep-warm pings and forks took over the last days, grouped: the dearest first, or the latest day
    /// first where grouped by day. Days are in UTC.
    Usage {
        /// How many days the span goes back from now.
        #[arg(long, default_value_t = 7)]
        days: u64,
        /// What to group by, comma separated: day, account, program, model, project, cell, kind.
        #[arg(long, default_value = "model,program")]
        by: String,
        /// The most groups listed.
        #[arg(long, default_value_t = 20)]
        limit: usize,
        #[command(flatten)]
        at: At,
    },
    /// Whether the engine may move to another account at a usage limit, who switched it and when, and the latest moves.
    Accounts {
        #[command(flatten)]
        at: At,
    },
    /// Each cycle of each window of the accounts over the last days: when it began and ended, the most of it used, and
    /// what was spent under its account in it.
    Windows {
        /// How many days the span goes back from now.
        #[arg(long, default_value_t = 7)]
        days: u64,
        /// The one account to show, by its name.
        #[arg(long)]
        account: Option<String>,
        /// The most cycles listed.
        #[arg(long, default_value_t = 20)]
        limit: usize,
        #[command(flatten)]
        at: At,
    },
}
