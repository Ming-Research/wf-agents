//! The `wf-agents` command. Each part of the system adds its subcommands here.
//!
//! - `reference`: `wf-agents help`, the whole reference of the command line.
//! - `running`: `wf-agents run`, the engine as a process.
//! - `installing`: `wf-agents install`, the build of main's head put in the place of this program.
//! - `carried`: the flows the program carries, which `wf-agents run` takes out to run.
//! - `open_files`: the limit of the files the engine may hold open, which it raises as it starts.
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

mod applying;
mod carried;
#[expect(
    clippy::large_unopt_stack_frames,
    reason = "Clap generates a large debug parser for these commands. It runs once on the main thread before the engine starts."
)]
mod command;
#[allow(clippy::print_stderr)] // the command line's own output, not the engine's log
mod installing;
#[cfg(test)]
#[path = "tests/names.rs"]
mod names;
mod open_files;
mod processor;
#[cfg(test)]
#[path = "tests/progress_tools.rs"]
mod progress_tools;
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

use crate::command::{Command, SystemOf};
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
enum HookCommand {
    /// Judges a use of a tool that the agents' program tells of on the standard input, as JSON, and prints the denial
    /// where it is refused. It reads nothing but that input and the rules given; it fails where either cannot be read.
    Refuse {
        /// What is refused and why, as JSON.
        rules: String,
    },
}

/// The variable the engine gives every agents' program it starts, as `agents/refused.toml` beside the flows says, which
/// has this program refuse an agent what reaches the engine or its data.
const AGENT: &str = "WF_AGENTS_AGENT";

/// Whether an agent may run the command: one that reads and writes only what it is given. An agent's commands on the
/// works go through its return, by the tools its flow gives it.
fn for_agents(command: &Command) -> bool {
    matches!(command, Command::Help { .. } | Command::Flow(_) | Command::Hook(_))
}

/// Prints the denial of the use of a tool the standard input tells of, where the rules refuse it.
#[allow(clippy::print_stdout, clippy::print_stderr)] // the command line's own output, not the engine's log
fn hook(rules: &str) -> ExitCode {
    let read = serde_json::from_str::<program::refuse::Rules>(rules).and_then(|rules| {
        let input: serde_json::Value = serde_json::from_reader(std::io::stdin().lock())?;
        Ok(program::refuse::judge(&rules, &input))
    });
    match read {
        Ok(why) => {
            if let Some(why) = why {
                println!("{}", program::refuse::denial(&why));
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("the use of a tool cannot be judged: {e}");
            ExitCode::FAILURE
        }
    }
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
    /// Writes the definition in a directory to a file as the owner's flow page gives it (`GET /api/v1/flows/<name>`),
    /// one value to a line with the keys in the order of their names, which is the form the page's tests keep their
    /// copy of the engineer flow in (`client/src/graph/engineer-flow.json`): run it where a change to the flow's words
    /// makes that copy differ. The file is written only where the definition compiles, whole or not at all; where it
    /// does not, each fault is said, as `flow check` says it, and the file is left as it was. It compiles with this
    /// program's code, so a program older than the checkout reads the flow's files as it did, and says so where it
    /// cannot read them.
    Definition {
        /// The definition's directory.
        dir: PathBuf,
        /// The file written.
        file: PathBuf,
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
    let command = Cli::parse().command;
    if std::env::var_os(AGENT).is_some() && !for_agents(&command) {
        eprintln!(
            "an agent may not run this command: it reaches the engine or its data, which an agent asks for in its return ({AGENT} is set)"
        );
        return ExitCode::FAILURE;
    }
    match command {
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
        Command::Hook(HookCommand::Refuse { rules }) => hook(&rules),
        Command::Flow(FlowCommand::Check { dir }) => check(&dir),
        Command::Flow(FlowCommand::Definition { dir, file }) => definition(&dir, &file),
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
        Command::Texts { repo, branch, since } => texts(&repo, &branch, &since),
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
            at,
        } => {
            let written = talk::Written {
                texts: &texts,
                files: &files,
                choices: &choices,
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
            to,
            after,
            text,
            file,
            at,
        } => match talk::words_of(text, file.as_deref(), "A message") {
            Ok(text) => talk::ask(at.port, Asked::TalkSay { item, to, after, text }),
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
        Command::Text {
            item,
            block,
            whole,
            project,
            from,
            at,
        } => match (item, project) {
            (Some(item), _) => talk::ask(at.port, Asked::Text { item, block, whole }),
            (None, Some(project)) => talk::ask(at.port, Asked::ItemTexts { project, from }),
            (None, None) => unreachable!("clap requires an item or a project"),
        },
        Command::Show {
            work,
            part,
            from,
            before,
            before_time,
            name,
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
                name,
                whole,
            },
        ),
        Command::Resume { work, why, at } => talk::ask(at.port, Asked::Act(work, Act::Resume { why })),
        Command::Hold { item, why, at } => {
            let reason = why.why.clone();
            one(at, why, ChangeAsked::Hold { item, why: reason })
        }
        Command::Unhold { item, why, at } => one(at, why, ChangeAsked::Unhold { item }),
        Command::Order {
            item,
            under,
            before,
            first,
            last: _,
            why,
            at,
        } => one(
            at,
            why,
            ChangeAsked::Order {
                item,
                under,
                before,
                first,
            },
        ),
        Command::OrderLayer { item, items, why, at } => talk::ask(
            at.port,
            Asked::OrderLayer {
                why: why.why,
                item,
                items,
            },
        ),
        Command::Layer { item, from, at } => talk::ask(
            at.port,
            Asked::Layer {
                item,
                // default: the layer is read from its first item where no place is named.
                from: from.unwrap_or(1),
            },
        ),
        Command::Open { item, all: _, at } => talk::ask(at.port, Asked::Open(item)),
        Command::Close { item, all: _, at } => talk::ask(at.port, Asked::Close(item)),
        Command::Stop { now, yes, at } => talk::ask(at.port, Asked::Stop { now, yes }),
        Command::Cancel { work, why, at } => talk::ask(at.port, Asked::Cancel(work, why)),
        Command::CancelMeasure {
            work,
            call,
            name,
            place,
            why,
            at,
        } => talk::ask(at.port, Asked::Act(work, Act::CancelMeasure { call, name, place, why })),
        Command::EndRound { work, why, at } => talk::ask(at.port, Asked::Act(work, Act::EndRound { why })),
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
            preview,
            at,
        } => match (preview, question, into) {
            (true, ..) => talk::ask(at.port, Asked::ForkPreview { work, run, round }),
            (false, Some(question), Some(into)) => match std::fs::read_to_string(&question) {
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
            // The command line is refused without both unless it asks for a preview.
            (false, ..) => ExitCode::FAILURE,
        },
        Command::ForkLater { mark, at } => talk::ask(at.port, Asked::ForkLater { mark }),
        Command::Answer {
            work,
            question,
            version,
            option,
            why,
            at,
        } => {
            let act = Act::Answer {
                question,
                version,
                option,
                why: Some(why),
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
        Command::Reserved { after, at } => talk::ask(at.port, Asked::Reserved { after }),
        Command::Wait { since, longest, at } => talk::ask(at.port, Asked::Wait { since, longest }),
        Command::ReleaseExchange {
            work,
            sender,
            recipient,
            version,
            at,
        } => talk::ask(
            at.port,
            Asked::Act(
                work,
                Act::ReleaseExchange {
                    sender,
                    recipient,
                    version,
                },
            ),
        ),
        Command::LetGo { work, cell, halt, at } => {
            let act = match (cell, halt) {
                (_, Some(halt)) => Act::GoOn { halt },
                (Some(cell), None) => Act::LetGo { cell },
                (None, None) => unreachable!("the command line asks for a cell or a halt"),
            };
            talk::ask(at.port, Asked::Act(work, act))
        }
        Command::System {
            of: None,
            days,
            limit,
            at,
        } => talk::ask(at.port, Asked::System { days, limit }),
        Command::System { of: Some(of), .. } => match of {
            SystemOf::Usage { days, by, limit, at } => talk::ask(at.port, Asked::Usage { days, by, limit }),
            SystemOf::Accounts { at } => talk::ask(at.port, Asked::Accounts),
            SystemOf::Windows {
                days,
                account,
                limit,
                at,
            } => talk::ask(at.port, Asked::Windows { days, account, limit }),
        },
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
/// `dependencies`, `running`, `lot`, `start` and `session`, written by the engine's driver, `running` as whether the
/// work's item runs changes, `lot` as the work is given its project's turn with the works checked and merged together
/// with it, `merge_first` as a work comes to lead the merge queue of its project, `start` as the work first comes to run and
/// `session` as it begins a new session of a line one of whose cells is given it;
/// `answer`, written by the engine's loop, a cell's own questions, as a question of it is asked, asked anew or
/// withdrawn and as the owner answers one; `asked`, as the questions and their answers come to stand otherwise;
/// `handed_in`, written by the engine's loop as the first run of a cell that dealt with something finishes; `main`,
/// written by the acts' watch of main on the host; `tree` and `head`, read by the carriers of the design tree and of the
/// work's head on a work's branch, written from outside or handed in with the round that committed them;
/// `expected_files`, written where the work's head is read or a round hands one in, of each file of the project's
/// expected values the work's branch changes; `protected_reasons`, the same of the protected files with why the work
/// says each change is needed; `test_times`,
/// written by the engine's driver as it keeps a reading of a fast run or of a host that gives no time, from what the
/// work's runs of the project's CI said of how long its tests took, `test_runs`, written by it as each call of
/// `run_tests` ends, what the call asked for and gave, and `fork_runs`, written by it as each call of `fork` ends, the same; and `conversation`, written by the
/// engine's loop as a message is addressed to a line, the line's owner and agent messages. The records of entries the
/// engine's driver keeps for a project's architect: `happened`, what in the project needs the architect; `talks`,
/// written as the owner says a message in the talk of one of the project's items; `architects`, what the architects of
/// other projects said to it; and `answering`, whether the architects answer the owner's questions, written as the
/// owner turns the switch of it. `overseer` is written by the overseer, the session outside the engine, with
/// `wf-agents write` ([`work::OVERSEER`]); the engine writes nothing of it.
const SOURCES: [&str; 34] = [
    "ahead",
    "precheck",
    "answer",
    "answering",
    "architects",
    "asked",
    "dependencies",
    "expected_files",
    "handed_in",
    "happened",
    "head",
    "reach_declaration",
    "lot",
    "queue",
    "withdrawn",
    "reservation",
    "departures",
    "whole",
    "merge_mode",
    "main",
    flow::MERGE_FIRST,
    "overseer",
    "owner_waits",
    "protected_reasons",
    "running",
    "session",
    "start",
    "fork_runs",
    "talks",
    "test_runs",
    "test_times",
    "tree",
    "conversation",
    flow::COMPLETION_HOLD,
];

/// The names of the acts of the engine's own that carry out an engine cell: `start` makes the place a work is done
/// in, `ahead` starts the next lot's slowest checks before their turn, `precheck` checks a waiting work on top of the
/// works being checked, `check`
/// checks the work before its merge, `mergeable` looks as the work's branch or main moves at whether the work merges, `landable` looks at whether the commit the check passed lands as it is, `merge` merges it, `deliver`
/// says that a deliverable item, made of the items it depends on, is delivered, `conclude` says that a study is
/// concluded, `complete` says that a step outside the engine is done, `adopt` writes a version the owner answered that
/// the work is to follow as the cell's output, and `place` makes the directory of a work that follows main, at main's
/// head on no branch.
const ACTS: [&str; 20] = [
    "gather",
    "whole",
    "land",
    "start",
    "ahead",
    "precheck",
    "check",
    "mergeable",
    "enter",
    "reach",
    "landable",
    "merge",
    "deliver",
    "conclude",
    "complete",
    "adopt",
    "place",
    "prepare_completion",
    "check_completion",
    "complete_unchanged",
];

/// The names of the tools an agent may ask the engine for in its return: `query`, one read-only query on the engine's
/// records, `run_tests`, which runs named tests and checks, or all of them, where the host checks the work, `version`,
/// which gives a version of a datum the cell is given, `fork`, which asks a fork of a round of a work a
/// question, `look`, which gives views of items, `item_text`, which reads an item's numbered block versions, and
/// `conversation`, which reads and sends item messages. `act` changes a project's items by a batch of acts. An agent
/// receives the tool forms and words its flow names (`agents/tools/`).
const TOOLS: [&str; 8] = [
    "act",
    "fork",
    "look",
    "conversation",
    "query",
    "run_tests",
    "version",
    service::item_text::NAME,
];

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
/// beside the flows could not be read, none, and what would read them says why. Where the `act` tool names the control
/// that begins a new session of a line, `session` must also say that the project architect requested it.
fn has(beside: Option<&flow::agents::Agents>) -> Has {
    let names = |names: &[&str]| names.iter().map(|n| n.to_string()).collect();
    let system = beside.map(flow::system::reserved);
    let mut texts = driver::texts();
    if beside
        .and_then(|beside| beside.tools.get("act"))
        .is_some_and(|act| act.act_property("new_session"))
    {
        texts
            .entry(driver::SESSION.to_string())
            .or_default()
            .push(driver::sessions::ARCHITECT_SESSION_WORD.to_string());
    }
    Has {
        sources: names(&SOURCES),
        texts,
        cell_texts: driver::cell_texts(),
        turning_texts: driver::turning_texts(),
        values: driver::values(),
        acts: names(&ACTS),
        tools: names(&TOOLS),
        // default: where the files beside the flows cannot be read no tool is known to say so, and what would read them
        // says why, as for the reserved names of the system prompt.
        progress_tools: beside.map(flow::agents::Agents::progress_tools).unwrap_or_default(),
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

/// The definition in this directory compiled as the engine compiles it, or each fault that keeps it from compiling, one
/// line each. Where there is an `agents` directory beside the flows, what is in it names the parts of the system prompt
/// the definition may use: where it cannot be read, the parts are not checked, so the definition is not passed.
fn compiled(dir: &Path) -> Result<flow::Compiled, Vec<String>> {
    let source = flow::read(dir).map_err(|e| vec![format!("{}: {e}", dir.display())])?;
    // It is read once, from the files the source holds, which compiling the definition reads.
    let beside = read_beside(dir, &source);
    if let Some(root) = dir.parent().filter(|root| root.join("agents").is_dir())
        && let Err(why) = &beside
    {
        let mut faults = vec![format!(
            "{}: what is beside the flows cannot be read, so the parts of the system prompt are not checked: {why}",
            root.display()
        )];
        faults.extend(flow::compile::waits_faults(&source).iter().map(line));
        return Err(faults);
    }
    // default: where what is beside the flows cannot be read there are no reserved names, as `has` says, and the check
    // above says why where there is an `agents` directory.
    flow::compile(&source, &has(beside.as_ref().ok())).map_err(|faults| faults.iter().map(line).collect())
}

#[allow(clippy::print_stderr)] // the command line's own output, not the engine's log
fn check(dir: &Path) -> ExitCode {
    match compiled(dir) {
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
        Err(lines) => {
            lines.iter().for_each(|line| eprintln!("{line}"));
            ExitCode::FAILURE
        }
    }
}

/// Writes the page's text of the definition in this directory ([`web::definition_copy`]) to `file`, whole or not at all:
/// it is written beside the file and renamed over it. Where the definition does not compile, nothing is written.
fn write_definition(dir: &Path, file: &Path) -> Result<(), Vec<String>> {
    let text = web::definition_copy(&compiled(dir)?).map_err(|why| vec![why])?;
    let mut writing = file.as_os_str().to_owned();
    writing.push(".writing");
    let writing = PathBuf::from(writing);
    std::fs::write(&writing, text)
        .and_then(|()| std::fs::rename(&writing, file))
        .map_err(|e| {
            // default: a file that was not written is not there, and the fault said is the write's.
            let _ = std::fs::remove_file(&writing);
            vec![format!("{}: {e}", file.display())]
        })
}

#[allow(clippy::print_stderr)] // the command line's own output, not the engine's log
fn definition(dir: &Path, file: &Path) -> ExitCode {
    match write_definition(dir, file) {
        Ok(()) => ExitCode::SUCCESS,
        Err(lines) => {
            lines.iter().for_each(|line| eprintln!("{line}"));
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
        F::InvalidMessagesTask => "the line may have one unconditional read-only messages task before ending, watching each of the line's queues, other agents' messages always, and writing only its answer".to_string(),
        F::ReadsOnlyAndTestsOnly => {
            "the line says its agents change only the project's tests, and that they only read, which changes no file"
                .to_string()
        }
        F::ValuesEmpty => "a choice has no values to choose from".to_string(),
        F::ChangedByWithoutSource { block } => {
            format!("{block} says who changes what its source writes, but no source outside the work writes it")
        }
        F::KeyWithoutSource { block, key } => {
            format!("{block} says {key}, how what its source writes is read, but no source outside the work writes it")
        }
        F::HoldsRoundsWithoutDefault { block } => {
            format!("{block} holds back rounds while its value is not its default, but it has no default")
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
                "the cell writes {block}, its questions, and no cell of its line watches them: the owner's answer would run no cell"
            )
        }
        F::AsksAndCannotBeSpokenTo { block } => {
            format!(
                "the cell writes {block}, its questions, and no cell of its line that watches them watches the owner's messages: the owner's words about its question would reach no cell"
            )
        }
        F::NotItsOwn { block } => {
            format!("the cell writes {block}, a block of the owner's answers that is not its own")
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
        F::NoticeNotLatest { block } => format!("{block} is a project notice and must use the latest input kind"),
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
            format!(
                "{block} is given in a kind for a cell's questions (open_and_answered or open_and_newly_answered), but is no cell's questions"
            )
        }
        F::CannotBeAskedIn { cell } => format!(
            "the engine cannot ask in {cell}: it must be an agent's cell, on a line that may change the work, that takes its line's owner messages"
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
        F::ConversationOnCard { block } => format!(
            "the card names {block}, which the engine writes from the item's conversation: the page shows it there, as \
             messages, and never on the card"
        ),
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
        F::WatchesProjectNotice => "a project notice may be read but not watched".to_string(),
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

#[allow(clippy::print_stdout, clippy::print_stderr)] // the command line's own output, not the engine's log
fn texts(repo: &Path, branch: &str, since: &str) -> ExitCode {
    let said = (tokio::runtime::Builder::new_current_thread().enable_all().build())
        .map_err(|e| format!("git cannot be run: {e}"))
        .and_then(|runtime| runtime.block_on(carry::sent_texts::report(repo, branch, since)));
    match said {
        Ok(lines) => {
            lines.iter().for_each(|line| println!("{line}"));
            ExitCode::SUCCESS
        }
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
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

    // An answer from the command line says why it is given for the owner. Fails where one without a reason is read.
    #[test]
    fn answer_is_read_only_with_why() {
        use clap::Parser;
        let read = |args: &[&str]| Cli::try_parse_from(["wf-agents"].into_iter().chain(args.iter().copied()));
        assert!(read(&["answer", "3", "scope", "2", "1"]).is_err());
        let with = read(&["answer", "3", "scope", "2", "1", "--why", "The owner said so."]);
        assert!(matches!(
            with.expect("the command is read").command,
            Command::Answer { .. }
        ));
    }

    // `order-layer` takes the item whose layer it is first, then each item of the layer in the order they are to stand in,
    // and a reason; `layer` takes the item and, where asked, the place of the list to give from. Fails where the first
    // number is read as an item of the layer, a reason or an item to put in order is not asked for, or `--from` is lost.
    #[test]
    fn order_layer_reads_the_item_then_its_items_in_order_and_layer_reads_the_item_and_a_place() {
        use clap::Parser;
        let read = |args: &[&str]| Cli::try_parse_from(["wf-agents"].into_iter().chain(args.iter().copied()));
        let Command::OrderLayer { item, items, why, .. } =
            read(&["order-layer", "656", "854", "701", "--why", "Policy."])
                .expect("the command is read")
                .command
        else {
            panic!("`order-layer` is not the command that puts a layer in order");
        };
        assert_eq!((item, items, why.why.as_str()), (656, vec![854, 701], "Policy."));
        assert!(read(&["order-layer", "656", "--why", "Policy."]).is_err());
        assert!(read(&["order-layer", "656", "854"]).is_err());
        for (args, expected) in [
            (&["layer", "656"][..], None),
            (&["layer", "656", "--from", "51"], Some(51)),
        ] {
            let Command::Layer { item, from, .. } = read(args).expect("the command is read").command else {
                panic!("`layer` is not the command that lists a layer");
            };
            assert_eq!((item, from), (656, expected));
        }
    }

    #[test]
    fn the_version_says_the_commit_the_build_was_given_or_unknown() {
        let commit = commit::commit(option_env!("WF_BUILD_COMMIT"));
        assert_eq!(VERSION, format!("{} ({commit})", env!("CARGO_PKG_VERSION")));
        assert_eq!(Cli::command().get_version(), Some(VERSION));
    }
}
