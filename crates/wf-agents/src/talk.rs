//! The commands that talk to a running engine over the owner's interface, for the owner and their assistant to manage
//! items from a terminal: each sends one request on the loopback address and says, in plain text a person and an
//! agent can both read, what came of it. A refusal is said on the error stream in the engine's own words, and the
//! command fails.

use std::net::{Ipv4Addr, SocketAddr};
use std::process::ExitCode;

use flow::agents::sentence;
use http_body_util::{BodyExt, Full};
use hyper::body::Bytes;
use hyper::{Method, Request, StatusCode, header};
use hyper_util::rt::TokioIo;
use serde::Serialize;
use serde::de::DeserializeOwned;
use web::attention::{Asked as AskedAhead, Attention, Line, Mark, Of, Stuck, Unremarked};
use web::observations::{
    NewObservation, Observation, ObservationAdded, ObservationChangeAsked, ObservationChanges, ObservationsChanged,
    ObservationsPage, TagsPage,
};
use web::outside::{By, Cannot};
use web::plan::{Candidates, Field, Graph, Hits, Node, PlanChange, PlanChanges, Row, Standing, Tags};
use web::pulls::{OpenPull, Pulls};
use web::system::{
    Figure, Going, LatestStanding, LeftOf, NightlyReason, NightlyRed, Past, RedCheck, RedTest, Rest, System, UnderWay,
    WaitReason, WaitedFor,
};
use web::talks::{NewTalkMessage, Side, TalkAdded, TalkPage, TalksPage};
use web::works::{
    Act, Added, Against, Back, Call, CellState, ChangeAsked, Checked, Continues, Dependency, Engine, EngineAct,
    Failure, ForkAsked, ForkInstead, ForkPage, Found, ItemChanged, ItemChanges, ItemHistory, Items, ItemsChanged,
    Limit, Maker, NewItem, NewWrite, Now, Outage, Pauser, Person, ProjectsPage, QuestionPage, Refusal, Region, Run,
    Said, SessionWhy, Spent, SpokenTo, State, Step, Until, VersionPage, Waited, Warned, WorkPage, Writer,
};

/// What a command asks of the engine.
pub enum Asked {
    Add(NewItem),
    /// The items a listing gives.
    List(Listing),
    /// A work; or one part of it alone, from the entry at this place, the first being one. Each free text of a work
    /// is given up to [`SHOWN_TEXT`] characters, unless `whole`.
    Show {
        work: u64,
        part: Option<Part>,
        from: Option<usize>,
        whole: bool,
    },
    /// How the system ran over this many days until now, at most this many of each kind of thing listed.
    System {
        days: u64,
        limit: usize,
    },
    Act(u64, Act),
    /// A fork of the session of a round of a run asked a question: the run's last round that ran where none is named.
    Fork {
        work: u64,
        run: u64,
        round: Option<usize>,
        question: String,
    },
    /// Pause all: each work going on is paused, together, in one batch.
    PauseAll,
    /// Start all: each work that stands paused in a batch is let on.
    StartAll,
    /// The engine stopped: once what is under way has ended, or, where `now`, at once, which cuts that off and is done
    /// only where `yes` confirms it, having said without it what it would cut off.
    Stop {
        now: bool,
        yes: bool,
    },
    /// What is new in the work's item cleared, up to this place, or up to the latest the work has where none is given.
    Clear {
        work: u64,
        upto: Option<u64>,
    },
    /// A cancel for this reason, which says afterwards what the work is: cancelled, or ended otherwise before it could
    /// be.
    Cancel(u64, String),
    /// Changes of items made together, for this reason.
    Change {
        why: String,
        changes: Vec<ChangeAsked>,
    },
    /// What changed in the plan since the mark.
    Changes {
        since: Option<String>,
    },
    /// The pull requests open on the hosts of the projects' repositories: of this project alone, where one is named,
    /// and numbered this or more, where a number is.
    Pulls {
        project: Option<String>,
        from: Option<u64>,
    },
    /// The items that could be let on now.
    Candidates,
    /// Where the text is mentioned, at most this many places.
    Search {
        text: String,
        limit: usize,
    },
    /// What the item waits for and what waits for it, one way where it is named, to this depth.
    Graph {
        item: u64,
        way: Option<&'static str>,
        depth: usize,
    },
    /// The tags items carry.
    Tags,
    /// The text of the item's blocks, in short, or of one block, whole where asked.
    Text {
        item: u64,
        block: Option<String>,
        whole: bool,
    },
    /// The observations that are shown, the newest first, from this number down, at most this many.
    Observations {
        from: Option<u64>,
        limit: usize,
        showing: Showing,
    },
    /// The items the owner follows that have a talk between the owner and the architect, unanswered first, from this
    /// number of the list, at most this many.
    Talks {
        from: Option<usize>,
        limit: usize,
        project: Option<String>,
    },
    /// An item's talk, from this message on where one is named, else its latest messages, at most this many.
    Talk {
        item: u64,
        from: Option<u64>,
        limit: usize,
        /// Each message whole, however long.
        whole: bool,
    },
    /// The architect says this in an item's talk, as having read up to this message.
    TalkSay {
        item: u64,
        after: u64,
        text: String,
    },
    /// An observation an architect adds.
    AddObservation(NewObservation),
    /// Changes of observations made together, for this reason.
    ChangeObservations {
        why: String,
        changes: Vec<ObservationChangeAsked>,
    },
    /// What needs whoever plans the work since the mark, waiting for it at most this many seconds; with no time, as
    /// long as it takes.
    Wait {
        since: Option<String>,
        longest: Option<u64>,
    },
}

/// How many seconds a request of `wait` with no time of its own is held open before it is asked again with the mark
/// it was answered with: long enough to cost nothing, short enough that an engine gone unanswering is found out.
const HOLD: u64 = 3600;

/// The longest title a line of `wait` carries; the rest is cut.
const TITLE: usize = 60;

/// A day, in milliseconds.
const DAY: u64 = 24 * 60 * 60 * 1000;

/// Asks the engine on the loopback address at this port, and prints what came of it.
pub fn ask(port: u16, asked: Asked) -> ExitCode {
    let runtime = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
        Ok(runtime) => runtime,
        Err(e) => {
            eprintln!("the command cannot start: {e}");
            return ExitCode::FAILURE;
        }
    };
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let said: Result<String, String> = runtime.block_on(async move {
        match asked {
            Asked::Add(item) => {
                let added: Added = send(address, Method::POST, "/api/v1/items", Some(&item)).await?;
                let (item, work) = (item_number(added.item), work_number(added.work));
                let said = format!(
                    "Added item {item} with its work {work}, paused: let it on with `wf-agents resume {}`.",
                    added.work
                );
                Ok(warned(said, &added.warnings))
            }
            Asked::List(listing) => {
                if let Some(project) = &listing.project {
                    let named: ProjectsPage = send(address, Method::GET, "/api/v1/projects", None::<&()>).await?;
                    if !named.names.contains(project) {
                        return Err(format!(
                            "There is no project {project}; the projects are: {}.",
                            named.names.join(", ")
                        ));
                    }
                }
                let engine: Engine = send(address, Method::GET, "/api/v1/engine", None::<&()>).await?;
                let items: Items = send(address, Method::GET, "/api/v1/items", None::<&()>).await?;
                Ok(format!(
                    "{}\n{}\n{}",
                    running(&engine),
                    standing(&engine),
                    list(&items, &listing, clock())
                ))
            }
            Asked::Change { why, changes } => {
                let asked = ItemChanges {
                    why,
                    changes: changes.clone(),
                };
                let done: ItemsChanged = send(address, Method::POST, "/api/v1/items/changes", Some(&asked)).await?;
                // A reopen says how to let the work on, and a dependency whether the item depended on is cancelled:
                // each needs the items as they now are.
                let looked =
                    (changes.iter()).any(|c| matches!(c, ChangeAsked::Reopen { .. } | ChangeAsked::DependsOn { .. }));
                let works = match looked {
                    true => Some(send::<Items, ()>(address, Method::GET, "/api/v1/items", None).await?),
                    false => None,
                };
                Ok(warned(changed(&changes, &done.changed, works.as_ref()), &done.warnings))
            }
            Asked::Changes { since } => {
                let path = match &since {
                    Some(mark) => format!("/api/v1/plan/changes?since={}", encoded(mark)),
                    None => "/api/v1/plan/changes".to_string(),
                };
                let changes: PlanChanges = send(address, Method::GET, &path, None::<&()>).await?;
                Ok(plan_changes(&changes, since.is_some()))
            }
            Asked::Pulls { project, from } => {
                let path = match &project {
                    Some(project) => format!("/api/v1/pulls?project={}", encoded(project)),
                    None => "/api/v1/pulls".to_string(),
                };
                let pulls: Pulls = send(address, Method::GET, &path, None::<&()>).await?;
                Ok(pulls_said(&pulls, from, clock()))
            }
            Asked::Candidates => {
                let candidates: Candidates = send(address, Method::GET, "/api/v1/plan/candidates", None::<&()>).await?;
                Ok(candidates_said(&candidates))
            }
            Asked::Search { text, limit } => {
                let path = format!("/api/v1/plan/search?text={}&limit={limit}", encoded(&text));
                let hits: Hits = send(address, Method::GET, &path, None::<&()>).await?;
                Ok(hits_said(&hits, &text))
            }
            Asked::Graph { item, way, depth } => {
                let mut path = format!("/api/v1/plan/graph/{item}?depth={depth}");
                if let Some(way) = way {
                    path.push_str(&format!("&way={way}"));
                }
                let graph: Graph = send(address, Method::GET, &path, None::<&()>).await?;
                Ok(graph_said(&graph, depth, way))
            }
            Asked::Tags => {
                let tags: Tags = send(address, Method::GET, "/api/v1/plan/tags", None::<&()>).await?;
                let observed: TagsPage = send(address, Method::GET, "/api/v1/observations/tags", None::<&()>).await?;
                Ok(tags_said(&tags, &observed))
            }
            Asked::Text { item, block, whole } => {
                let items: Items = send(address, Method::GET, "/api/v1/items", None::<&()>).await?;
                let Some(work) = items.items.iter().find(|i| i.number == item).map(|i| i.work.number) else {
                    return Err(format!("There is no item {item}.", item = item_number(item)));
                };
                let page: WorkPage = send(address, Method::GET, &format!("/api/v1/works/{work}"), None::<&()>).await?;
                let mut texts = Vec::new();
                for (name, version) in texts_of(&page, block.as_deref())? {
                    let path = format!("/api/v1/works/{work}/versions/{}/{version}", encoded(&name));
                    let version: VersionPage = send(address, Method::GET, &path, None::<&()>).await?;
                    texts.push((name, version.content));
                }
                Ok(text_said(item, &page, &texts, whole, block.is_some()))
            }
            Asked::Observations { from, limit, showing } => {
                let page: ObservationsPage = send(address, Method::GET, "/api/v1/observations", None::<&()>).await?;
                Ok(observations_said(&page, &showing, from, limit))
            }
            Asked::Talks { from, limit, project } => {
                let path = match &project {
                    Some(project) => format!("/api/v1/talks?project={}", encoded(project)),
                    None => "/api/v1/talks".to_string(),
                };
                let page: TalksPage = send(address, Method::GET, &path, None::<&()>).await?;
                Ok(talks_said(&page, from, limit, project.as_deref(), clock()))
            }
            Asked::Talk {
                item,
                from,
                limit,
                whole,
            } => {
                let page: TalkPage =
                    send(address, Method::GET, &format!("/api/v1/items/{item}/talk"), None::<&()>).await?;
                Ok(talk_said(&page, from, limit, whole))
            }
            Asked::TalkSay { item, after, text } => {
                let asked = NewTalkMessage { after, text };
                let added: TalkAdded = send(
                    address,
                    Method::POST,
                    &format!("/api/v1/items/{item}/talk"),
                    Some(&asked),
                )
                .await?;
                Ok(format!(
                    "Said as message {} in the talk of item {item}.",
                    added.n,
                    item = item_number(item)
                ))
            }
            Asked::AddObservation(observation) => {
                let added: ObservationAdded =
                    send(address, Method::POST, "/api/v1/observations", Some(&observation)).await?;
                Ok(format!("Added observation O{}.", added.number))
            }
            Asked::ChangeObservations { why, changes } => {
                let asked = ObservationChanges {
                    why,
                    changes: changes.clone(),
                };
                let done: ObservationsChanged =
                    send(address, Method::POST, "/api/v1/observations/changes", Some(&asked)).await?;
                Ok(observations_changed(&changes, &done.changed))
            }
            Asked::PauseAll => together(address, true).await,
            Asked::StartAll => together(address, false).await,
            Asked::Stop { now, yes } => stop(address, now, yes).await,
            Asked::Show {
                work,
                part,
                from,
                whole,
            } => {
                let page: WorkPage = send(address, Method::GET, &format!("/api/v1/works/{work}"), None::<&()>).await?;
                Ok(match part {
                    None if whole => show_as(&page, clock(), Fit::Whole),
                    None => show(&page, clock()),
                    // default: `from` is optional on the command line and the first row is where none is given.
                    Some(part) => show_part(&page, part, from.unwrap_or(1)),
                })
            }
            Asked::System { days, limit } => {
                let from = clock().saturating_sub(days.saturating_mul(DAY));
                let path = format!("/api/v1/system?weeks={from}");
                let system: System = send(address, Method::GET, &path, None::<&()>).await?;
                let going: Vec<Going> = send(address, Method::GET, "/api/v1/system/under-way", None::<&()>).await?;
                Ok(system_said(&system, &going, days, limit))
            }
            Asked::Fork {
                work,
                run,
                round,
                question,
            } => {
                let path = format!("/api/v1/works/{work}/runs/{run}/forks");
                let asked = ForkAsked { round, question };
                let page: ForkPage = send(address, Method::POST, &path, Some(&asked)).await?;
                Ok(forked_said(&page))
            }
            Asked::Act(work, act) => {
                let path = format!("/api/v1/works/{work}/acts");
                // Words said answer with the cell the engine gave them to; every other act with nothing.
                let said: Option<Said> = send(address, Method::POST, &path, Some(&act)).await?;
                Ok(done(work, &act, said.as_ref()))
            }
            Asked::Clear { work, upto } => {
                let page = format!("/api/v1/works/{work}");
                let before: WorkPage = send(address, Method::GET, &page, None::<&()>).await?;
                // default: `upto` is optional on the command line and defaults to what the work has seen.
                let upto = upto.unwrap_or(before.summary.seen);
                let path = format!("/api/v1/works/{work}/acts");
                send::<(), _>(address, Method::POST, &path, Some(&Act::Clear { upto })).await?;
                let (areas, work) = (before.summary.news.len(), work_number(work));
                let (word, verb) = if areas == 1 { ("area", "was") } else { ("areas", "were") };
                Ok(format!(
                    "Cleared what was new in work {work} up to place {upto}: {areas} {word} {verb} new."
                ))
            }
            Asked::Cancel(work, why) => {
                let page = format!("/api/v1/works/{work}");
                let before: WorkPage = send(address, Method::GET, &page, None::<&()>).await?;
                let mut warnings = Vec::new();
                if !matches!(before.summary.now, Now::Merged { .. } | Now::Cancelled { .. }) {
                    let path = format!("/api/v1/works/{work}/acts");
                    let act = Act::Cancel { why: Some(why) };
                    // A cancel answers with nothing, or with what it says of each item it left with more open
                    // children than the warning.
                    let answer: Option<Warned> = send(address, Method::POST, &path, Some(&act)).await?;
                    // default: an answer with no warnings is no warnings.
                    warnings = answer.map(|warned| warned.warnings).unwrap_or_default();
                }
                let after: WorkPage = send(address, Method::GET, &page, None::<&()>).await?;
                let work = work_number(work);
                match after.summary.now {
                    Now::Cancelled { .. } => Ok(warned(format!("Work {work} is cancelled."), &warnings)),
                    Now::Merged { .. } => Err(format!("Work {work} is not cancelled: it has merged.")),
                    now => Err(not_cancelled(after.summary.number, &now)),
                }
            }
            Asked::Wait { since, longest } => {
                // Read here, so that a mark that is none is refused in its own words and never put in a path.
                let mut since = (since.as_deref().map(Mark::read).transpose())
                    .map_err(|unreadable| format!("{}.", unreadable.0))?;
                loop {
                    // default: `longest` is optional on the command line and defaults to the time the engine holds a
                    // look.
                    let mut path = format!("/api/v1/attention?wait={}", longest.unwrap_or(HOLD));
                    if let Some(mark) = &since {
                        path.push_str(&format!("&since={mark}"));
                    }
                    let answer: Attention = send(address, Method::GET, &path, None::<&()>).await?;
                    if longest.is_some() || !answer.lines.is_empty() {
                        break Ok(attention(&answer, clock()));
                    }
                    since = Some(Mark::read(&answer.mark).map_err(|_| {
                        format!(
                            "The engine answered with a mark that cannot be read: {:?}.",
                            answer.mark
                        )
                    })?);
                }
            }
        }
    });
    match said {
        Ok(said) => {
            println!("{said}");
            ExitCode::SUCCESS
        }
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}

/// What is written for a new item, each `BLOCK=WHAT`: texts, the contents of files, and choices.
pub struct Written<'a> {
    pub texts: &'a [String],
    pub files: &'a [String],
    pub choices: &'a [String],
    /// Why the item is added paused, and what its pause waits for.
    pub paused: Paused,
}

/// Why a work is paused, and the items its pause waits for, as the owner says them as they pause it or add it paused.
pub struct Paused {
    pub why: Option<String>,
    pub waits_for: Vec<u64>,
}

/// The new item, with what is written for it: each text, then each file's content, then each choice, in the order
/// given. It is added paused, for the reason given where there is one.
pub fn new_item(
    title: String,
    level: Option<String>,
    project: String,
    flow: String,
    depends_on: Vec<u64>,
    tags: Vec<String>,
    written: Written<'_>,
) -> Result<NewItem, String> {
    let Written {
        texts,
        files,
        choices,
        paused,
    } = written;
    let mut writes = Vec::new();
    for text in texts {
        let (block, content) = split(text, "--write")?;
        writes.push(NewWrite {
            block,
            content,
            value: None,
        });
    }
    for file in files {
        let (block, path) = split(file, "--write-file")?;
        let content = std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?;
        writes.push(NewWrite {
            block,
            content,
            value: None,
        });
    }
    for choice in choices {
        let (block, value) = split(choice, "--choose")?;
        writes.push(NewWrite {
            block,
            content: String::new(),
            value: Some(value),
        });
    }
    Ok(NewItem {
        title,
        level,
        project,
        depends_on,
        tags,
        continues: None,
        flow,
        writes,
        why: paused.why,
        waits_for: paused.waits_for,
        follow: true,
        under: Vec::new(),
        root: false,
    })
}

/// What `--continue-branch` and `--continue-pull` ask an item to continue; none where neither is given. The command
/// line refuses both together.
pub fn continues(branch: Option<String>, pull: Option<u64>) -> Option<Continues> {
    match (branch, pull) {
        (Some(name), _) => Some(Continues::Branch { name }),
        (None, Some(number)) => Some(Continues::Pull { number }),
        (None, None) => None,
    }
}

/// What an item continues, in words: `the branch <name>` or `pull request <number>`.
fn continues_words(continues: &Continues) -> String {
    match continues {
        Continues::Branch { name } => format!("the branch {name}"),
        Continues::Pull { number } => format!("pull request {number}"),
    }
}

/// The changes `wf-agents change` is given, each `ITEM:KIND` or `ITEM:KIND=VALUE`, in the order given.
pub fn changes(given: &[String]) -> Result<Vec<ChangeAsked>, String> {
    let usage = |given: &str, why: &str| {
        format!(
            "{given:?} is no change: {why}. A change is ITEM:KIND or ITEM:KIND=VALUE, the kind one of title=TEXT, \
             level=LEVEL, depends-on=ITEM, no-longer-depends-on=ITEM, main=ITEM, tag=TAG, untag=TAG, \
             continue-branch=BRANCH, continue-pull=PULL, no-longer-continues, cancel, merged-outside=PULL and reopen"
        )
    };
    let mut changes = Vec::new();
    for change in given {
        let Some((item, rest)) = change.split_once(':') else {
            return Err(usage(change, "it names no item before a colon"));
        };
        let item: u64 = (item.trim().trim_start_matches('#').parse())
            .map_err(|_| usage(change, "what is before the colon is no item's number"))?;
        let (kind, value) = match rest.split_once('=') {
            Some((kind, value)) => (kind, Some(value.to_string())),
            None => (rest, None),
        };
        let number = |value: Option<String>| -> Result<u64, String> {
            (value
                .as_deref()
                .map(|v| v.trim().trim_start_matches('#').parse::<u64>()))
            // default: a text that is no number is refused below as a missing one is: `usage` says what the change
            // needs after the `=`.
            .and_then(Result::ok)
            .ok_or_else(|| usage(change, "it needs an item's number after ="))
        };
        let text = |value: Option<String>| value.ok_or_else(|| usage(change, "it needs a value after ="));
        let none = |value: &Option<String>| match value {
            Some(_) => Err(usage(change, "it takes no value")),
            None => Ok(()),
        };
        changes.push(match kind {
            "title" => ChangeAsked::Title {
                item,
                title: text(value)?,
            },
            "level" => ChangeAsked::Level {
                item,
                level: text(value)?,
            },
            "depends-on" => ChangeAsked::DependsOn {
                item,
                on: number(value)?,
            },
            "no-longer-depends-on" => ChangeAsked::NoLongerDependsOn {
                item,
                on: number(value)?,
            },
            "main" => ChangeAsked::Main {
                item,
                on: number(value)?,
            },
            "tag" => ChangeAsked::Tag {
                item,
                tag: text(value)?,
            },
            "untag" => ChangeAsked::Untag {
                item,
                tag: text(value)?,
            },
            "continue-branch" => ChangeAsked::Continues {
                item,
                continues: Some(Continues::Branch { name: text(value)? }),
            },
            "continue-pull" => ChangeAsked::Continues {
                item,
                continues: Some(Continues::Pull {
                    number: (value.as_deref().map(|v| v.trim().parse::<u64>()))
                        // default: a text that is no number is refused below as a missing one is: `usage` says what the
                        // change needs after the `=`.
                        .and_then(Result::ok)
                        .ok_or_else(|| usage(change, "it needs a pull request's number after ="))?,
                }),
            },
            "no-longer-continues" => {
                none(&value)?;
                ChangeAsked::Continues { item, continues: None }
            }
            "cancel" => {
                none(&value)?;
                ChangeAsked::Cancel { item }
            }
            "merged-outside" => ChangeAsked::MergedOutside {
                item,
                pull: (value.as_deref().map(|v| v.trim().parse::<u64>()))
                    // default: a text that is no number is refused below as a missing one is: `usage` says what the
                    // change needs after the `=`.
                    .and_then(Result::ok)
                    .ok_or_else(|| usage(change, "it needs the number of the pull request that merged it after ="))?,
            },
            "reopen" => {
                none(&value)?;
                ChangeAsked::Reopen { item }
            }
            _ => return Err(usage(change, "its kind is none of these")),
        });
    }
    Ok(changes)
}

/// A text as a query of a path carries it: every byte that is not a letter, a digit or one of `-._~` written as `%XX`.
fn encoded(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// `BLOCK=WHAT` as its block and what is written of it.
fn split(given: &str, flag: &str) -> Result<(String, String), String> {
    match given.split_once('=') {
        Some((block, what)) if !block.is_empty() => Ok((block.to_string(), what.to_string())),
        _ => Err(format!("{flag} takes BLOCK=WHAT, and was given {given:?}")),
    }
}

/// The header that names who makes a request, as the engine reads it.
const ACTOR_HEADER: &str = "x-wf-actor";

/// The environment variable that names the session a command runs in.
pub(crate) const SESSION_VARIABLE: &str = "WF_AGENTS_SESSION";

/// The name of the session this command runs in, where it was started with one.
fn session() -> Option<String> {
    // default: a variable that is not set, or is not text, names no session, and the engine refuses an act made so.
    std::env::var(SESSION_VARIABLE).ok().filter(|name| !name.is_empty())
}

/// Sends a request, and gives what the engine answered as `T`, or its refusal's words.
pub(crate) async fn send<T: DeserializeOwned, B: Serialize>(
    address: SocketAddr,
    method: Method,
    path: &str,
    body: Option<&B>,
) -> Result<T, String> {
    let unreachable =
        |e: &dyn std::fmt::Display| format!("No engine answers at {address}: {e}. One starts with `wf-agents run`.");
    // Once the request is sent, the engine may have taken it before the answer was lost.
    let lost = |e: &dyn std::fmt::Display| {
        format!(
            "The engine at {address} stopped answering after it was asked: {e}. What was asked may have been taken: \
             look with `wf-agents list` or `wf-agents show` before asking it again."
        )
    };
    let stream = tokio::net::TcpStream::connect(address)
        .await
        .map_err(|e| unreachable(&e))?;
    let (mut sender, connection) =
        (hyper::client::conn::http1::handshake(TokioIo::new(stream)).await).map_err(|e| unreachable(&e))?;
    tokio::spawn(connection);
    let body = match body {
        Some(body) => serde_json::to_vec(body).map_err(|e| format!("the request cannot be written: {e}"))?,
        None => Vec::new(),
    };
    let mut request = Request::builder()
        .method(method)
        .uri(path)
        .header(header::HOST, address.to_string())
        .header(header::CONTENT_TYPE, "application/json");
    // Who makes the request, which the engine keeps of what a person does to an item or a work: the session this
    // command runs in, by the name it was started with. The engine refuses an act that comes with none.
    if let Some(session) = session() {
        request = request.header(ACTOR_HEADER, format!("session:{session}"));
    }
    let request = request
        .body(Full::new(Bytes::from(body)))
        .map_err(|e| format!("the request cannot be made: {e}"))?;
    let response = sender.send_request(request).await.map_err(|e| lost(&e))?;
    let status = response.status();
    let body = (response.into_body().collect().await).map_err(|e| lost(&e))?.to_bytes();
    if !status.is_success() {
        return Err(match serde_json::from_slice::<Refusal>(&body) {
            Ok(refusal) => refusal.error,
            // default: where the refusal's body cannot be read, `Err(_)` still returns an error that says the status
            // the engine answered, and an answer of 204 read as null is what `()` reads from.
            Err(_) => format!("The engine answered {status}."),
        });
    }
    // An answer with no content is read as JSON's null, which is what `()` reads from.
    let body: &[u8] = if status == StatusCode::NO_CONTENT {
        b"null"
    } else {
        &body
    };
    serde_json::from_slice(body).map_err(|e| format!("The engine's answer cannot be read: {e}."))
}

/// A question as it stands, in lines: its name, cell and version, by its number, the first line of what it asks, its
/// options, the owner's answer and the architect's remark, whole or its first line alone; of one withdrawn, why.
fn question(q: &QuestionPage, whole: bool) -> Vec<String> {
    let by = if q.engine { ", asked by the engine" } else { "" };
    let waits = if q.waits { ", waits" } else { "" };
    // default: a question with no version is said as "none" and, unanswered, as having no version to answer by, an
    // answer's optional reason is left out, and the empty first line is only of a blank ask since `ask` is none only
    // for a withdrawn question, which returns earlier.
    let version = q.version.map_or_else(|| "none".to_string(), |n| n.to_string());
    let head = format!("  {} (of {}, version {version}{by}{waits})", q.name, q.cell);
    if let Some(why) = &q.withdrawn {
        return vec![format!("{head}: withdrawn: {why}")];
    }
    let first = q
        .ask
        .as_deref()
        .and_then(|ask| ask.lines().find(|l| !l.trim().is_empty()));
    // default: a question with no version is said as "none" and, unanswered, as having no version to answer by, an
    // answer's optional reason is left out, and the empty first line is only of a blank ask since `ask` is none only
    // for a withdrawn question, which returns earlier.
    let mut lines = vec![format!("{head}: {}", first.unwrap_or_default())];
    for (i, way) in q.options.iter().enumerate() {
        let n = i as u64 + 1;
        let recommended = if q.recommends == Some(n) { " (recommended)" } else { "" };
        lines.push(format!("    {n}. {}: {}{recommended}", way.does, way.follows));
    }
    lines.push(match &q.answer {
        Some(a) => {
            // default: a question with no version is said as "none" and, unanswered, as having no version to answer by,
            // an answer's optional reason is left out, and the empty first line is only of a blank ask since `ask` is
            // none only for a withdrawn question, which returns earlier.
            let why = a.why.as_deref().map_or_else(String::new, |why| format!(": \"{why}\""));
            format!("    answered {}{why}", a.option)
        }
        None => match q.version {
            Some(number) => format!("    unanswered: wf-agents answer <work> {} {number} <option>", q.name),
            None => "    unanswered, and no version of its cell's questions names it to answer by".to_string(),
        },
    });
    lines.extend(remark(q, whole));
    lines
}

/// The architect's remark on a question, in lines: when it was written, that it is on what was asked before where the
/// question was asked anew since, and what it says, whole or its first line alone, then saying how to see the rest; and
/// of a question that stands unanswered, where its latest version has none yet, how to write one.
fn remark(q: &QuestionPage, whole: bool) -> Vec<String> {
    let mut lines = Vec::new();
    if let Some(remark) = &q.remark {
        let before = if q.remarked() { "" } else { " on what was asked before" };
        let head = format!("    remark{before}, {}:", utc(remark.at));
        let text = remark.text.trim();
        let first = first_line(text);
        match (whole, first == text) {
            (true, false) => {
                lines.push(head);
                lines.extend(text.lines().map(|line| format!("      {line}")));
            }
            (false, false) => lines.push(format!("{head} {first} (cut: wf-agents show <work> questions)")),
            (_, true) => lines.push(format!("{head} {first}")),
        }
    }
    if let (true, false, Some(version)) = (open(q), q.remarked(), q.version) {
        lines.push(format!(
            "    no remark on it yet: wf-agents remark <work> {} {version} --text TEXT",
            q.name
        ));
    }
    lines
}

/// What an act that was done says, with what it says of each item it left with more open children than the warning,
/// each on a line of its own after it.
fn warned(said: String, warnings: &[String]) -> String {
    let mut lines = vec![said];
    lines.extend(warnings.iter().cloned());
    lines.join("\n")
}

/// A work's number as the engine writes it in words, everywhere: `W5`.
fn work_number(number: u64) -> String {
    store::WorkNumber(number).to_string()
}

/// What a cancel that left the work as it was says of what it does now, each free text of it as a line of `list` gives it.
fn not_cancelled(number: u64, now: &Now) -> String {
    let work = work_number(number);
    format!(
        "Work {work} is not cancelled: it {}",
        sentence(&self::now(now, Fit::Excerpt(number)))
    )
}

/// An item's number as the engine writes it in words, everywhere: `#5`.
fn item_number(number: u64) -> String {
    store::ItemNumber(number).to_string()
}

/// What a command that acts says once it is done, with what the engine answered: of words said, the cell it gave them
/// to.
fn done(work: u64, act: &Act, said: Option<&Said>) -> String {
    let work = work_number(work);
    match act {
        Act::Write { block, .. } => format!("Wrote {block} for work {work}."),
        Act::LetGo { cell } => format!("Cell {cell} of work {work} goes on."),
        Act::GoOn { call } => format!("The run of work {work} whose call {call} was at its limit goes on."),
        Act::Pause { .. } => format!("Work {work} is paused."),
        Act::Resume {} => format!("Work {work} goes on."),
        Act::Cancel { .. } => format!("Work {work} is cancelled."),
        Act::Answer {
            question,
            version,
            option,
            ..
        } => format!("Version {version} of the question {question} of work {work} is answered with option {option}."),
        Act::Remark { question, version, .. } => {
            format!("The remark on version {version} of the question {question} of work {work} is kept.")
        }
        Act::Follow { .. } => format!("The item of work {work} is followed."),
        Act::Unfollow { .. } => format!("The item of work {work} is not followed any more."),
        Act::Clear { upto } => format!("What was new in work {work} is cleared up to place {upto}."),
        Act::Say { to, .. } => {
            // default: `said.map_or("the cell the engine chose", ..)` names no cell instead of a wrong one where the
            // engine's answer to the words said lacks the cell.
            let cell = said.map_or("the cell the engine chose", |s| s.reached.as_str());
            match to {
                SpokenTo::Line { line } => format!("Said to {cell} of work {work}, where the line {line} stands."),
                SpokenTo::Cell { .. } => format!("Said to {cell} of work {work}."),
            }
        }
    }
}

/// How a stop was asked for: at once and not yet confirmed, at once, or once what is under way has ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stopped {
    NotYet,
    AtOnce,
    Once,
}

/// The most rounds under way a stop lists.
const STOP_LISTED: usize = 20;

/// What a stop does to what is under way, as `system` read it just before: each round under way, with how long it has
/// taken and how much longer it is expected to take; for a stop at once not yet confirmed, that nothing was stopped.
fn stop_said(system: &System, stopped: Stopped) -> String {
    let rounds: Vec<&UnderWay> = (system.under_way.iter())
        .filter(|u| matches!(u, UnderWay::Round { .. }))
        .collect();
    let latest = web::system::rest_of_rounds(&system.under_way);
    let mut listed = Vec::new();
    for under_way in &rounds {
        let UnderWay::Round {
            work,
            item,
            cell,
            began,
            rest,
            ..
        } = under_way
        else {
            continue;
        };
        // default: a round with no estimate is taken as longer than any of its history, as `rest_of_rounds` documents.
        let rest = rest.unwrap_or(Rest::Longer {});
        let to_come = match rest {
            Rest::Expected { ms } => format!("about {} more", duration(ms)),
            Rest::Longer {} => "longer than any round of its history".to_string(),
        };
        listed.push(format!(
            "  {work} of {item} at {cell}: {} so far, {to_come}",
            duration(system.now.saturating_sub(*began)),
            work = work_number(*work),
            item = item_number(*item)
        ));
    }
    if listed.len() > STOP_LISTED {
        let left = listed.len() - STOP_LISTED;
        listed.truncate(STOP_LISTED);
        listed.push(format!("  And {left} more."));
    }
    let n = rounds.len();
    let these = if n == 1 {
        "this round".to_string()
    } else {
        format!("these {n} rounds")
    };
    let head = match stopped {
        Stopped::NotYet if n == 0 => {
            return "Nothing is stopped: no round is under way, and `wf-agents stop --now --yes` stops the engine at \
                    once."
                .to_string();
        }
        Stopped::NotYet => format!(
            "Nothing is stopped: `wf-agents stop --now --yes` stops the engine at once and cuts off {these}, which \
             `wf-agents stop` waits for:"
        ),
        Stopped::AtOnce if n == 0 => return "The engine stopped at once; no round was under way.".to_string(),
        Stopped::AtOnce => format!("The engine stopped at once, cutting off {these}:"),
        Stopped::Once if n == 0 => return "The engine stopped; no round was under way.".to_string(),
        Stopped::Once => {
            let ends = match latest {
                Rest::Expected { ms } => format!("expected in about {}", duration(ms)),
                Rest::Longer {} => "once a round that has taken longer than any before has ended".to_string(),
            };
            format!("The engine is stopping: no round begins, and it ends once {these} have ended, {ends}:")
        }
    };
    std::iter::once(head).chain(listed).collect::<Vec<_>>().join("\n")
}

/// Stops the engine, or says what a stop at once would cut off: what is under way is read first, then, but for a stop at
/// once that is not confirmed, the engine is asked to stop and what it waits for is said.
pub(crate) async fn stop(address: SocketAddr, now: bool, yes: bool) -> Result<String, String> {
    let path = format!("/api/v1/system?weeks={}", clock());
    let system: System = send(address, Method::GET, &path, None::<&()>).await?;
    if now && !yes {
        return Ok(stop_said(&system, Stopped::NotYet));
    }
    let act = EngineAct::Stop { now };
    if let Err(why) = send::<(), _>(address, Method::POST, "/api/v1/engine/acts", Some(&act)).await {
        // An engine that ends on the stop may end before its answer is sent: one that no longer answers has stopped.
        if send::<Engine, ()>(address, Method::GET, "/api/v1/engine", None)
            .await
            .is_ok()
        {
            return Err(why);
        }
    }
    Ok(stop_said(&system, if now { Stopped::AtOnce } else { Stopped::Once }))
}

/// The rounds under way as the engine says them, each in a line of words that names it, in the order the engine gives
/// them: what a stop waits for, read again to see which have ended.
pub(crate) async fn rounds_under_way(address: SocketAddr) -> Result<Vec<String>, String> {
    let path = format!("/api/v1/system?weeks={}", clock());
    let system: System = send(address, Method::GET, &path, None::<&()>).await?;
    Ok(system
        .under_way
        .iter()
        .filter_map(|under_way| match under_way {
            UnderWay::Round { work, item, cell, .. } => {
                Some(format!("{} of {} at {cell}", work_number(*work), item_number(*item)))
            }
            _ => None,
        })
        .collect())
}

/// Presses Pause all, or Start all, and says what it did.
async fn together(address: SocketAddr, pausing: bool) -> Result<String, String> {
    let before: Engine = send(address, Method::GET, "/api/v1/engine", None::<&()>).await?;
    let act = if pausing {
        EngineAct::Pause {}
    } else {
        EngineAct::Resume {}
    };
    send::<(), _>(address, Method::POST, "/api/v1/engine/acts", Some(&act)).await?;
    let after: Engine = send(address, Method::GET, "/api/v1/engine", None::<&()>).await?;
    Ok(pressed(pausing, &before, &after))
}

/// What Pause all or Start all did, from the engine before and after it: how many works it paused or let on, and where it
/// moved none, that none was going on or none stood paused together, said alone; else the engine as it stands.
fn pressed(pausing: bool, before: &Engine, after: &Engine) -> String {
    let together = |engine: &Engine| engine.paused_together.by_owner + engine.paused_together.by_engine;
    let (moved, none) = match pausing {
        true => (
            together(after).saturating_sub(together(before)),
            "No work was going on, so none was paused.",
        ),
        false => (
            together(before).saturating_sub(together(after)),
            "No work stood paused together, so none was started.",
        ),
    };
    if moved == 0 {
        return none.to_string();
    }
    let works = if moved == 1 { "work" } else { "works" };
    let said = match pausing {
        true => format!("Paused {moved} {works} together."),
        false => format!("Started {moved} {works}."),
    };
    format!("{said}\n{}", standing(after))
}

/// The program the engine runs and since when, in a line, as `wf-agents --version` says the program; or that the engine
/// does not say, where it is too old to.
fn running(engine: &Engine) -> String {
    match &engine.running {
        Some(running) => format!("Runs wf-agents {} since {}.", running.program, utc(running.since)),
        None => "The engine does not say which program it runs.".to_string(),
    }
}

/// The engine as a whole, in a line: whether it is stopping, how many works are paused together and by whom, and its
/// slots.
fn standing(engine: &Engine) -> String {
    if let Some(stop) = engine.stopping {
        let how = if stop.at_once {
            "at once"
        } else {
            "once what is under way has ended"
        };
        return format!(
            "The engine is stopping {how}: no round begins; {} of {} slots taken.",
            engine.taken, engine.slots
        );
    }
    let held = &engine.paused_together;
    let paused = match (held.by_owner, held.by_engine) {
        (0, 0) => "Works go on".to_string(),
        (owner, 0) => {
            format!("{owner} paused together by you; each is let on by `wf-agents resume --all` or by itself")
        }
        (owner, engine) => format!(
            "{engine} paused together by the engine as it started with works going on{}; none begins a round but to \
             answer a note, until `wf-agents resume --all` or each is let on",
            if owner > 0 {
                format!(", and {owner} by you")
            } else {
                String::new()
            }
        ),
    };
    format!("{paused}; {} of {} slots taken.", engine.taken, engine.slots)
}

/// What the engine's own pause of the works going on, as it started, is, in words, with how many it still holds.
fn started_held(works: u64) -> String {
    format!(
        "The engine started with works going on and paused them together until the owner has looked: {works} still wait, \
         and none begins a round but to answer a note, until `wf-agents resume --all` or each is let on"
    )
}

/// The most items `list` gives in one answer, the most pull requests `pulls` gives in one, and the most entries of a part
/// of a work `show` gives alone.
const LISTED: usize = 100;

/// Which observations a list gives: those carrying the tag alone, where one is given; those of the project alone,
/// where one is given; and those an item took in that is not cancelled, only where `all`.
#[derive(Clone, Debug, Default)]
pub struct Showing {
    pub tag: Option<String>,
    pub project: Option<String>,
    pub all: bool,
}

/// What a message says, from the words given or from a file, one of them; what it is called where it is neither.
pub fn words_of(text: Option<String>, file: Option<&std::path::Path>, what: &str) -> Result<String, String> {
    match (text, file) {
        (Some(text), None) => Ok(text),
        (None, Some(path)) => std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display())),
        _ => Err(format!("{what} is given its text by --text or by --file, one of them.")),
    }
}

/// What a talk's side is called.
fn side(side: Side) -> &'static str {
    match side {
        Side::Owner => "owner",
        Side::Architect => "architect",
    }
}

/// How many messages, in words.
fn messages_of(count: u64) -> String {
    match count {
        1 => "1 message".to_string(),
        n => format!("{n} messages"),
    }
}

/// The items the owner follows that have a talk, one line each, in the order the engine gives them, from this place of
/// the list, the first being one, at most `limit` of them; and how many more there are, with the command that gives
/// them.
fn talks_said(page: &TalksPage, from: Option<usize>, limit: usize, project: Option<&str>, now: u64) -> String {
    if page.talks.is_empty() {
        return match project {
            Some(project) => format!("No item of {project} that the owner follows has a talk."),
            None => "No item that the owner follows has a talk.".to_string(),
        };
    }
    // default: `from` is optional on the command line and the first row is where none is given.
    let first = from.unwrap_or(1).max(1);
    let rows: Vec<&web::talks::TalkRow> = page.talks.iter().skip(first - 1).take(limit).collect();
    if rows.is_empty() {
        return format!("The list holds {} items; none is numbered {first}.", page.talks.len());
    }
    let mut lines = Vec::new();
    for (at, row) in rows.iter().enumerate() {
        let project = row
            .project
            .as_deref()
            // default: an item with no project is left out of the line.
            .map_or(String::new(), |project| format!(" of {project}"));
        let mut state = Vec::new();
        if let Some(owner) = &row.owner {
            state.push(format!(
                "waits for the architect: {} of the owner's unanswered, the oldest {} ago",
                messages_of(owner.count),
                duration(now.saturating_sub(owner.first))
            ));
        }
        if let Some(architect) = &row.architect {
            state.push(format!(
                "waits for the owner: {} of the architect's unanswered, the oldest {} ago",
                messages_of(architect.count),
                duration(now.saturating_sub(architect.first))
            ));
        }
        if state.is_empty() {
            state.push("answered".to_string());
        }
        lines.push(format!(
            "{}. Item {item} \"{}\"{project}: {}, the {} spoke last {} ago; {}.",
            first + at,
            cut_title(&row.title),
            messages_of(row.messages),
            side(row.last),
            duration(now.saturating_sub(row.last_at)),
            state.join("; "),
            item = item_number(row.item)
        ));
    }
    let next = first + rows.len();
    if next <= page.talks.len() {
        let mut more = format!("wf-agents talks --from {next}");
        if let Some(project) = project {
            more.push_str(&format!(" --project {project}"));
        }
        lines.push(format!("And {} more: {more}", page.talks.len() + 1 - next));
    }
    lines.push(
        "Read one with `wf-agents talk ITEM`; say something in it with `wf-agents talk-say ITEM --after N --text TEXT`."
            .to_string(),
    );
    lines.join("\n")
}

/// The most characters of a message of a talk that `talk` gives, unless it is asked for whole.
const TALK_MESSAGE: usize = 2_000;

/// An item's talk: its messages from the one named on, or its latest `limit`, each with its number, who said it, when,
/// how far its speaker had read and whether it is answered, then its text indented, at most [`TALK_MESSAGE`]
/// characters of it unless `whole`, with where the whole is where some is left out; and what is left out of the talk,
/// with the command that gives it.
fn talk_said(page: &TalkPage, from: Option<u64>, limit: usize, whole: bool) -> String {
    let item = item_number(page.item);
    let project = page
        .project
        .as_deref()
        // default: an item with no project is left out of the line.
        .map_or(String::new(), |project| format!(" of {project}"));
    let head = format!("Item {item} \"{}\"{project}:", cut_title(&page.title));
    let Some(latest) = page.messages.last().map(|m| m.n) else {
        return format!("{head} no one has said anything in its talk yet.");
    };
    let start = match from {
        Some(from) => page
            .messages
            .iter()
            .position(|m| m.n >= from)
            // default: a `from` past the last message gives an empty list, which is said.
            .unwrap_or(page.messages.len()),
        None => page.messages.len().saturating_sub(limit),
    };
    let shown: Vec<&web::talks::TalkMessage> = page.messages.iter().skip(start).take(limit).collect();
    let mut lines = vec![format!("{head} {}.", messages_of(page.messages.len() as u64))];
    if start > 0 {
        lines.push(format!(
            "{} earlier, left out: wf-agents talk {} --from 1",
            messages_of(start as u64),
            page.item
        ));
    }
    if limit == 0 {
        lines.push(format!(
            "The limit is 0, so no message is given; the latest is {latest}."
        ));
    } else if shown.is_empty() {
        lines.push(format!(
            "No message is numbered {} or more; the latest is {latest}.",
            // default: this is said only where a `from` was given, as with none every message is kept.
            from.unwrap_or(0)
        ));
    }
    for message in &shown {
        let answered = if message.answered { "answered" } else { "unanswered" };
        lines.push(format!(
            "Message {}, the {}, {}, read up to {}, {answered}:",
            message.n,
            side(message.from),
            utc(message.at),
            message.after
        ));
        let text = message.text.trim();
        let length = text.chars().count();
        if whole || length <= TALK_MESSAGE {
            lines.extend(text.lines().map(|line| format!("  {line}")));
        } else {
            let kept: String = text.chars().take(TALK_MESSAGE).collect();
            lines.extend(kept.lines().map(|line| format!("  {line}")));
            lines.push(format!(
                "  … (cut: {TALK_MESSAGE} of {length} characters; the whole message: `wf-agents talk {} --from {} --limit 1 --whole`)",
                page.item, message.n
            ));
        }
    }
    let after = start + shown.len();
    if let Some(next) = page.messages.get(after) {
        lines.push(format!(
            "{} later, left out: wf-agents talk {} --from {}",
            messages_of((page.messages.len() - after) as u64),
            page.item,
            next.n
        ));
    }
    lines.push(format!(
        "The latest message is {latest}: `wf-agents talk-say {} --after {latest} --text TEXT` says something as having read up to it.",
        page.item
    ));
    lines.join("\n")
}

/// The observation an architect adds: its text, from the words given or from a file, its title, its tags, the project
/// it is of and the project that reported it.
pub fn new_observation(
    project: String,
    reported_by: String,
    title: Option<String>,
    tags: Vec<String>,
    text: Option<String>,
    file: Option<&std::path::Path>,
) -> Result<NewObservation, String> {
    let text = match (text, file) {
        (Some(text), None) => text,
        (None, Some(path)) => std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?,
        _ => return Err("An observation is given its text by --text or by --file, one of them.".to_string()),
    };
    Ok(NewObservation {
        text,
        title,
        tags,
        project,
        reported_by,
    })
}

/// The changes `wf-agents change-observations` is given, each `OBSERVATION:KIND` or `OBSERVATION:KIND=VALUE`, in the
/// order given.
pub fn observation_changes(given: &[String]) -> Result<Vec<ObservationChangeAsked>, String> {
    let usage = |given: &str, why: &str| {
        format!(
            "{given:?} is no change: {why}. A change is OBSERVATION:KIND or OBSERVATION:KIND=VALUE, the observation \
             its number with or without the O, the kind one of title=TEXT, tag=TAG, untag=TAG, taken-in-by=ITEM and \
             delete"
        )
    };
    let mut changes = Vec::new();
    for change in given {
        let Some((observation, rest)) = change.split_once(':') else {
            return Err(usage(change, "it names no observation before a colon"));
        };
        let observation: u64 = (observation.trim().trim_start_matches('O').parse())
            .map_err(|_| usage(change, "what is before the colon is no observation's number"))?;
        let (kind, value) = match rest.split_once('=') {
            Some((kind, value)) => (kind, Some(value.to_string())),
            None => (rest, None),
        };
        let text = |value: Option<String>| value.ok_or_else(|| usage(change, "it needs a value after ="));
        changes.push(match kind {
            "title" => ObservationChangeAsked::Title {
                observation,
                title: text(value)?,
            },
            "tag" => ObservationChangeAsked::Tag {
                observation,
                tag: text(value)?,
            },
            "untag" => ObservationChangeAsked::Untag {
                observation,
                tag: text(value)?,
            },
            "taken-in-by" => {
                let item = (value
                    .as_deref()
                    .map(|v| v.trim().trim_start_matches('#').parse::<u64>()))
                // default: a text that is no number is refused below as a missing one is: `usage` says what the change
                // needs after the `=`.
                .and_then(Result::ok)
                .ok_or_else(|| usage(change, "it needs an item's number after ="))?;
                ObservationChangeAsked::TakenIn { observation, item }
            }
            "delete" => {
                if value.is_some() {
                    return Err(usage(change, "it takes no value"));
                }
                ObservationChangeAsked::Delete { observation }
            }
            _ => return Err(usage(change, "its kind is none of these")),
        });
    }
    Ok(changes)
}

/// What came of each change of observations, a line each, in the order asked.
fn observations_changed(changes: &[ObservationChangeAsked], done: &[bool]) -> String {
    let lines: Vec<String> = (changes.iter().zip(done))
        .map(|(change, done)| match (change, *done) {
            (ObservationChangeAsked::Title { observation, title }, true) => {
                format!("O{observation} is titled \"{title}\".")
            }
            (ObservationChangeAsked::Title { observation, title }, false) => {
                format!("O{observation} was titled \"{title}\" already.")
            }
            (ObservationChangeAsked::Tag { observation, tag }, true) => format!("O{observation} is tagged {tag}."),
            (ObservationChangeAsked::Tag { observation, tag }, false) => {
                format!("O{observation} was tagged {tag} already.")
            }
            (ObservationChangeAsked::Untag { observation, tag }, true) => {
                format!("O{observation} is no longer tagged {tag}.")
            }
            (ObservationChangeAsked::Untag { observation, tag }, false) => {
                format!("O{observation} was not tagged {tag}.")
            }
            (ObservationChangeAsked::TakenIn { observation, item }, true) => {
                format!("O{observation} is taken in by {}.", item_number(*item))
            }
            (ObservationChangeAsked::TakenIn { observation, item }, false) => {
                format!("O{observation} was taken in by {} already.", item_number(*item))
            }
            (ObservationChangeAsked::Delete { observation }, _) => {
                format!("O{observation} is deleted: its text and why stay in the records.")
            }
        })
        .collect();
    lines.join("\n")
}

/// Which items a list gives: those carrying the tag alone, where one is given; those of the project alone, where one
/// is given; from the item given; and those that ended, merged or cancelled, only where `all`. Where `followed`, those
/// the owner follows alone, those that ended among them.
#[derive(Clone, Debug, Default)]
pub struct Listing {
    pub tag: Option<String>,
    pub project: Option<String>,
    pub from: Option<u64>,
    pub all: bool,
    pub followed: bool,
}

/// A state, in the command line's words: its reader is whoever plans the work, so what waits on the owner is said as
/// waiting for the owner, not as the page says it to the owner.
fn state_words(state: State) -> &'static str {
    match state {
        State::Owner => "waiting for the owner",
        State::Running => "running",
        State::Calling => "waiting for calls",
        State::Items => "waiting for items",
        State::Waiting => "waiting",
        State::Paused => "paused",
        State::NotStarted => "not started",
        State::Halted => "halted",
        State::Broken => "broken",
        State::Merged => "merged",
        State::Cancelled => "cancelled",
    }
}

/// How many items are in each state, a line for each project, by its name, none where it names none, the projects in
/// the order of their names: its items that have not ended and in which states they are, in the order of
/// [`State::place`], and, where `ended`, how many have merged and been cancelled. Every state an item is in is counted:
/// what the states say adds up to the count of the items that have not ended.
fn counts_said(items: &[&web::works::Item], ended: bool) -> Vec<String> {
    type Counts = std::collections::BTreeMap<usize, (State, usize)>;
    let mut projects: std::collections::BTreeMap<Option<&str>, Counts> = std::collections::BTreeMap::new();
    for item in items {
        let state = item.work.state;
        projects
            .entry(item.project.as_deref())
            .or_default()
            .entry(state.place())
            .or_insert((state, 0))
            .1 += 1;
    }
    let over = |state: State| matches!(state, State::Merged | State::Cancelled);
    let said = |counts: &Counts, wanted: bool| -> Vec<String> {
        (counts.values())
            .filter(|(state, _)| over(*state) == wanted)
            .map(|(state, n)| format!("{n} {}", state_words(*state)))
            .collect()
    };
    projects
        .into_iter()
        .map(|(project, counts)| {
            let open: usize = (counts.values())
                .filter(|(state, _)| !over(*state))
                .map(|(_, n)| n)
                .sum();
            // default: an item of no project is counted under `no project`, in words.
            let mut line = format!("{}: {open} not ended", project.unwrap_or("no project"));
            let kinds = said(&counts, false);
            if !kinds.is_empty() {
                line.push_str(&format!(" ({})", kinds.join(", ")));
            }
            let done = if ended { said(&counts, true) } else { Vec::new() };
            if !done.is_empty() {
                line.push_str(&format!("; {}", done.join(", ")));
            }
            line.push('.');
            line
        })
        .collect()
}

/// Every item a list gives, a line each, with what its work does now and when something last happened to it, at most
/// [`LISTED`]: how many more there are, and how to see them, is said, and how many ended are left out. Before them,
/// how many items of each project are in each state, of every item the project, tag and followed choices give, whatever
/// `from` and the most listed leave out. `now` is the time the list is made, to say how long ago that was.
fn list(items: &Items, listing: &Listing, now: u64) -> String {
    if items.items.is_empty() {
        return "No items.".to_string();
    }
    let (tag, from) = (listing.tag.as_deref(), listing.from);
    // The items the owner follows are all given, those that ended too: ending does not stop the owner following one.
    let all = listing.all || listing.followed;
    let chosen_of: Vec<_> = (items.items.iter())
        .filter(|item| tag.is_none_or(|tag| item.tags.iter().any(|t| t == tag)))
        .filter(|item| {
            listing
                .project
                .as_deref()
                .is_none_or(|p| item.project.as_deref() == Some(p))
        })
        .filter(|item| !listing.followed || item.work.followed)
        .collect();
    let mut lines: Vec<String> = (items.outage.iter())
        .filter(|o| o.holds)
        .map(|o| shared_wait(o, None, None))
        .collect();
    lines.extend(counts_said(&chosen_of, all));
    let ended = |item: &&web::works::Item| matches!(item.work.now, Now::Merged { .. } | Now::Cancelled { .. });
    let asked: Vec<_> = (chosen_of.iter().copied())
        .filter(|item| from.is_none_or(|from| item.number >= from))
        .collect();
    let chosen: Vec<_> = asked.iter().copied().filter(|item| all || !ended(item)).collect();
    let hidden = asked.len() - chosen.len();
    if chosen.is_empty() {
        let open = match (listing.followed, listing.all) {
            (true, _) => " that is followed",
            (false, true) => "",
            (false, false) => " that has not ended",
        };
        // default: a list asked for no project says nothing of one.
        let of = (listing.project.as_deref()).map_or_else(String::new, |project| format!(" of the project {project}"));
        lines.push(match tag {
            Some(tag) => format!("No item{open}{of} carries the tag {tag}{}.", from_words(from)),
            None => format!("No item{open}{of}{}.", from_words(from)),
        });
    }
    for item in chosen.iter().take(LISTED) {
        let after = if item.depends_on.is_empty() {
            String::new()
        } else {
            let on: Vec<String> = item.depends_on.iter().map(|on| item_number(*on)).collect();
            format!(", after {}", on.join(", "))
        };
        let tags = match item.tags.is_empty() {
            true => String::new(),
            false => format!(", tagged {}", item.tags.join(", ")),
        };
        let tags = match &item.continues {
            Some(continues) => format!("{tags}, continuing {}", continues_words(continues)),
            None => tags,
        };
        // What it does now says which items it waits for, as the engine says.
        let work = &item.work;
        lines.push(format!(
            "{} \"{}\" at {}, {} on {}{after}{tags}{}: {} ({})",
            item_ref(item.number, item.project.as_deref()),
            item.title,
            level(item.level.as_deref()),
            work_number(work.number),
            work.flow,
            if listing.followed {
                followed_said(work)
            } else {
                String::new()
            },
            self::now(&work.now, Fit::Excerpt(work.number)),
            last_said(work.last, now)
        ));
    }
    // default: `tag.map_or_else(String::new, ..)` and `from.map_or_else(String::new, ..)` write the `--tag` and
    // `--from` of the follow-up command only where the filters were given.
    let tag = tag.map_or_else(String::new, |tag| format!(" --tag {tag}"));
    let tag = match &listing.project {
        Some(project) => format!(" --project {project}{tag}"),
        None => tag,
    };
    let all = if listing.all { " --all" } else { "" };
    let all = if listing.followed {
        format!("{all} --followed")
    } else {
        all.to_string()
    };
    if let Some(next) = chosen.get(LISTED) {
        lines.push(format!(
            "And {} more: wf-agents list{tag}{all} --from {}",
            chosen.len() - LISTED,
            next.number
        ));
    }
    if hidden > 0 {
        let items = if hidden == 1 {
            "item that ended, merged or cancelled"
        } else {
            "items that ended, merged or cancelled"
        };
        // default: `tag.map_or_else(String::new, ..)` and `from.map_or_else(String::new, ..)` write the `--tag` and
        // `--from` of the follow-up command only where the filters were given.
        let from = from.map_or_else(String::new, |from| format!(" --from {from}"));
        lines.push(format!("And {hidden} {items}: wf-agents list{tag} --all{from}"));
    }
    lines.join("\n")
}

/// The open pull requests, a line each, at most [`LISTED`]: each says its project, number, title, whether it is a draft,
/// when it was last updated, its address and the work that keeps it, what that work does now and when something last
/// happened to it, or that no work keeps it. A project whose host could not say, and one whose host has no pull
/// requests, are each said on a line of their own first. What is left out is said by project, with the command that
/// gives it. `now` is the time it is said, to say how long ago things were.
fn pulls_said(pulls: &Pulls, from: Option<u64>, now: u64) -> String {
    let mut lines: Vec<String> = (pulls.failed.iter())
        .map(|unsaid| {
            format!(
                "Project {}: its host could not say which pull requests are open. {}",
                unsaid.project,
                sentence(&unsaid.why)
            )
        })
        .collect();
    lines.extend((pulls.without.iter()).map(|project| format!("Project {project}: its host has no pull requests.")));
    let chosen: Vec<&OpenPull> = (pulls.pulls.iter())
        .filter(|pull| from.is_none_or(|from| pull.number >= from))
        .collect();
    if chosen.is_empty() && lines.is_empty() {
        return format!(
            "No pull request is open{}.",
            // default: no `from` words the filter as none given.
            from.map_or_else(String::new, |from| format!(" numbered {from} or more"))
        );
    }
    lines.extend(chosen.iter().take(LISTED).map(|pull| pull_line(pull, now)));
    // default: the tail of a list that is not longer than the limit is empty.
    let rest = chosen.get(LISTED..).unwrap_or_default();
    let mut said: Vec<&str> = Vec::new();
    for pull in rest {
        if said.contains(&pull.project.as_str()) {
            continue;
        }
        said.push(&pull.project);
        let of: Vec<&&OpenPull> = rest.iter().filter(|other| other.project == pull.project).collect();
        lines.push(format!(
            "And {} more of {}: wf-agents pulls --project {} --from {}",
            of.len(),
            pull.project,
            pull.project,
            pull.number
        ));
    }
    lines.join("\n")
}

/// An open pull request, as a line of the list of them.
fn pull_line(pull: &OpenPull, now: u64) -> String {
    let draft = if pull.draft { " (draft)" } else { "" };
    let keeper = match &pull.work {
        Some(kept) => {
            let (work, item) = (work_number(kept.work), item_number(kept.item));
            format!(
                "{work} of item {item}: {} ({})",
                self::now(&kept.now, Fit::Excerpt(kept.work)),
                last_said(kept.last, now)
            )
        }
        None => "no work keeps it.".to_string(),
    };
    format!(
        "{} pull request {} \"{}\"{draft}, updated {} ago, {}: {keeper}",
        pull.project,
        pull.number,
        pull.title,
        duration(now.saturating_sub(pull.updated)),
        pull.url
    )
}

/// How a work is followed, as a part of its line in a list: nothing where its item is not followed, else that it is and
/// how many areas are new to the owner in it.
fn followed_said(work: &web::works::Summary) -> String {
    match (work.followed, work.news.len()) {
        (false, _) => String::new(),
        (true, 0) => ", followed".to_string(),
        (true, areas) => format!(", followed with {areas} new"),
    }
}

/// The most areas that are new that `show` names, the rest being counted.
const NEWS_SHOWN: usize = 10;

/// What is new to the owner in the work's item, in lines: whether it is followed, and each area that is new, at most
/// [`NEWS_SHOWN`], then how many more there are.
fn news_said(summary: &web::works::Summary) -> Vec<String> {
    if !summary.followed {
        return vec!["Followed: no.".to_string()];
    }
    let areas = summary.news.len();
    if areas == 0 {
        return vec!["Followed: yes, and nothing is new.".to_string()];
    }
    let word = if areas == 1 { "area is" } else { "areas are" };
    let mut lines = vec![format!(
        "Followed: yes, and {areas} {word} new (clear with `wf-agents clear {}`):",
        summary.number
    )];
    for region in summary.news.iter().take(NEWS_SHOWN) {
        lines.push(match region {
            Region::Section { block, .. } => format!("  section {block}"),
            Region::Reply { block, version, .. } => format!("  reply in {block}, version {version}"),
            Region::Talk { n } => format!("  message {n} of the architect in the item's talk"),
        });
    }
    if areas > NEWS_SHOWN {
        lines.push(format!("  and {} more", areas - NEWS_SHOWN));
    }
    lines
}

/// From where a list begins, as the end of a sentence.
fn from_words(from: Option<u64>) -> String {
    // default: no `from` gives no clause because the filter is optional.
    from.map_or_else(String::new, |from| format!(" from {} on", item_number(from)))
}

/// The most entries of each part of a work that grows with it, what happened to its item, its questions, its runs and
/// its sessions, that `show` gives with the rest of the work.
const SHOWN: usize = 10;

/// A part of a work that grows with it, which `show` gives alone, a page at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum Part {
    /// What happened to the work's item since it was added: each change made to it, each cancel and each reopen.
    History,
    /// Each question put to the owner, as it stands, in the order of their names.
    Questions,
    /// Each run of a cell, in the order they started.
    Runs,
    /// Each new session of a line, in the order they began.
    Sessions,
}

impl Part {
    /// Its name, as the command is given it.
    fn name(self) -> String {
        let value = clap::ValueEnum::to_possible_value(&self).expect("every part is given by its name");
        value.get_name().to_string()
    }

    /// What it is of the work, in words.
    fn said(self) -> &'static str {
        match self {
            Part::History => "what happened to its item",
            Part::Questions => "its questions",
            Part::Runs => "its runs",
            Part::Sessions => "its sessions",
        }
    }
}

/// One work: what it does now, when something last happened to it, its pull request, what its item depends on and what
/// depends on it, its cells and blocks and what it took; and of each part that grows with it, at most [`SHOWN`] entries, the latest, or of the questions those not
/// answered first, with how many more there are and the command that gives them. Each free text of it, a reason or a
/// fault or the words of a wait, is given up to [`SHOWN_TEXT`] characters, with how many were left out and the command
/// that gives the whole. `now` is the time it is shown, to say how long ago that was.
fn show(page: &WorkPage, now: u64) -> String {
    show_as(page, now, Fit::Within(page.summary.number))
}

/// [`show`], each free text as `fit` gives it.
fn show_as(page: &WorkPage, now: u64, fit: Fit) -> String {
    let summary = &page.summary;
    let work = summary.number;
    let happened = entries(page, Part::History);
    let (named_work, named_item) = (work_number(work), item_number(summary.item));
    let mut lines = vec![
        format!(
            "Work {named_work} of item {named_item} \"{}\" at {}, {}, on the flow {}.",
            page.title,
            level(page.level.as_deref()),
            project(page.project.as_deref()),
            summary.flow
        ),
        format!("Now: {}", sentence(&self::now(&summary.now, fit))),
        format!(
            "Paused: {}.",
            match summary.paused {
                Some(Pauser::Owner) => format!("by {}", who(summary.paused_by.as_ref())),
                Some(Pauser::Engine) => "by the engine".to_string(),
                None => "no".to_string(),
            }
        ),
        format!(
            "Tags: {}.",
            if page.tags.is_empty() {
                "none".to_string()
            } else {
                page.tags.join(", ")
            }
        ),
        format!("Spent: {}.", spent(&summary.spent)),
        format!(
            "Last happened: {}.",
            match summary.last {
                Some(at) => format!("{}, {} ago", utc(at), duration(now.saturating_sub(at))),
                None => "nothing yet".to_string(),
            }
        ),
        format!(
            "Pull request: {}.",
            match &summary.pull {
                Some(pull) => format!("{}, {}", pull.number, pull.url),
                None => "none".to_string(),
            }
        ),
        format!("Depends on: {}.", dependencies(&page.dependencies.on)),
        format!("Depended on by: {}.", dependencies(&page.dependencies.by)),
    ];
    lines.extend(waits_said(summary, fit));
    // What is new to the owner comes before the item's own line, which ends where its history begins.
    lines.extend(news_said(summary));
    lines.push(format!(
        "Item {named_item} {}",
        added(&page.history, happened.is_empty())
    ));
    latest(&mut lines, &happened, work, Part::History);
    lines.push("Cells:".to_string());
    for cell in &summary.cells {
        // default: a cell with no open run leaves out `in run N`.
        let run = |run: Option<u64>| run.map_or_else(String::new, |run| format!(" in run {run}"));
        let failure = |open: Option<u64>| {
            let run = open.and_then(|open| runs(page).find(|run| run.run == open));
            // default: a last round that gave no failure leaves out the reason, and the cell is still said as failed.
            run.and_then(failure).map_or_else(String::new, |why| format!(": {why}"))
        };
        let state = match cell.state {
            CellState::Running => format!("a round under way{}", run(cell.open)),
            CellState::Calling => format!("a call under way{}", run(cell.open)),
            CellState::Resting => format!("resting{}", run(cell.open)),
            CellState::Failed => format!(
                "its last round failed{}, and is given again once the work is let on{}",
                run(cell.open),
                failure(cell.open)
            ),
            CellState::Skipped => "skipped".to_string(),
            CellState::NotYet => "not yet".to_string(),
            CellState::Again => format!("runs again, its record being run {}", run_or_none(cell.record)),
            CellState::Done => format!("done, its record being run {}", run_or_none(cell.record)),
            CellState::NotRun => "did not run".to_string(),
        };
        lines.push(format!("  {}: {state}", cell.cell));
    }
    lines.push("Blocks:".to_string());
    for block in &page.blocks {
        let Some(latest) = block.versions.last() else {
            continue;
        };
        let count = block.versions.len();
        let what = match &latest.value {
            Some(value) => value.clone(),
            None => format!("{} characters", latest.chars),
        };
        let versions = if count == 1 {
            "1 version".to_string()
        } else {
            format!("{count} versions")
        };
        lines.push(format!(
            "  {}: {versions}, the latest {what}, by {}",
            block.name,
            writer(&latest.by)
        ));
    }
    if !page.questions.is_empty() {
        lines.push("Questions:".to_string());
        // Those not answered first, which may hold the work for the owner.
        let (waiting, other): (Vec<&QuestionPage>, Vec<&QuestionPage>) = page.questions.iter().partition(|q| open(q));
        let order: Vec<&QuestionPage> = waiting.iter().chain(&other).copied().collect();
        lines.extend(order.iter().take(SHOWN).flat_map(|q| question(q, false)));
        let more = order.len().saturating_sub(SHOWN);
        if more > 0 {
            let of = match waiting.len().saturating_sub(SHOWN) {
                0 => String::new(),
                n => format!(", {n} of them not answered"),
            };
            lines.push(format!("  And {more} more{of}: wf-agents show {work} questions"));
        }
    }
    lines.push("Runs:".to_string());
    latest(&mut lines, &entries(page, Part::Runs), work, Part::Runs);
    let sessions = entries(page, Part::Sessions);
    if !sessions.is_empty() {
        lines.push("Sessions:".to_string());
        latest(&mut lines, &sessions, work, Part::Sessions);
    }
    lines.join("\n")
}

/// What the work waits on the owner for, each by what names it and why as `fit` gives the reason: the lines of `list`
/// and `wait` give only the first line of a reason and point here. None where it waits for nothing of the owner.
fn waits_said(summary: &web::works::Summary, fit: Fit) -> Vec<String> {
    if summary.waits.is_empty() {
        return Vec::new();
    }
    let mut lines = vec!["Waits for the owner:".to_string()];
    for wait in &summary.waits {
        let why = fit.text(&wait.why);
        let mut why = why.lines();
        // default: a wait whose reason is empty is said by its key alone.
        lines.push(format!("  {}: {}", wait.key, why.next().unwrap_or_default()));
        lines.extend(why.map(|line| format!("    {line}")));
    }
    lines
}

/// The other item of each dependency, in their order, each that is the main dependency of the item depended on marked;
/// `none` where there is no dependency.
fn dependencies(with: &[Dependency]) -> String {
    if with.is_empty() {
        return "none".to_string();
    }
    let each: Vec<String> = (with.iter())
        .map(|dependency| match dependency.main {
            true => format!("{} (by the main dependency)", item_number(dependency.item)),
            false => item_number(dependency.item),
        })
        .collect();
    each.join(", ")
}

/// One part of a work alone: at most [`LISTED`] of its entries in their order, from the one at this place, the first
/// being one, with how many more there are and the command that gives them.
fn show_part(page: &WorkPage, part: Part, from: usize) -> String {
    let (number, said) = (page.summary.number, part.said());
    let work = work_number(number);
    let all = entries(page, part);
    let from = from.max(1);
    if all.is_empty() {
        return format!("Work {work}, {said}: none.");
    }
    if from > all.len() {
        return format!("Work {work}, {said}: {}, fewer than {from}.", all.len());
    }
    let to = all.len().min(from - 1 + LISTED);
    let mut lines = vec![format!("Work {work}, {said}, {from} to {to} of {}:", all.len())];
    lines.extend(all[from - 1..to].iter().flatten().cloned());
    if to < all.len() {
        lines.push(format!(
            "And {} more: wf-agents show {number} {} --from {}",
            all.len() - to,
            part.name(),
            to + 1
        ));
    }
    lines.join("\n")
}

/// The last [`SHOWN`] entries of a part, each its lines, after how many came before them, where any did, with the
/// command that gives them.
fn latest(lines: &mut Vec<String>, entries: &[Vec<String>], work: u64, part: Part) {
    let before = entries.len().saturating_sub(SHOWN);
    if before > 0 {
        lines.push(format!("  And {before} earlier: wf-agents show {work} {}", part.name()));
    }
    lines.extend(entries[before..].iter().flatten().cloned());
}

/// Whether a question is neither answered nor withdrawn.
fn open(q: &QuestionPage) -> bool {
    q.answer.is_none() && q.withdrawn.is_none()
}

/// The runs of a work, in the order they started.
fn runs(page: &WorkPage) -> impl Iterator<Item = &Run> {
    page.steps.iter().filter_map(|step| match step {
        Step::Run(run) => Some(run),
        _ => None,
    })
}

/// The entries of a part of a work, in their order, each its lines.
fn entries(page: &WorkPage, part: Part) -> Vec<Vec<String>> {
    match part {
        Part::History => {
            // What was changed of the item, each cancel and reopen of it, and each thing a person did to its work, each at
            // its time and by whom.
            let mut happened: Vec<(u64, String)> = (page.history.changes.iter())
                .map(|change| {
                    // default: a change with no reason leaves it out.
                    let why = (change.why.as_deref()).map_or_else(String::new, |why| format!(", because \"{why}\""));
                    let line = format!(
                        "  {}: {}, by {}{why}",
                        utc(change.time),
                        item_changed(&change.what),
                        who(change.by.as_ref())
                    );
                    (change.time, line)
                })
                .collect();
            for step in &page.steps {
                match step {
                    Step::Cancelled { time, why, actor, .. } => {
                        // default: a cancel with no reason is said as `no reason being given`.
                        let why = (why.as_deref()).map_or_else(
                            || ", no reason being given".to_string(),
                            |why| format!(", because \"{why}\""),
                        );
                        happened.push((
                            *time,
                            format!("  {}: cancelled, by {}{why}", utc(*time), who(actor.as_ref())),
                        ));
                    }
                    Step::MergedOutside { time, why, actor, .. } => {
                        // default: a merge outside with no reason is said as `no reason being given`.
                        let why = (why.as_deref()).map_or_else(
                            || ", no reason being given".to_string(),
                            |why| format!(", because \"{why}\""),
                        );
                        happened.push((
                            *time,
                            format!(
                                "  {}: merged outside the engine, by {}{why}",
                                utc(*time),
                                who(actor.as_ref())
                            ),
                        ));
                    }
                    Step::Reopened { time, why, actor, .. } => {
                        happened.push((
                            *time,
                            format!(
                                "  {}: reopened, by {}, because \"{why}\"",
                                utc(*time),
                                who(actor.as_ref())
                            ),
                        ));
                    }
                    // A pause of the engine's own is the engine's, and says no person.
                    Step::Paused {
                        time,
                        by: Pauser::Owner,
                        why,
                        actor,
                        ..
                    } => {
                        let why = (why.as_deref()).map_or_else(String::new, |why| format!(", because \"{why}\""));
                        happened.push((
                            *time,
                            format!("  {}: paused, by {}{why}", utc(*time), who(actor.as_ref())),
                        ));
                    }
                    Step::Resumed { time, actor, .. } => {
                        happened.push((
                            *time,
                            format!("  {}: let on, by {}", utc(*time), who(actor.as_ref())),
                        ));
                    }
                    Step::LetGo { time, cell, actor, .. } => {
                        happened.push((
                            *time,
                            format!("  {}: let {cell} go on, by {}", utc(*time), who(actor.as_ref())),
                        ));
                    }
                    Step::Wrote {
                        time,
                        block,
                        by: Writer::Owner,
                        actor,
                        why,
                        ..
                    } => {
                        let why = (why.as_deref()).map_or_else(String::new, |why| format!(", because \"{why}\""));
                        happened.push((
                            *time,
                            format!("  {}: wrote {block}, by {}{why}", utc(*time), who(actor.as_ref())),
                        ));
                    }
                    _ => {}
                }
            }
            happened.sort_by_key(|(time, _)| *time);
            happened.into_iter().map(|(_, line)| vec![line]).collect()
        }
        Part::Questions => page.questions.iter().map(|q| question(q, true)).collect(),
        Part::Runs => runs(page).map(run_said).collect(),
        Part::Sessions => (page.steps.iter())
            .filter_map(|step| match step {
                Step::Session { at, line, why, .. } => Some(vec![format!("  {line} at {at}: {}", session_why(why))]),
                _ => None,
            })
            .collect(),
    }
}

/// How a round missed its session's cache and why: what differed from the call before, that nothing did, which is a
/// fault of wf-agents, or that the records do not say.
fn missed_said(number: usize, missed: &web::works::Missed) -> String {
    let cause = match (missed.differs.is_empty(), missed.unknown) {
        (false, _) => format!("{} differed from the call before", missed.differs.join(", ")),
        (true, true) => "the cause is not known: the records do not say what the call before was given, or the \
            prompt grew shorter with no compaction recorded"
            .to_string(),
        (true, false) => "nothing before the messages differed, a fault of wf-agents".to_string(),
    };
    format!(
        "    round {number} missed its session's cache: read {} of the {} tokens it held; {cause}",
        missed.read, missed.held
    )
}

/// A run, in lines: its rounds and calls, the context its last round ended with, its session's compactions and how it
/// ended; then each of its rounds that missed its session's prompt cache, with what differed before the messages, or
/// that nothing did, which is a fault of wf-agents, or that the records do not say; then what of it went past the
/// lines of its history.
fn run_said(run: &Run) -> Vec<String> {
    let rounds = if run.rounds.len() == 1 {
        "1 round".to_string()
    } else {
        format!("{} rounds", run.rounds.len())
    };
    let calls: Vec<String> = run.calls.iter().map(|call| call.call.to_string()).collect();
    let calls = if calls.is_empty() {
        String::new()
    } else {
        format!(", calls {}", calls.join(", "))
    };
    let end = match (&run.end, failure(run)) {
        (None, Some(why)) => format!("open, its last round failed: {why}"),
        (None, None) => "open".to_string(),
        (Some(web::works::RunEnd::Finished { .. }), _) => "finished".to_string(),
        (Some(web::works::RunEnd::Abandoned { .. }), _) => "abandoned".to_string(),
    };
    let last = run.rounds.iter().rev().find(|round| round.ended.is_some());
    let context = last
        .and_then(|round| round.context)
        // default: a last ended round with no context leaves it out of the line.
        .map_or_else(String::new, |context| {
            format!(", its last round ending with a context of {context} tokens")
        });
    let compactions: u32 = run.rounds.iter().map(|round| round.compactions).sum();
    let compacted = match compactions {
        0 => String::new(),
        1 => ", its session compacted once".to_string(),
        n => format!(", its session compacted {n} times"),
    };
    let mut lines = vec![format!(
        "  run {} of {}: {rounds}{calls}{context}{compacted}, {end}",
        run.run, run.cell
    )];
    for round in &run.rounds {
        let Some(missed) = &round.missed else {
            continue;
        };
        lines.push(missed_said(round.number, missed));
    }
    lines.extend(past_of(run));
    lines
}

/// What an item was as it was added, as the end of a sentence about it, and whether anything happened to it since.
fn added(history: &ItemHistory, unchanged: bool) -> String {
    let first = &history.first;
    let after = if first.depends_on.is_empty() {
        String::new()
    } else {
        let on: Vec<String> = first.depends_on.iter().map(|on| item_number(*on)).collect();
        format!(", after {}", on.join(", "))
    };
    let tags = match first.tags.is_empty() {
        true => String::new(),
        false => format!(", tagged {}", first.tags.join(", ")),
    };
    let tags = match &first.continues {
        Some(continues) => format!("{tags}, continuing {}", continues_words(continues)),
        None => tags,
    };
    format!(
        "was added as \"{}\" at {}{after}{tags}{}",
        first.title,
        level(first.level.as_deref()),
        if unchanged {
            ", and has not changed."
        } else {
            "; changed since:"
        }
    )
}

/// What a change of an item did, as a clause.
fn item_changed(what: &ItemChanged) -> String {
    match what {
        ItemChanged::Title { title } => format!("titled \"{title}\""),
        ItemChanged::Level { level } => format!("put at level {level}"),
        ItemChanged::DependsOn { item } => format!("came to depend on {}", item_number(*item)),
        ItemChanged::NoLongerDependsOn { item } => format!("no longer depends on {}", item_number(*item)),
        ItemChanged::Main { item } => format!("its dependency on {} made the main one", item_number(*item)),
        ItemChanged::Tagged { tag } => format!("tagged {tag}"),
        ItemChanged::Untagged { tag } => format!("no longer tagged {tag}"),
        ItemChanged::Continues {
            continues: Some(continues),
        } => {
            format!("came to continue {}", continues_words(continues))
        }
        ItemChanged::Continues { continues: None } => "no longer continues anything".to_string(),
    }
}

/// An item's level, in words.
fn level(level: Option<&str>) -> String {
    match level {
        Some(level) => format!("level {level}"),
        None => "no level".to_string(),
    }
}

/// An item's project, in words: the name the installation's settings give it.
fn project(project: Option<&str>) -> String {
    match project {
        Some(project) => format!("project {project}"),
        None => "no project".to_string(),
    }
}

/// An item as a line of a command that lists items names it: its number and its project, so that items of several
/// projects are told apart where they are listed together. Every such line begins with it.
fn item_ref(number: u64, project: Option<&str>) -> String {
    format!("{} ({})", item_number(number), self::project(project))
}

/// When something last happened to a work, how long ago, as a clause: none where nothing has.
fn last_said(last: Option<u64>, now: u64) -> String {
    match last {
        Some(at) => format!("last happened {} ago", duration(now.saturating_sub(at))),
        None => "nothing has happened yet".to_string(),
    }
}

/// Why a session of a line began, as a clause.
fn session_why(why: &SessionWhy) -> String {
    match why {
        SessionWhy::Limit { context, limit } => {
            format!("a new one, its context having been {context} tokens, past the limit of {limit}")
        }
        SessionWhy::Program { was } => format!("a new one, its rounds running with another agents' program than {was}"),
        SessionWhy::Model { was } => format!("a new one, its rounds running on another model than {was}"),
        SessionWhy::Changed { context } => {
            let changed =
                "a new one, the rules or the form of return its agents are given having changed since it began";
            match context {
                Some(context) => format!("{changed}, the session it left holding {context} tokens of context"),
                None => changed.to_string(),
            }
        }
        SessionWhy::Account => "a new one, its rounds running under another account".to_string(),
        SessionWhy::Owner => "a new one, as the owner asked".to_string(),
        SessionWhy::Flagged => "a new one, the service's safety check having flagged its last round".to_string(),
        SessionWhy::Guarded => "a new one, the run guard having stopped its last round".to_string(),
        SessionWhy::TooLong => "a new one, its last round's prompt having been too long for the model".to_string(),
        SessionWhy::Lost => "begun again, the agents' program having lost it".to_string(),
        SessionWhy::Compacted => "compacted: it holds only a summary of what it read".to_string(),
    }
}

/// What changes made together did, a line each in the order asked: what each item is now, or that it was so already.
/// A reopened item says how to let its work on, and an item that came to depend on a cancelled one says that its work
/// does not wait for it.
fn changed(changes: &[ChangeAsked], done: &[bool], items: Option<&Items>) -> String {
    let of = |item: u64| items.and_then(|items| items.items.iter().find(|i| i.number == item));
    let work_of = |item: u64| of(item).map(|i| i.work.number);
    let cancelled = |item: u64| of(item).is_some_and(|i| matches!(i.work.now, Now::Cancelled { .. }));
    let lines: Vec<String> = (changes.iter().zip(done))
        .map(|(change, done)| match (change, *done) {
            (ChangeAsked::Title { item, title }, true) => {
                format!(
                    "{item} is titled \"{title}\"; the title it had is kept in its history.",
                    item = item_number(*item)
                )
            }
            (ChangeAsked::Title { item, title }, false) => {
                format!("{item} was titled \"{title}\" already.", item = item_number(*item))
            }
            (ChangeAsked::Level { item, level }, true) => {
                format!(
                    "{item} is at level {level}: its work's rounds run on it from now on.",
                    item = item_number(*item)
                )
            }
            (ChangeAsked::Level { item, level }, false) => {
                format!("{item} was at level {level} already.", item = item_number(*item))
            }
            (ChangeAsked::DependsOn { item, on }, true) if cancelled(*on) => {
                format!(
                    "{item} depends on {on}, which is cancelled: its work does not wait for it.",
                    item = item_number(*item),
                    on = item_number(*on)
                )
            }
            (ChangeAsked::DependsOn { item, on }, true) => {
                format!(
                    "{item} depends on {on}: its work waits for it to merge.",
                    item = item_number(*item),
                    on = item_number(*on)
                )
            }
            (ChangeAsked::DependsOn { item, on }, false) => format!(
                "{item} depended on {on} already.",
                item = item_number(*item),
                on = item_number(*on)
            ),
            (ChangeAsked::NoLongerDependsOn { item, on }, _) => format!(
                "{item} no longer depends on {on}.",
                item = item_number(*item),
                on = item_number(*on)
            ),
            (ChangeAsked::Main { item, on }, true) => format!(
                "{item} depends on {on} by its main dependency: the page draws {on} whole under {item}.",
                item = item_number(*item),
                on = item_number(*on)
            ),
            (ChangeAsked::Main { item, on }, false) => format!(
                "{item} depended on {on} by its main dependency already.",
                item = item_number(*item),
                on = item_number(*on)
            ),
            (ChangeAsked::Tag { item, tag }, true) => format!("{item} is tagged {tag}.", item = item_number(*item)),
            (ChangeAsked::Tag { item, tag }, false) => {
                format!("{item} was tagged {tag} already.", item = item_number(*item))
            }
            (ChangeAsked::Untag { item, tag }, _) => {
                format!("{item} is no longer tagged {tag}.", item = item_number(*item))
            }
            (
                ChangeAsked::Continues {
                    item,
                    continues: Some(continues),
                },
                true,
            ) => format!(
                "{item} continues {}: its work starts from the head of that, until its branch is made.",
                continues_words(continues),
                item = item_number(*item)
            ),
            (
                ChangeAsked::Continues {
                    item,
                    continues: Some(continues),
                },
                false,
            ) => format!(
                "{item} continued {} already.",
                continues_words(continues),
                item = item_number(*item)
            ),
            (ChangeAsked::Continues { item, continues: None }, true) => {
                format!(
                    "{item} continues nothing: its work starts from the head of main.",
                    item = item_number(*item)
                )
            }
            (ChangeAsked::Continues { item, continues: None }, false) => {
                format!("{item} continued nothing already.", item = item_number(*item))
            }
            (ChangeAsked::Cancel { item }, _) => format!("{item} is cancelled.", item = item_number(*item)),
            (ChangeAsked::MergedOutside { item, pull }, _) => format!(
                "{item} is ended as merged by pull request {pull}, outside the engine.",
                item = item_number(*item)
            ),
            (ChangeAsked::Reopen { item }, _) => match work_of(*item) {
                Some(work) => format!(
                    "{item} is reopened, paused: let it on with `wf-agents resume {work}`.",
                    item = item_number(*item)
                ),
                None => format!("{item} is reopened, paused.", item = item_number(*item)),
            },
        })
        .collect();
    lines.join("\n")
}

/// What changed in the plan since the mark, a line for each group of changes made together, oldest first, then how
/// many more there are, and how to ask again from here.
fn plan_changes(answer: &PlanChanges, marked: bool) -> String {
    let mut lines = Vec::new();
    if answer.lines.is_empty() {
        lines.push(match marked {
            true => "Nothing changed in the plan since the mark.".to_string(),
            false => "The plan has no items.".to_string(),
        });
    }
    // Changes made together share a time, a reason and a maker, and are said on one line.
    let mut groups: Vec<(u64, Option<&str>, Option<&work::Actor>, Vec<String>)> = Vec::new();
    for line in &answer.lines {
        let what = match &line.what {
            PlanChange::Added {
                level: at,
                depends_on,
                tags,
            } => {
                let after = match depends_on.is_empty() {
                    true => String::new(),
                    false => {
                        let on: Vec<String> = depends_on.iter().map(|on| item_number(*on)).collect();
                        format!(", after {}", on.join(", "))
                    }
                };
                let tags = match tags.is_empty() {
                    true => String::new(),
                    false => format!(", tagged {}", tags.join(", ")),
                };
                format!(
                    "{} added as \"{}\" at {}{after}{tags}",
                    item_ref(line.item, line.project.as_deref()),
                    line.title,
                    level(at.as_deref())
                )
            }
            PlanChange::Changed { change } => format!(
                "{} {}",
                item_ref(line.item, line.project.as_deref()),
                item_changed(change)
            ),
            PlanChange::Cancelled => format!("{} cancelled", item_ref(line.item, line.project.as_deref())),
            PlanChange::MergedOutside { pull } => format!(
                "{} merged outside the engine by pull request {pull}",
                item_ref(line.item, line.project.as_deref())
            ),
            PlanChange::Reopened => format!("{} reopened", item_ref(line.item, line.project.as_deref())),
            PlanChange::Written { block } => format!(
                "{} had its {block} rewritten",
                item_ref(line.item, line.project.as_deref())
            ),
        };
        match groups.last_mut() {
            Some((time, why, by, said))
                if *time == line.time && *why == line.why.as_deref() && *by == line.by.as_ref() =>
            {
                said.push(what)
            }
            _ => groups.push((line.time, line.why.as_deref(), line.by.as_ref(), vec![what])),
        }
    }
    for (time, why, by, said) in groups {
        // default: a group with no reason leaves it out.
        let why = why.map_or_else(String::new, |why| format!(", because \"{why}\""));
        lines.push(format!("{}: {}, by {}{why}.", utc(time), said.join("; "), who(by)));
    }
    if answer.left_out > 0 {
        lines.push(format!("And {} more, given again from this mark.", answer.left_out));
    }
    lines.push(format!("Next: wf-agents changes --since {}", answer.mark));
    lines.join("\n")
}

/// Who did something, in words: the owner, a session by its name, or, where it was kept before who did it was kept,
/// that it is not known, which is never said as the owner.
fn who(by: Option<&work::Actor>) -> String {
    match by {
        Some(work::Actor::Owner) => "the owner".to_string(),
        Some(work::Actor::Session(name)) => format!("the session {name}"),
        None => "someone who was not kept".to_string(),
    }
}

/// An item in a row: its number, title, level and tags, and how its work stands.
fn row(row: &Row) -> String {
    let tags = match row.tags.is_empty() {
        true => String::new(),
        false => format!(", tagged {}", row.tags.join(", ")),
    };
    format!(
        "{} \"{}\" at {}{tags}, {}",
        item_ref(row.item, row.project.as_deref()),
        row.title,
        level(row.level.as_deref()),
        match row.standing {
            Standing::Merged => "merged",
            Standing::Cancelled => "cancelled",
            Standing::Paused => "paused",
            Standing::Held => "held by the engine for a person",
            Standing::Going => "going on",
            Standing::Fault => "unable to go on",
        }
    )
}

/// The items that could be let on now, the first of them a line each, and how many more there are.
fn candidates_said(candidates: &Candidates) -> String {
    let mut lines = vec![format!(
        "{} of {} slots taken; {} {} could be let on now{}",
        candidates.taken,
        candidates.slots,
        candidates.total,
        if candidates.total == 1 { "item" } else { "items" },
        if candidates.total == 0 {
            "."
        } else {
            ", those more items wait for first:"
        }
    )];
    for candidate in &candidates.rows {
        let waited = match candidate.waited_by {
            0 => "nothing waits for it".to_string(),
            1 => "1 open item waits for it".to_string(),
            n => format!("{n} open items wait for it"),
        };
        let begun = match candidate.started {
            true => "goes on where it was paused",
            false => "begins",
        };
        lines.push(format!(
            "  {}; {waited}; let on, it {begun}: wf-agents resume {}",
            row(&candidate.row),
            candidate.row.work
        ));
    }
    let more = candidates.total.saturating_sub(candidates.rows.len());
    if more > 0 {
        lines.push(format!("  And {more} more, which fewer items wait for."));
    }
    if candidates.waiting > 0 {
        let (items, waits) = match candidates.waiting {
            1 => ("item is", "its pause waits"),
            _ => ("items are", "their pauses wait"),
        };
        lines.push(format!(
            "{} paused {items} not among them: {waits} for items that have neither merged nor been cancelled \
             (`wf-agents list` says which).",
            candidates.waiting
        ));
    }
    lines.join("\n")
}

/// Where a text is mentioned, a line each, and how many more places there are.
fn hits_said(hits: &Hits, text: &str) -> String {
    if hits.hits.is_empty() {
        return format!("Nothing mentions {text:?}.");
    }
    let mut lines = Vec::new();
    for hit in &hits.hits {
        let field = match &hit.field {
            Field::Title => "title".to_string(),
            Field::Block { block } => block.clone(),
            Field::Why { time } => format!("why, at {}", utc(*time)),
        };
        let again = match hit.again {
            0 => String::new(),
            n => format!(" ({n} more there)"),
        };
        lines.push(format!(
            "{} \"{}\", {field}: {}{again}",
            item_ref(hit.item, hit.project.as_deref()),
            hit.title,
            hit.snippet
        ));
    }
    if hits.more > 0 {
        lines.push(format!(
            "And {} more places: give a longer text, or --limit {}.",
            hits.more,
            hits.hits.len() + hits.more
        ));
    }
    lines.join("\n")
}

/// What an item waits for and what waits for it, as two trees of lines, indented a step for each item between.
fn graph_said(graph: &Graph, depth: usize, way: Option<&str>) -> String {
    let mut lines = vec![row(&graph.item)];
    // Up is what it depends on, what it waits for; down what depends on it, what waits for it.
    if way != Some("down") {
        match graph.up.is_empty() {
            true => lines.push("It depends on no item.".to_string()),
            false => {
                lines.push("It depends on:".to_string());
                graph_nodes(&mut lines, &graph.up, 1);
            }
        }
    }
    if way != Some("up") {
        match graph.down.is_empty() {
            true => lines.push("No item depends on it.".to_string()),
            false => {
                lines.push("What depends on it:".to_string());
                graph_nodes(&mut lines, &graph.down, 1);
            }
        }
    }
    if graph.left_out > 0 {
        lines.push(format!(
            "And {} more past the depth of {depth}: walk from an item above, or give a greater --depth.",
            graph.left_out
        ));
    }
    lines.join("\n")
}

/// The nodes of a walk under one, indented a step further.
fn graph_nodes(lines: &mut Vec<String>, nodes: &[Node], indent: usize) {
    for node in nodes {
        let pad = "  ".repeat(indent);
        let tail = match (node.again, node.beyond) {
            (true, _) => ", shown above".to_string(),
            (false, 0) => String::new(),
            (false, n) => format!(", and {n} more past it"),
        };
        let main = match node.main {
            true => ", by the main dependency",
            false => "",
        };
        lines.push(format!("{pad}{}{main}{tail}", row(&node.row)));
        graph_nodes(lines, &node.next, indent + 1);
    }
}

/// The tags items carry, a line each.
fn tags_said(tags: &Tags, observed: &TagsPage) -> String {
    let mut names: Vec<&str> = (tags.tags.iter().map(|t| t.tag.as_str()))
        .chain(observed.tags.iter().map(|t| t.tag.as_str()))
        .collect();
    names.sort_unstable();
    names.dedup();
    if names.is_empty() {
        return "No item or observation carries a tag.".to_string();
    }
    let lines: Vec<String> = (names.into_iter())
        .map(|name| {
            let mut parts = Vec::new();
            if let Some(tag) = tags.tags.iter().find(|t| t.tag == name) {
                parts.push(format!("{} open of {}", tag.open, tag.items));
            }
            if let Some(tag) = observed.tags.iter().find(|t| t.tag == name) {
                parts.push(format!(
                    "{} not handled of {} observations",
                    tag.unhandled, tag.carrying
                ));
            }
            format!("{name}: {}", parts.join("; "))
        })
        .collect();
    lines.join("\n")
}

/// The blocks whose text is to be read, with the number of the version of each: the one named, or every block people
/// write, as the flow declares them, whose latest version the owner wrote, which is the item's own text. The owner's
/// words to a cell and answers are the owner's too, and no text of the item's.
fn texts_of(page: &WorkPage, block: Option<&str>) -> Result<Vec<(String, u64)>, String> {
    let latest = |b: &web::works::Block| b.versions.last().map(|v| (b.name.clone(), v.number));
    match block {
        Some(name) => {
            let found = page.blocks.iter().find(|b| b.name == name).and_then(latest);
            found.map(|found| vec![found]).ok_or_else(|| {
                let names: Vec<&str> = page.blocks.iter().map(|b| b.name.as_str()).collect();
                format!(
                    "{} has no version of {name}: the blocks it has are {}.",
                    item_number(page.summary.item),
                    names.join(", ")
                )
            })
        }
        None => {
            // As the flow declares them; a work that ended is given no flow, and its item's text is what the card of
            // the version it ran on shows (decision a-works-past-is-drawn-from-its-outline).
            let people = |name: &str| match &page.flow {
                Some(flow) => (flow.blocks.iter()).any(|b| b.name == name && b.written_by.people),
                None => page.outline.card.iter().any(|shown| shown == name),
            };
            Ok((page.blocks.iter())
                .filter(|b| people(&b.name) && b.versions.last().is_some_and(|v| v.by == Writer::Owner))
                .filter_map(latest)
                .collect())
        }
    }
}

/// How many characters of a section's first paragraph a short text keeps.
const PARAGRAPH: usize = 240;

/// How many characters of each free text of a work `show` gives, unless it is asked for the whole.
const SHOWN_TEXT: usize = 2_000;

/// The text of an item's blocks: each in short, of each section its heading and first paragraph, cut, with the length
/// of the whole; or one whole, where asked. Without a block named, the other blocks the work has are named after.
fn text_said(item: u64, page: &WorkPage, texts: &[(String, String)], whole: bool, named: bool) -> String {
    let mut lines = vec![format!("{} \"{}\":", item_number(item), page.title)];
    if texts.is_empty() {
        lines.push("  No person has written a block of it.".to_string());
    }
    for (name, content) in texts {
        if whole {
            lines.push(format!("{name}:"));
            lines.push(content.clone());
            continue;
        }
        let chars = content.chars().count();
        lines.push(format!("{name} ({chars} characters):"));
        let short = short(content);
        lines.extend(short.lines.iter().map(|line| format!("  {line}")));
        if short.cut {
            lines.push(format!("  (in short; whole: wf-agents text {item} {name} --whole)"));
        }
    }
    let shown: Vec<&str> = texts.iter().map(|(name, _)| name.as_str()).collect();
    let others: Vec<String> = (page.blocks.iter())
        .filter(|b| !shown.contains(&b.name.as_str()))
        .filter_map(|b| {
            b.versions
                .last()
                .map(|v| format!("{} ({} characters)", b.name, v.chars))
        })
        .collect();
    if !named && !others.is_empty() {
        lines.push(format!(
            "Its other blocks: {}; one is read with wf-agents text {item} BLOCK.",
            others.join(", ")
        ));
    }
    lines.join("\n")
}

/// A text in short, and whether anything was left out.
struct Short {
    lines: Vec<String>,
    cut: bool,
}

/// A text in short: of each section, a heading line of Markdown starting one, its heading and its first paragraph, each
/// paragraph cut to [`PARAGRAPH`] characters, a cut marked with `…`. A text with no heading is one section.
fn short(text: &str) -> Short {
    let mut lines = Vec::new();
    let mut cut = false;
    // Each section: its heading, where it has one, and its paragraphs, each its lines joined.
    let mut sections: Vec<(Option<String>, Vec<String>)> = vec![(None, Vec::new())];
    let mut paragraph = String::new();
    let end = |sections: &mut Vec<(Option<String>, Vec<String>)>, paragraph: &mut String| {
        if !paragraph.trim().is_empty()
            && let Some(section) = sections.last_mut()
        {
            section.1.push(paragraph.trim().to_string());
        }
        paragraph.clear();
    };
    for line in text.lines() {
        if line.trim_start().starts_with('#') {
            end(&mut sections, &mut paragraph);
            sections.push((Some(line.trim().to_string()), Vec::new()));
        } else if line.trim().is_empty() {
            end(&mut sections, &mut paragraph);
        } else {
            if !paragraph.is_empty() {
                paragraph.push(' ');
            }
            paragraph.push_str(line.trim());
        }
    }
    end(&mut sections, &mut paragraph);
    for (heading, paragraphs) in sections {
        if heading.is_none() && paragraphs.is_empty() {
            continue;
        }
        if let Some(heading) = heading {
            lines.push(heading);
        }
        cut |= paragraphs.len() > 1;
        if let Some(first) = paragraphs.first() {
            if first.chars().count() > PARAGRAPH {
                cut = true;
                lines.push(format!("{}…", first.chars().take(PARAGRAPH).collect::<String>()));
            } else {
                lines.push(first.clone());
            }
        }
    }
    Short { lines, cut }
}

/// What needs the planner, a line each, then how many more there are, and how to ask again from here. An answer that
/// gives what stands whole says so first, and when it gives it again.
fn attention(answer: &Attention, now: u64) -> String {
    let mut lines = Vec::new();
    let again = duration(answer.again);
    match (answer.whole, answer.lines.is_empty()) {
        (true, true) => lines.push(format!(
            "Nothing stands to be handled; what comes is given as it comes, and what stands every {again}."
        )),
        (false, true) => lines.push("Nothing new since the mark.".to_string()),
        (true, false) => lines.push(format!(
            "Everything that stands to be handled, most pressing first, given again every {again} until it is gone:"
        )),
        (false, false) => {}
    }
    for line in &answer.lines {
        lines.push(heed(line, now));
    }
    if answer.left_out > 0 {
        lines.push(format!("And {} more, given at once from this mark.", answer.left_out));
    }
    lines.push(format!("Next: wf-agents wait --since {}", answer.mark));
    lines.join("\n")
}

/// One thing for the planner: the item and its work, what it does, and since when.
fn heed(line: &Line, now: u64) -> String {
    let (of, said) = match line {
        Line::Together {
            since,
            by_owner,
            by_engine,
        } => {
            let mut said = Vec::new();
            if *by_engine > 0 {
                said.push(format!("{}.", started_held(*by_engine)));
            }
            if *by_owner > 0 {
                said.push(format!(
                    "The owner paused {by_owner} works together: none begins a round but to answer a person's words to its cell."
                ));
            }
            return format!("{} For {}.", said.join(" "), duration(now.saturating_sub(*since)));
        }
        Line::MainRed {
            since,
            project,
            tests,
            checks,
            works,
            nightly,
        } => {
            return main_red(
                project,
                (tests, checks, works, nightly),
                duration(now.saturating_sub(*since)),
            );
        }
        Line::NightlyUnknown {
            since,
            project,
            workflow,
            reason,
        } => {
            return nightly_unknown(project, workflow, reason, *since, now);
        }
        // The engine added an observation, for a work or for none, which stands until handled.
        Line::Observed {
            of,
            since,
            observation,
            title,
        } => {
            let title = title
                .as_deref()
                // default: an observation the engine added with no title is said by its number alone.
                .map_or_else(String::new, |title| format!(" \"{title}\""));
            // default: an observation of no work is said without the item and the work it is for.
            let for_the_work = of.as_ref().map_or_else(String::new, |of| {
                format!(
                    " for item {item} \"{item_title}\", work {work}",
                    item = item_number(of.item),
                    item_title = cut_title(&of.title),
                    work = work_number(of.work),
                )
            });
            return format!(
                "The engine added observation O{observation}{title}{for_the_work}, {held} ago; it stands until an item \
                 takes it in or it is deleted (`wf-agents observations` lists it).",
                held = duration(now.saturating_sub(*since)),
            );
        }
        // The shared wait, and where the agents' command line cannot run, what the owner does, said here alone.
        Line::Agents { since, outage: o, mend } => {
            let held = duration(now.saturating_sub(*since));
            return shared_wait(o, Some(&held), mend.as_deref());
        }
        // How long first, as what a stall says ends as a sentence.
        Line::Fault { of, since, now: is }
        | Line::Broken { of, since, now: is }
        | Line::Stalled { of, since, now: is } => (
            of,
            format!(
                "for {}, {}",
                duration(now.saturating_sub(*since)),
                self::now(is, Fit::Excerpt(of.work))
            ),
        ),
        Line::Turn {
            since,
            project,
            holder,
            now: is,
            waiting,
        } => {
            let project = project
                .as_deref()
                // default: an optional project is left out of the turn line, the `_ => String::new()` arms leave out "
                // at CELL" for states that have no cell, and `_ => "none of which is going on"` is the plural wording.
                .map_or_else(String::new, |project| format!(" of {project}"));
            let waiting: Vec<String> = waiting.iter().map(|of| work_number(of.work)).collect();
            return format!(
                "The turn{project} to check and merge is held by item {item} \"{title}\", work {work}, whose round or \
                 call has been under way for {held}; now {is}. Waiting for the turn: {waiting}.",
                item = item_number(holder.item),
                title = cut_title(&holder.title),
                work = work_number(holder.work),
                held = duration(now.saturating_sub(*since)),
                is = self::now(is, Fit::Excerpt(holder.work)),
                waiting = waiting.join(", ")
            );
        }
        Line::Queued {
            of,
            since,
            runner,
            now: is,
        } => (
            of,
            format!(
                "has waited for the runner {runner} for {}: {}",
                duration(now.saturating_sub(*since)),
                self::now(is, Fit::Excerpt(of.work))
            ),
        ),
        Line::Machine {
            of,
            since,
            machine,
            behind,
            now: is,
        } => {
            let behind = match behind {
                Some(holder) => format!(
                    "behind item {item} \"{title}\", work {work}",
                    item = item_number(holder.item),
                    title = cut_title(&holder.title),
                    work = work_number(holder.work)
                ),
                None => "behind a run there the engine's turns do not hold".to_string(),
            };
            (
                of,
                format!(
                    "its measurement has waited for its turn on the machine {machine} for {}, {behind}: {}",
                    duration(now.saturating_sub(*since)),
                    self::now(is, Fit::Excerpt(of.work))
                ),
            )
        }
        Line::Ahead { of, questions, .. } => {
            let asked: Vec<String> = (questions.iter())
                .map(|AskedAhead { name, since }| format!("{name} ({})", duration(now.saturating_sub(*since))))
                .collect();
            let them = if questions.len() == 1 {
                "a question"
            } else {
                "questions"
            };
            (
                of,
                format!("has {them} the owner may answer ahead: {}", asked.join(", ")),
            )
        }
        Line::Unexplained { of, since, now: is } => (
            of,
            format!(
                "the owner paused it {} ago and said no reason: {}",
                duration(now.saturating_sub(*since)),
                self::now(is, Fit::Excerpt(of.work))
            ),
        ),
        Line::Slots {
            since,
            slots,
            free,
            items,
        } => {
            let items = match *items {
                1 => "1 item could".to_string(),
                n => format!("{n} items could"),
            };
            return format!(
                "{free} of {slots} slots are free while {items} be let on, the first of them for {} \
                 (`wf-agents candidates` lists them).",
                duration(now.saturating_sub(*since))
            );
        }
        Line::Roots {
            items, more, others, ..
        } => {
            let said: Vec<String> = (items.iter())
                .map(|root| {
                    format!(
                        "item {item} \"{title}\"{ended} for {since}",
                        item = item_number(root.of.item),
                        title = cut_title(&root.of.title),
                        ended = if root.ended { " (ended)" } else { "" },
                        since = duration(now.saturating_sub(root.since))
                    )
                })
                .collect();
            // The items past those said whole are named by their numbers, as many as the line holds; the rest come as
            // these are given a parent.
            let more = match *more {
                0 => String::new(),
                n => {
                    let named: Vec<String> = others.iter().map(|item| item_number(*item)).collect();
                    let past = n.saturating_sub(named.len() as u64);
                    let past = match past {
                        0 => String::new(),
                        past => format!(", and {past} more, which come as these are given a parent"),
                    };
                    format!(" {n} more are not said whole: {}{past}.", named.join(", "))
                }
            };
            return format!(
                "Items stand at a root of the tree, no deliverable and with no parent of their own project: {}.{more} \
                 An item that has not ended needs a parent of its own project that has not ended; give each a parent \
                 with `wf-agents change PARENT:depends-on=N`, PARENT an item of the same project.",
                said.join("; ")
            );
        }
        // What it waits on the owner for, at the cell it stands at, each by why, a question by the first line of what
        // it asks, each a sentence. What the owner does about the agents' command line is said on the line of the wait
        // every work shares.
        Line::ForAPerson {
            of,
            since,
            waits,
            now: is,
        } => {
            let at = match is {
                Now::Waits { at, .. } | Now::Stalled { at, .. } | Now::Paused { at, .. } => format!(" at {at}"),
                Now::Round { cell, .. } | Now::Next { cell } => format!(" at {cell}"),
                _ => String::new(),
            };
            let why: Vec<String> = waits
                .iter()
                .map(|wait| sentence(&excerpt(&wait.why, of.work)))
                .collect();
            let waited = duration(now.saturating_sub(*since));
            (of, format!("waits for the owner{at} for {waited}: {}", why.join(" ")))
        }
        Line::Idle {
            of,
            since,
            now: is,
            items,
        } => {
            let at = match is {
                Now::Waits { at, .. } => format!(" at {at}"),
                _ => String::new(),
            };
            let why: Vec<String> = (items.iter())
                .map(|idle| format!("{} {}", item_number(idle.item), stuck(idle.why)))
                .collect();
            let none = match items.len() {
                1 => "which is not going on",
                _ => "none of which is going on",
            };
            let items = numbers(&items.iter().map(|idle| idle.item).collect::<Vec<_>>());
            let waited = duration(now.saturating_sub(*since));
            (
                of,
                format!("waits{at} for {items}, {none} ({}), for {waited}", why.join(", ")),
            )
        }
        Line::PauseOver {
            of,
            since,
            items,
            now: is,
        } => {
            let has = if items.len() == 1 {
                "which has"
            } else {
                "each of which has"
            };
            (
                of,
                format!(
                    "its pause waited for {}, {has} merged or been cancelled, {} ago: it is paused still, and only \
                     `wf-agents resume {}` lets it on{}",
                    numbers(items),
                    duration(now.saturating_sub(*since)),
                    of.work,
                    pause_reason(is, Fit::Excerpt(of.work))
                ),
            )
        }
        Line::Talk { of, since, messages } => (
            of,
            format!(
                "the owner said {} in its talk that the architect has not answered, the oldest {} ago: `wf-agents talk {}` \
                 reads it",
                match messages {
                    1 => "1 message".to_string(),
                    n => format!("{n} messages"),
                },
                duration(now.saturating_sub(*since)),
                of.item
            ),
        ),
        Line::Unremarked { of, questions, .. } => {
            let each: Vec<String> = (questions.iter())
                .map(|Unremarked { name, version, since }| {
                    format!("version {version} of {name} ({})", duration(now.saturating_sub(*since)))
                })
                .collect();
            let (them, they) = if questions.len() == 1 {
                ("a question", "it")
            } else {
                ("questions", "them")
            };
            (
                of,
                format!(
                    "has {them} the architect has written no remark on: {}: `wf-agents show {} questions` gives {they}",
                    each.join(", "),
                    of.work
                ),
            )
        }
        Line::Ended { of, since, now: is } => (
            of,
            format!(
                "{}, {} ago",
                self::now(is, Fit::Excerpt(of.work)),
                duration(now.saturating_sub(*since))
            ),
        ),
    };
    let (item, work) = (item_number(of.item), work_number(of.work));
    format!(
        "Item {item} \"{}\", work {work}: {}",
        cut_title(&of.title),
        sentence(&said)
    )
}

/// How many of the tests and checks that are red on main a line of `wait` names.
const RED_NAMED: usize = 5;

/// That the main branch of a project fails these tests and checks on its head, and which works wait for it to pass, and
/// that these nightly workflows failed on it, which no work waits for; since when it has been red, as the earliest of
/// them.
fn main_red(
    project: &str,
    (tests, checks, works, nightly): (&[RedTest], &[RedCheck], &[Of], &[NightlyRed]),
    red_for: String,
) -> String {
    let mut said = String::new();
    if !tests.is_empty() || !checks.is_empty() || nightly.is_empty() {
        // The tests, then the checks, each by its name.
        let red: Vec<&str> = (tests.iter().map(|test| test.name.as_str()))
            .chain(checks.iter().map(|check| check.name.as_str()))
            .collect();
        let named: Vec<String> = (red.iter().take(RED_NAMED)).map(|name| format!("`{name}`")).collect();
        let more = match red.len().saturating_sub(RED_NAMED) {
            0 => String::new(),
            left => format!(" and {left} more"),
        };
        let mut heads: Vec<&str> = (tests.iter().map(|test| test.head.as_str()))
            .chain(checks.iter().map(|check| check.head.as_str()))
            .collect();
        heads.sort_unstable();
        heads.dedup();
        let heads: Vec<String> = heads.iter().map(|head| head.chars().take(12).collect()).collect();
        let waiting = if works.is_empty() {
            "No work waits for it.".to_string()
        } else {
            let waiting: Vec<String> = (works.iter())
                .map(|of| {
                    let (work, item) = (work_number(of.work), item_number(of.item));
                    format!("{work} for item {item}")
                })
                .collect();
            format!("Waiting for it to pass: {}.", waiting.join(", "))
        };
        said = format!(
            "The main branch of {project} is red: {}{more} fail{} on its head {}, for {red_for}. {waiting}",
            named.join(", "),
            if red.len() == 1 { "s" } else { "" },
            heads.join(", ")
        );
    }
    if !nightly.is_empty() {
        let each: Vec<String> = nightly.iter().map(nightly_red).collect();
        said = if said.is_empty() {
            format!(
                "The main branch of {project} is red, for {red_for}: {}. No work waits for it.",
                each.join("; ")
            )
        } else {
            format!("{said} Also, {}.", each.join("; "))
        };
        said.push_str(" The System view says more.");
    }
    said
}

/// That a nightly workflow failed on main, on which commit and where a person sees the run, which jobs failed, and
/// which tests, as the run's results say, or why they could not be read: a job and a test are named by the first few
/// and counted, and what a failed step printed is left to the System view.
fn nightly_red(red: &NightlyRed) -> String {
    let commit: String = red.commit.chars().take(12).collect();
    let mut said = format!(
        "the nightly workflow {} failed on commit {commit} ({})",
        red.workflow, red.url
    );
    match &red.jobs_unread {
        Some(why) => said.push_str(&format!("; its jobs could not be read: {why}")),
        None if !red.jobs.is_empty() => {
            let names: Vec<&str> = red.jobs.iter().map(|job| job.name.as_str()).collect();
            said.push_str(&format!("; failed jobs: {}", counted(&names, 0)));
        }
        None => {}
    }
    match &red.tests_unread {
        Some(why) => said.push_str(&format!("; the results of its tests could not be read: {why}")),
        None => {
            if !red.failed.is_empty() || red.more > 0 {
                let names: Vec<&str> = red.failed.iter().map(|test| test.name.as_str()).collect();
                said.push_str(&format!("; failed tests: {}", counted(&names, red.more)));
            }
            if !red.unbuilt.is_empty() {
                let units: Vec<&str> = red.unbuilt.iter().map(|unit| unit.unit.as_str()).collect();
                said.push_str(&format!("; units not built: {}", counted(&units, 0)));
            }
        }
    }
    said
}

/// The first few of these names, each in backquotes, and how many more there are: those the list leaves out, and the
/// ones it holds beyond what a line of `wait` names.
fn counted(names: &[&str], left_out: u64) -> String {
    let shown: Vec<String> = names.iter().take(RED_NAMED).map(|name| format!("`{name}`")).collect();
    match (names.len().saturating_sub(RED_NAMED) as u64).saturating_add(left_out) {
        0 => shown.join(", "),
        more => format!("{} and {more} more", shown.join(", ")),
    }
}

/// That a nightly workflow of a project has not run on main as it usually does, or that GitHub refused the engine's read
/// of it, since when, and why.
fn nightly_unknown(project: &str, workflow: &str, reason: &NightlyReason, since: u64, now: u64) -> String {
    let held = duration(now.saturating_sub(since));
    match reason {
        NightlyReason::NotRun { why, last } => {
            let last = match last {
                Some(last) => format!("; its latest run began {} ago", duration(now.saturating_sub(*last))),
                None => String::new(),
            };
            format!(
                "The nightly workflow {workflow} of {project} has not run on main as it usually does, for {held}: \
                 {why}{last}."
            )
        }
        NightlyReason::Unreadable { why, .. } => format!(
            "GitHub refused the engine's read of the nightly workflow {workflow} of {project}, which waiting does not \
             mend, for {held}: {why}."
        ),
        NightlyReason::CadenceUnknown => format!(
            "The nightly workflow {workflow} of {project} has run once, so how often it runs is not known, for {held}."
        ),
    }
}

/// A title, cut to what a line of `wait` or `observations` carries.
fn cut_title(title: &str) -> String {
    if title.chars().count() > TITLE {
        format!("{}…", title.chars().take(TITLE - 1).collect::<String>())
    } else {
        title.to_string()
    }
}

/// The observations shown, from the number given down, the newest first, each as a line saying when it was kept and
/// where it came from, a line of what it is of, its title, tags and the item that took it in where there is anything to
/// say, then its whole text indented; and how many more there are, with the command that gives them. An observation an
/// item that is not cancelled took in is left out unless `all`.
fn observations_said(page: &ObservationsPage, showing: &Showing, from: Option<u64>, limit: usize) -> String {
    if page.observations.is_empty() {
        return "There are no observations.".to_string();
    }
    let shown: Vec<&Observation> = (page.observations.iter())
        .filter(|o| showing.all || !o.handled)
        .filter(|o| showing.tag.as_ref().is_none_or(|tag| o.tags.contains(tag)))
        .filter(|o| {
            showing
                .project
                .as_ref()
                .is_none_or(|project| o.project.as_ref() == Some(project))
        })
        .collect();
    if shown.is_empty() {
        return "No observation is shown: those taken in by an item are left out unless --all is given.".to_string();
    }
    let down: Vec<&Observation> = (shown.into_iter())
        .filter(|o| from.is_none_or(|from| o.number <= from))
        .collect();
    if down.is_empty() {
        // default: this is said only where a `from` was given, as with none every observation is kept.
        return format!("No observation is numbered O{} or lower.", from.unwrap_or_default());
    }
    let mut lines = Vec::new();
    for o in down.iter().take(limit) {
        let came = match &o.round {
            Some(r) => format!(
                "item {item} \"{}\", {}, cell {}, run {}, round {}",
                cut_title(&r.item_title),
                work_number(r.work),
                r.cell,
                r.run,
                r.round,
                item = item_number(r.item),
            ),
            // default: an observation reported by no project is said as `no project`, in words.
            None => format!("reported by {}", o.reported_by.as_deref().unwrap_or("no project")),
        };
        lines.push(format!("O{}, kept {}: {came}", o.number, utc(o.kept)));
        let mut facts = Vec::new();
        if o.round.is_none() {
            // default: an observation of no project is said as `no project`, in words.
            facts.push(format!("of {}", o.project.as_deref().unwrap_or("no project")));
        }
        if let Some(title) = &o.title {
            facts.push(format!("title \"{}\"", cut_title(title)));
        }
        if !o.tags.is_empty() {
            facts.push(format!("tags {}", o.tags.join(", ")));
        }
        if let Some(item) = o.taken_in_by {
            let cancelled = if o.handled { "" } else { ", which is cancelled" };
            facts.push(format!("taken in by {}{cancelled}", item_number(item)));
        }
        if !facts.is_empty() {
            lines.push(format!("  {}", facts.join("; ")));
        }
        lines.extend(o.text.trim().lines().map(|line| format!("  {line}")));
    }
    if let Some(next) = down.get(limit) {
        let mut more = format!("wf-agents observations --from {}", next.number);
        if let Some(tag) = &showing.tag {
            more.push_str(&format!(" --tag {tag}"));
        }
        if let Some(project) = &showing.project {
            more.push_str(&format!(" --project {project}"));
        }
        if showing.all {
            more.push_str(" --all");
        }
        lines.push(format!("And {} more, older: {more}", down.len() - limit));
    }
    lines.join("\n")
}

/// The first line of a text, cut to a paragraph's length.
fn first_line(text: &str) -> String {
    // default: an empty text has no first line, and the empty line is what it says.
    let line = text.trim().lines().next().unwrap_or_default();
    if line.chars().count() > PARAGRAPH {
        format!("{}…", line.chars().take(PARAGRAPH).collect::<String>())
    } else {
        line.to_string()
    }
}

/// How much of each free text a clause holds, the words of an agent, a person or the engine's own reasons that have no
/// bound of their own: where a line must stay short, only the first line of it, cut to a paragraph's length, with where
/// more is; where one work is shown, up to [`SHOWN_TEXT`] characters of it, with where the whole is; and the whole of it
/// only where it is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fit {
    /// Every text whole, as `wf-agents show <work> --whole` says it.
    Whole,
    /// Each text as [`excerpt`] gives it, for the work of this number.
    Excerpt(u64),
    /// Each text as [`within`] gives it, for the work of this number.
    Within(u64),
}

impl Fit {
    /// The text as this fit gives it.
    fn text(self, text: &str) -> String {
        match self {
            Fit::Whole => text.trim().to_string(),
            Fit::Excerpt(work) => excerpt(text, work),
            Fit::Within(work) => {
                let (text, left) = within(text, work);
                format!("{text}{left}")
            }
        }
    }

    /// The text in quotes, as one line: whole as the characters of it say, and where some is left out, what says so
    /// after the quotes.
    fn quoted(self, text: &str) -> String {
        match self {
            Fit::Whole => format!("{text:?}"),
            Fit::Excerpt(_) => format!("\"{}\"", self.text(text)),
            Fit::Within(work) => {
                let (text, left) = within(text, work);
                format!("{text:?}{left}")
            }
        }
    }
}

/// The first line of a text, cut to a paragraph's length; where anything of the text was left out, after it that it was
/// and where more is, which is `wf-agents show` of the work.
fn excerpt(text: &str, work: u64) -> String {
    let line = first_line(text);
    if line == text.trim() {
        line
    } else {
        format!("{line} (cut; more in `wf-agents show {work}`)")
    }
}

/// The first [`SHOWN_TEXT`] characters of a text, and where some are left out, after them how many of how many were
/// given and the command that gives the whole.
fn within(text: &str, work: u64) -> (String, String) {
    let text = text.trim();
    let length = text.chars().count();
    if length <= SHOWN_TEXT {
        return (text.to_string(), String::new());
    }
    let left = format!(" (cut: {SHOWN_TEXT} of {length} characters; the whole: `wf-agents show {work} --whole`)");
    (text.chars().take(SHOWN_TEXT).collect(), left)
}

/// Why an item waited for is not going on, after its number.
fn stuck(why: Stuck) -> &'static str {
    match why {
        Stuck::Paused => "paused",
        Stuck::ForAPerson => "waiting for the owner",
        Stuck::Stalled => "stalled",
        Stuck::Idle => "waiting in turn for items none of which is going on",
        Stuck::Fault => "unable to go on",
    }
}

/// A duration in its two largest units, as the owner's page writes one: 2d 03h, 2h 05m, 3m 07s, 41s.
fn duration(ms: u64) -> String {
    let s = ms / 1000;
    let (d, h, m, sec) = (s / 86_400, s % 86_400 / 3_600, s % 3_600 / 60, s % 60);
    if d > 0 {
        format!("{d}d {h:02}h")
    } else if h > 0 {
        format!("{h}h {m:02}m")
    } else if m > 0 {
        format!("{m}m {sec:02}s")
    } else {
        format!("{sec}s")
    }
}

/// The time now, in milliseconds since the start of 1970, to say how long ago what is given happened. A clock set before
/// 1970, or past what a count of milliseconds holds, stops the command saying so: every "ago" of a report is worked out
/// from it, and one worked out from time 0 would be wrong without a word.
fn clock() -> u64 {
    millis(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH))
}

/// The milliseconds of a time since the start of 1970, as [`clock`] reads them; the command stops where there is no such
/// time.
fn millis(since: Result<std::time::Duration, std::time::SystemTimeError>) -> u64 {
    let since = since.expect("the system clock is set before 1970, so no report of how long ago is made");
    u64::try_from(since.as_millis()).expect("the system clock is past what a count of milliseconds holds")
}

/// Why the run's last round failed, where it did: nothing came back of it.
fn failure(run: &Run) -> Option<&str> {
    match &run.rounds.last()?.back {
        Some(Back::Failed { why, .. }) => Some(why),
        _ => None,
    }
}

fn run_or_none(run: Option<u64>) -> String {
    // default: a missing run is said as "none" in words.
    run.map_or_else(|| "none".to_string(), |run| run.to_string())
}

/// What the work does now, as a clause.
fn now(now: &Now, fit: Fit) -> String {
    match now {
        Now::Fault { words } => format!(
            "it cannot go on, for its records are not those of a work: {}",
            fit.text(words)
        ),
        Now::Broken { words } => format!("its state cannot be worked out: {}", fit.text(words)),
        Now::Merged { .. } => "merged".to_string(),
        Now::Cancelled { .. } => "cancelled".to_string(),
        Now::Round {
            cell,
            run,
            round,
            queued_for: Some(runner),
            ..
        } => format!("a round of {cell} is under way, queued for {runner}, round {round} of run {run}"),
        Now::Round { cell, run, round, .. } => format!("a round of {cell} is under way, round {round} of run {run}"),
        Now::Paused {
            at,
            by: Pauser::Owner,
            ran,
            why,
            waits_for,
            open,
        } => format!(
            "{}{}",
            not_started(*ran),
            owner_paused(at, why.as_deref(), waits_for, open, fit)
        ),
        Now::Paused {
            at,
            by: Pauser::Engine,
            ran,
            why: Some(why),
            ..
        } => format!(
            "{}paused at {at} by the engine. {}",
            not_started(*ran),
            sentence(&fit.text(why))
        ),
        Now::Paused {
            at,
            by: Pauser::Engine,
            ran,
            why: None,
            ..
        } => format!(
            "{}paused at {at} by the engine, which gave no reason",
            not_started(*ran)
        ),
        Now::Waits { at, on } => {
            let on: Vec<String> = on.iter().map(|on| waited(on, fit)).collect();
            format!("waits at {at} for {}", on.join("; and for "))
        }
        Now::Next { cell } => format!("about to go on at {cell}"),
        Now::Stalled { at, why, .. } => format!("stalled at {at}. {}", fit.text(why)),
    }
}

/// What begins the words of a pause of a work that has begun no round: that it has not started, as the page says it.
fn not_started(ran: bool) -> &'static str {
    if ran { "" } else { "not started, " }
}

/// The reason a pause was made for, where it gave one, as the end of a line that says the pause: `: ` and the reason,
/// as `fit` gives it.
fn reason_clause(why: Option<&str>, fit: Fit) -> String {
    match why {
        Some(why) if !why.trim().is_empty() => format!(": {}", fit.text(why)),
        _ => String::new(),
    }
}

/// The reason of the owner's pause, as the end of the line of a pause that is over.
fn pause_reason(pause: &Now, fit: Fit) -> String {
    match pause {
        Now::Paused {
            by: Pauser::Owner,
            why: Some(why),
            ..
        } if !why.trim().is_empty() => format!("; its reason{}", reason_clause(Some(why), fit)),
        _ => String::new(),
    }
}

/// The owner's pause, as a clause: where it is, until which items have merged or been cancelled where it waits for
/// items, or that what it waited for is over, and why where the owner said.
fn owner_paused(at: &str, why: Option<&str>, waits_for: &[u64], open: &[u64], fit: Fit) -> String {
    let each = |items: &[u64]| match items {
        [_] => numbers(items),
        _ => format!("each of {}", numbers(items)),
    };
    let waits = match (waits_for.is_empty(), open.is_empty()) {
        (true, _) => String::new(),
        (false, false) => format!(" until {} merges or is cancelled", each(open)),
        (false, true) => format!(
            ", and what it waited for is over: {} merged or was cancelled",
            each(waits_for)
        ),
    };
    format!("paused at {at}{waits}{}", reason_clause(why, fit))
}

/// What a work waits for, as a clause.
fn waited(waited: &Waited, fit: Fit) -> String {
    match waited {
        Waited::Call {
            call,
            who: Some(who),
            what,
            ..
        } => format!("the {} to answer call {call}: {}", person(*who), called(what, fit)),
        Waited::Call {
            call,
            who: None,
            what,
            held: Some(held),
            ..
        } => format!(
            "call {call}, {}, held until {} ({} in a row): {}",
            called(what, fit),
            utc(held.until),
            held.failed,
            obstacle(held.obstacle),
        ),
        Waited::Call {
            call,
            who: None,
            what,
            machine: Some(machine),
            ..
        } => format!(
            "call {call}, {}, waiting since {} for its turn on the machine {}, where one measurement runs at a time, \
             {}",
            called(what, fit),
            utc(machine.since),
            machine.machine,
            match machine.behind {
                Some(work) => format!("behind work {work}", work = work_number(work)),
                None => "behind a run there the engine's turns do not hold".to_string(),
            },
        ),
        Waited::Call {
            call,
            who: None,
            what,
            at,
            queued_for,
            ..
        } => match (at, queued_for) {
            (Some(at), Some(runner)) => format!("call {call}, {}, queued for {runner} at {at}", called(what, fit)),
            (Some(at), None) => format!("call {call}, {}, running at {at}", called(what, fit)),
            (None, _) => format!("call {call}, {}", called(what, fit)),
        },
        Waited::Precondition { words, by, .. } => {
            let by: Vec<String> = by.iter().map(maker).collect();
            format!("{}: {}", by.join(" or "), fit.text(words))
        }
        Waited::Limit { runs, by } => {
            let times = if *runs == 1 {
                "once".to_string()
            } else {
                format!("{runs} times in a row")
            };
            format!("the owner to let it go on, {by} having sent it back {times}")
        }
        Waited::Calls { runs } => format!(
            "the owner to let it go on, its last {runs} runs having each asked for calls and dealt with nothing"
        ),
        Waited::Slot {} => "a free slot".to_string(),
        Waited::Answer { question } => format!("the owner to answer the question {question}"),
        Waited::Turn { holder, .. } => {
            let holder = work_number(*holder);
            format!("the project's turn to check and merge, which work {holder} has")
        }
        Waited::Agents { outage: o } => match o.first {
            Some(first) => {
                let what = if o.service == web::works::Service::Host {
                    "act"
                } else {
                    "round"
                };
                let first = work_number(first);
                format!("{first}'s {what} to come back: it is well again, and that {what} goes first")
            }
            None => format!("the agents' rounds to begin again, as {}", cause(o)),
        },
        Waited::Stopping { since } => format!(
            "the engine to start again, as it was asked to stop {} ago",
            duration(clock().saturating_sub(*since))
        ),
        Waited::Outside { source, cell, why } => {
            format!("the outside ({source}), before {cell} runs again: {}", fit.text(why))
        }
        Waited::Items { items } => format!("the items it depends on to merge: {}", numbers(items)),
        Waited::New { block, by } => {
            let by: Vec<String> = by.iter().map(maker).collect();
            format!("{}: a new version of {block}", by.join(" or "))
        }
    }
}

/// Items by their numbers, each as an item's number is written: #5, #5 and #7, #5, #6 and #7.
fn numbers(items: &[u64]) -> String {
    let items: Vec<String> = items.iter().map(|item| item_number(*item)).collect();
    match items.as_slice() {
        [] => "none".to_string(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// What a wait every work shares has as its cause, as the latest check of the outside found it or else as the round
/// that met it did, as a clause.
fn cause(outage: &Outage) -> &'static str {
    let failure = match &outage.checked {
        Some(Checked {
            found: Found::Down { failure, .. },
            ..
        }) if outage.holds => Some(*failure),
        _ => None,
    };
    // default: a failure the check did not find leaves the round's own failure to be said.
    match failure.unwrap_or(outage.failure) {
        Failure::UsageLimit => "the account's usage limit was reached",
        Failure::CannotRun => "the agents' command line cannot run",
        Failure::Offline => "the network cannot be reached",
        Failure::Unavailable => "the agents' service is down, overloaded or not answering",
        _ if failure.is_some() => "the engine's check of the outside failed",
        _ => "a round failed for a cause every work shares",
    }
}

/// A wait every work shares, in sentences: what is down and since when; what the engine does next, moving to another
/// account included where the owner lets it; what the latest check of the outside found, where it found it down; and the
/// round that met it, with what it said.
fn outage(outage: &Outage) -> String {
    let what = capital(cause(outage));
    let until = match (outage.until, outage.first) {
        (Until::Checked { at }, _) => format!(
            "The engine checks the outside itself at {}, touching no work's session, and one round goes first once it \
             is well.",
            utc(at)
        ),
        (Until::Well { at }, Some(first)) => format!(
            "The engine's check at {} found it well: {first}'s round goes first, and every work goes on once it comes \
             back.",
            utc(at),
            first = work_number(first)
        ),
        (Until::Well { at }, None) => format!(
            "The engine's check at {} found it well, and one round goes first.",
            utc(at)
        ),
        (Until::Looked { .. }, Some(first)) => {
            let first = work_number(first);
            format!("A look reached the host: {first}'s act goes first, and every act goes on once it comes back.")
        }
        (Until::Looked { at }, None) => format!(
            "The host is looked at from {} every half minute, and one act goes first once it is reached.",
            utc(at)
        ),
    };
    // Where the owner lets the engine move at a usage limit and another account may yet be moved to, the wait ends
    // by that as well as by the limit's reset.
    let moves = if outage.may_move && outage.holds {
        " The engine also checks the other accounts and moves every work to the first one it finds well."
    } else {
        ""
    };
    let checked = match &outage.checked {
        Some(
            checked @ Checked {
                found: Found::Down { why, .. },
                ..
            },
        ) if outage.holds => format!(
            " The check at {}, the {} in the wait, found it down. {}",
            utc(checked.at),
            ordinal(checked.taken),
            sentence(why)
        ),
        _ => String::new(),
    };
    format!(
        "{what} since {}. {until}{moves}{checked} Round {} of run {} of {} met it. {}",
        utc(outage.since),
        outage.round,
        outage.run,
        work_number(outage.work),
        sentence(&outage.why)
    )
}

/// The wait every work shares, as one line, for `list` and `wait` alike. While it holds rounds, it says that none begins
/// (for how long, where that is known), what is down and what the owner does about it (`mend`, where there is one).
/// Once the engine's check found the outside well and it holds nothing, it says in the past what was down and that it
/// was found well, and gives nothing to mend.
fn shared_wait(o: &Outage, held: Option<&str>, mend: Option<&str>) -> String {
    if !o.holds {
        return outage_over(o);
    }
    // default: a wait not held for a time leaves the clause out.
    let held = held.map_or_else(String::new, |held| format!(", for {held}"));
    // default: a wait with nothing said to mend it leaves the clause out.
    let mend = mend.map_or_else(String::new, |mend| format!(" {}", sentence(mend)));
    format!("No agent's round of any work begins{held}. {}{mend}", outage(o))
}

/// A wait every work shares that holds nothing any more, in the past: what was down, since when, that the engine's
/// check found it well where it did, and the round that met it, with what it said.
fn outage_over(outage: &Outage) -> String {
    let what = capital(match outage.failure {
        Failure::UsageLimit => "the account's usage limit was reached",
        Failure::CannotRun => "the agents' command line could not run",
        Failure::Offline => "the network could not be reached",
        Failure::Unavailable => "the agents' service was down, overloaded or not answering",
        _ => "a round failed for a cause every work shares",
    });
    let well = match outage.until {
        Until::Well { at } => format!(" The engine's check at {} found it well.", utc(at)),
        Until::Checked { .. } | Until::Looked { .. } => String::new(),
    };
    format!(
        "{what} from {}.{well} Round {} of run {} of {} met it. {}",
        utc(outage.since),
        outage.round,
        outage.run,
        work_number(outage.work),
        sentence(&outage.why)
    )
}

/// A text with its first letter a capital, to begin a sentence.
fn capital(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        // default: an empty text has no first letter, so the empty text is what it gives.
        .map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}

/// A count as a place in order: 1st, 2nd, 3rd, 4th, 11th, 21st.
fn ordinal(n: u32) -> String {
    let end = match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{end}")
}

/// A time in milliseconds since the start of 1970, as the owner reads it: its day and minute in UTC.
fn utc(ms: u64) -> String {
    let secs = (ms / 1000) as i64;
    let (days, rest) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // The civil date of a day count from 1970-01-01, as Howard Hinnant's days_from_civil inverts it.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02} UTC", rest / 3600, rest % 3600 / 60)
}

/// What kept the host from carrying a call out for now, as a clause.
fn obstacle(obstacle: web::works::Obstacle) -> &'static str {
    match obstacle {
        web::works::Obstacle::Limit => "GitHub's limit on its requests",
        web::works::Obstacle::Fault => "GitHub failed",
        web::works::Obstacle::NoRunner => "no machine took the run",
        web::works::Obstacle::Network => "the network failed",
    }
}

/// What a call is, as a clause.
fn called(call: &Call, fit: Fit) -> String {
    match call {
        Call::Tool { name, input } => match fit {
            Fit::Excerpt(work) => format!("the tool {name} (its input is in `wf-agents show {work}`)"),
            Fit::Whole | Fit::Within(_) => format!("the tool {name} on {}", fit.quoted(input)),
        },
        Call::Question { question, .. } => fit.quoted(question),
        Call::AtLimit {
            limit: Limit::Returns { sent_back },
        } => format!("its run reached its limit, {sent_back} returns having been sent back"),
        Call::AtLimit {
            limit: Limit::Calls { made },
        } => format!("its run reached its limit, {made} calls having been made"),
        Call::Wait {
            until,
            failed,
            obstacle: None,
        } => format!(
            "the engine's wait until {}, before the round that failed in passing ({failed} in a row) is tried again",
            utc(*until)
        ),
        Call::Wait {
            until,
            failed,
            obstacle: Some(why),
        } => format!(
            "the engine's wait until {}, before the round the host kept from running is tried again: {} ({failed} in a row)",
            utc(*until),
            obstacle(*why)
        ),
    }
}

/// Who can make a precondition hold, as a noun.
fn maker(maker: &Maker) -> String {
    match maker {
        Maker::Owner => "the owner".to_string(),
        Maker::Outside { source } => format!("the outside ({source})"),
        Maker::Cell { cell } => format!("cell {cell}"),
    }
}

fn person(person: Person) -> &'static str {
    match person {
        Person::Owner => "owner",
    }
}

fn writer(writer: &Writer) -> String {
    match writer {
        Writer::Owner => "the owner".to_string(),
        Writer::Outside => "the outside".to_string(),
        Writer::Run { run, cell } => format!("{cell} in run {run}"),
    }
}

/// What of the run went past the lines of its history, a line each: a round whose cost or time did, one under way
/// that has taken longer so far than its line, and a call of a tool whose time did, or whose result's size did, or that
/// has waited longer for its result.
fn past_of(run: &Run) -> Vec<String> {
    let mut lines = Vec::new();
    for round in &run.rounds {
        let mut said = Vec::new();
        if let Some(cost) = round.judged.cost.filter(|cost| cost.past) {
            said.push(cost_past(&cost));
        }
        if let Some(time) = round.judged.time.filter(|time| time.past) {
            let took = match round.ended {
                Some(_) => "took",
                None => "has been under way for",
            };
            said.push(time_past(took, &time));
        }
        if !said.is_empty() {
            lines.push(format!("    round {} {}", round.number, said.join("; ")));
        }
    }
    for call in &run.calls {
        let Call::Tool { name, .. } = &call.what else {
            continue;
        };
        let said = call_past(call.done.is_some(), call.time, call.size);
        if !said.is_empty() {
            lines.push(format!("    call {} of the tool {name} {}", call.call, said.join("; ")));
        }
    }
    lines
}

/// What of a call of a tool went past its line, a clause each: its time, as it took, or has waited for its result so
/// far, and the size of its result.
fn call_past(done: bool, time: Option<Against>, size: Option<Against>) -> Vec<String> {
    let mut said = Vec::new();
    if let Some(time) = time.filter(|time| time.past) {
        let took = if done { "took" } else { "has waited for its result for" };
        said.push(time_past(took, &time));
    }
    if let Some(size) = size.filter(|size| size.past) {
        said.push(size_past(&size));
    }
    said
}

/// The size of a result past its line, as a clause.
fn size_past(size: &Against) -> String {
    format!(
        "returned {} bytes, past the line of {} bytes that {}",
        size.value,
        size.line.value,
        given_by(&size.line)
    )
}

/// A cost past its line, as a clause.
fn cost_past(cost: &Against) -> String {
    format!(
        "cost {}, past the line of {} that {}",
        dollars(cost.value),
        dollars(cost.line.value),
        given_by(&cost.line)
    )
}

/// A time past its line, as a clause, after what it did: took, or has been under way for.
fn time_past(took: &str, time: &Against) -> String {
    format!(
        "{took} {}, past the line of {} that {}",
        duration(time.value),
        duration(time.line.value),
        given_by(&time.line)
    )
}

/// What gave a line, as the end of a sentence.
fn given_by(line: &web::works::Line) -> String {
    let of = match line.scope {
        web::works::Scope::Cell => "rounds of its cell",
        web::works::Scope::Flow => "agents' rounds of its flow",
        web::works::Scope::Tool => "calls of its tool",
        web::works::Scope::Works => "other works of its flow",
        web::works::Scope::Line => "rounds of its line",
    };
    format!("{} {of} give", line.samples)
}

/// A measure of a round under way, in words: what it is, and whether it is past the line it is judged by, with what
/// gives the line, where it has one.
fn figure_said(what: &str, figure: &Figure, unit: impl Fn(u64) -> String) -> String {
    match &figure.line {
        Some(line) => format!(
            "{what} {}, {} the line of {} that {}",
            unit(figure.value),
            if figure.past { "past" } else { "within" },
            unit(line.value),
            given_by(line)
        ),
        None => format!("{what} {}, no line yet", unit(figure.value)),
    }
}

/// Millionths of a dollar, in dollars and cents.
fn dollars(micros: u64) -> String {
    format!("${:.2}", micros as f64 / 1_000_000.0)
}

/// What the works waited for over the span, in at most ten lines whatever there is: for each cause how many stops ended
/// and how long they took, with the median and the longest; how long the calls and rounds that waited for CI took and
/// how long its jobs waited for a runner; how many works held a slot and ran; and what is not known, among it that the
/// waits before a work's first round are in none of the counts, which the first line says. Nothing is judged:
/// the lines of each history are the judgments' to say.
fn waited_said(waited: &WaitedFor) -> Vec<String> {
    if waited.by.is_empty() {
        return Vec::new();
    }
    let many = |n: usize, one: &str| format!("{n} {one}{}", if n == 1 { "" } else { "s" });
    let ends = |stopped: &web::system::Stopped| match (stopped.median_ms, stopped.longest_ms) {
        (Some(median), Some(longest)) => format!("median {}, longest {}", duration(median), duration(longest)),
        _ => "none ended".to_string(),
    };
    let mut lines = vec![
        "Waited (stops that ended, the time they took, and the median and longest of them; waits before a work's \
         first round are in none of these):"
            .to_string(),
    ];
    for by in &waited.by {
        let cause = match by.reason {
            WaitReason::Owner => "the owner",
            WaitReason::Items => "the items its item depends on",
            WaitReason::Slot => "a slot",
            WaitReason::Turn => "the turn to check and merge",
            WaitReason::Paused => "a pause",
        };
        lines.push(format!(
            "  for {cause}: {}, {} in all; {}",
            many(by.stopped.stops, "stop"),
            duration(by.stopped.total_ms),
            ends(&by.stopped)
        ));
    }
    let ci = &waited.ci;
    let queued = match (ci.queued_median_ms, ci.queued_longest_ms) {
        (Some(median), Some(longest)) => format!(
            "; {} said how long {} waited for a runner, median {}, longest {}",
            many(ci.jobs, "job"),
            if ci.jobs == 1 { "it" } else { "they" },
            duration(median),
            duration(longest)
        ),
        _ => "; no job said how long it waited for a runner".to_string(),
    };
    lines.push(format!(
        "  for CI (a call or a round that waited for a run): {}, {} in all; {}{queued}",
        many(ci.waited.stops, "wait"),
        duration(ci.waited.total_ms),
        ends(&ci.waited)
    ));
    let slots = &waited.occupancy;
    let of = match (slots.slots, slots.recorded) {
        (Some(most), true) => format!(", of {most} slots"),
        (Some(most), false) => format!(", of {most} slots (the slots were kept only from part of the span)"),
        (None, _) => ", the slots not having been kept".to_string(),
    };
    let thousandths = |n: u64| format!("{}.{:01}", n / 1000, n % 1000 / 100);
    lines.push(format!(
        "  slots: on average {} works held one, at most {}{of}; on average {} ran, at most {}",
        thousandths(slots.taking_avg),
        slots.taking_peak,
        thousandths(slots.running_avg),
        slots.running_peak
    ));
    if waited.unseparated.total_ms > 0 {
        lines.push(format!(
            "  {} in all, of works that ended before a wait for a slot was told apart, is in none of the causes above",
            duration(waited.unseparated.total_ms)
        ));
    }
    if waited.uncounted > 0 {
        lines.push(format!(
            "  works not counted, their flow's version not having been kept: {}",
            waited.uncounted
        ));
    }
    lines
}

/// What the system says of the main branch of each project it reads the commits of: how many commits did not come in
/// through the flow and how many merges it records that main does not hold, from when it counts, each listed, at most
/// `limit` of each, the latest first; or why it cannot say. `more` says how many are left out and how to see them.
fn outside_said(system: &System, limit: usize, more: &dyn Fn(usize) -> String) -> Vec<String> {
    let mut lines = Vec::new();
    for main in &system.outside_main {
        let project = &main.project;
        match &main.cannot {
            Some(Cannot::Unread { since, why }) => {
                lines.push(format!(
                    "The commits of the main branch of {project} could not be read since {}: {why}",
                    utc(*since)
                ));
                continue;
            }
            Some(Cannot::Without) => {
                lines.push(format!(
                    "{project} has no pull requests: the engine cannot say which commits of its main came in through the flow."
                ));
                continue;
            }
            None => {}
        }
        // default: a project with no work has no time to count from, and is said so in words, not given a time.
        let from = main.since.map_or_else(|| "no time".to_string(), utc);
        lines.push(format!(
            "The main branch of {project}, counted from {from}: {} commits did not come in through the flow, and {} merges \
             are recorded that main does not hold.",
            main.commits.len(),
            main.unreachable.len()
        ));
        for untold in main.untold.iter().take(limit) {
            lines.push(format!(
                "  {} of {} merged {} with no pull request kept: no commit of main is counted before it.",
                work_number(untold.work),
                item_number(untold.item),
                utc(untold.at)
            ));
        }
        if main.untold.len() > limit {
            lines.push(more(main.untold.len() - limit));
        }
        for commit in main.commits.iter().take(limit) {
            let pulls = match commit.pulls.as_slice() {
                [] => "no pull request".to_string(),
                [one] => format!("pull request {one}"),
                many => format!(
                    "pull requests {}",
                    many.iter().map(u64::to_string).collect::<Vec<_>>().join(", ")
                ),
            };
            lines.push(format!(
                "  {} {} {}: {} ({pulls})",
                &commit.sha[..commit.sha.len().min(9)],
                utc(commit.time),
                commit.author,
                commit.subject
            ));
        }
        if main.commits.len() > limit {
            lines.push(more(main.commits.len() - limit));
        }
        for merge in main.unreachable.iter().take(limit) {
            let how = match merge.by {
                By::Engine => "merged by the engine",
                By::Outside => "ended as merged outside the engine",
            };
            // default: a merge the engine made has no word of whoever recorded it, and one ended outside the engine may
            // have none: the line then says nothing more, as there is nothing more to say.
            let why = merge.why.as_deref().map_or_else(String::new, |why| format!(" ({why})"));
            lines.push(format!(
                "  {} of {}, {how} {}: pull request {} is the pull request of no commit of main{why}",
                work_number(merge.work),
                item_number(merge.item),
                utc(merge.at),
                merge.pull
            ));
        }
        if main.unreachable.len() > limit {
            lines.push(more(main.unreachable.len() - limit));
        }
    }
    lines
}

/// How the system ran over the last `days`: what its rounds took, what ended past the lines of its history, the latest
/// first, and what is under way against its own, the oldest first, each agent's round with what its calls have come to
/// so far as `going` says it, at most `limit` of each, with how many more there are and how to see them.
fn system_said(system: &System, going: &[Going], days: u64, limit: usize) -> String {
    let mut lines = vec![format!(
        "Over the last {days} {}: {}.",
        if days == 1 { "day" } else { "days" },
        spent(&system.spent)
    )];
    let more = |left: usize| {
        format!(
            "  And {left} more: wf-agents system --days {days} --limit {}",
            limit + left
        )
    };
    lines.extend(waited_said(&system.waited));
    if system.past.is_empty() {
        lines.push("Nothing ended past the lines of its history.".to_string());
    } else {
        lines.push("Past the lines of their history, the latest first:".to_string());
    }
    for past in system.past.iter().take(limit) {
        lines.push(match past {
            Past::Round {
                work,
                item,
                cell,
                run,
                round,
                ended,
                judged,
            } => {
                let mut said = Vec::new();
                if let Some(cost) = judged.cost.filter(|cost| cost.past) {
                    said.push(cost_past(&cost));
                }
                if let Some(time) = judged.time.filter(|time| time.past) {
                    said.push(time_past("took", &time));
                }
                format!(
                    "  {work} of {item}, round {round} of run {run} of {cell}, ended {}: {}",
                    utc(*ended),
                    said.join("; "),
                    work = work_number(*work),
                    item = item_number(*item)
                )
            }
            Past::Call {
                work,
                item,
                cell,
                run,
                call,
                tool,
                done,
                time,
                size,
            } => format!(
                "  {work} of {item}, call {call} of the tool {tool} by run {run} of {cell}, done {}: {}",
                utc(*done),
                call_past(true, *time, *size).join("; "),
                work = work_number(*work),
                item = item_number(*item)
            ),
        });
    }
    if system.past.len() > limit {
        lines.push(more(system.past.len() - limit));
    }
    if let Some(stop) = &system.stopping {
        let how = if stop.at_once {
            "at once"
        } else {
            "once what is under way has ended"
        };
        let ends = match stop.rest {
            Rest::Expected { ms } => format!("expected to end in about {}", duration(ms)),
            Rest::Longer {} => "to end once a round that has taken longer than any before has ended".to_string(),
        };
        lines.push(format!(
            "The engine was asked {} to stop {how}: no round begins, and it is {ends}.",
            utc(stop.since)
        ));
    }
    // A head of main the engine could not read is not a main it found well: it is said, as the page says it.
    for unread in &system.unread_main {
        lines.push(format!(
            "The head of the main branch of {} could not be read since {}: {}",
            unread.project,
            utc(unread.since),
            unread.why
        ));
    }
    lines.extend(outside_said(system, limit, &more));
    if system.under_way.is_empty() {
        lines.push("Nothing is under way.".to_string());
    } else {
        lines.push("Under way, the oldest first:".to_string());
    }
    let so_far = |time: &Option<Against>, since: u64, what: &str| match time {
        Some(time) => format!(
            "{} so far, {} the line of {} that {}",
            duration(time.value),
            if time.past { "past" } else { "within" },
            duration(time.line.value),
            given_by(&time.line)
        ),
        None => format!(
            "{} so far, no line yet, too few {what} having ended",
            duration(system.now.saturating_sub(since))
        ),
    };
    for under_way in system.under_way.iter().take(limit) {
        lines.push(match under_way {
            UnderWay::Round {
                work,
                item,
                cell,
                run,
                round,
                began,
                time,
                rest,
            } => {
                let rest = match rest {
                    Some(Rest::Expected { ms }) => format!("; about {} more", duration(*ms)),
                    Some(Rest::Longer {}) => "; longer than any round of its history".to_string(),
                    None => String::new(),
                };
                // What its calls have come to so far, against the lines the run guard judges it by; nothing before its
                // carrier says any.
                let calls = going
                    .iter()
                    .find(|g| g.work == *work && g.run == *run && g.round == *round)
                    // default: a round that no entry of `going` matches says nothing of its calls.
                    .map_or_else(String::new, |g| {
                        let said = [
                            g.context.map(|context| format!("its context is {context} tokens")),
                            g.added
                                .map(|f| figure_said("its context has grown by", &f, |n| format!("{n} tokens"))),
                            g.per_call
                                .map(|f| figure_said("and by", &f, |n| format!("{n} tokens a call after the first"))),
                            g.cost.map(|f| figure_said("its calls cost", &f, dollars)),
                        ];
                        let said: Vec<String> = said.into_iter().flatten().collect();
                        if said.is_empty() {
                            String::new()
                        } else {
                            format!("; {}", said.join(", "))
                        }
                    });
                format!(
                    "  {work} of {item}, round {round} of run {run} of {cell}, since {}: {}{rest}{calls}",
                    utc(*began),
                    so_far(time, *began, "rounds of its cell"),
                    work = work_number(*work),
                    item = item_number(*item)
                )
            }
            UnderWay::Call {
                work,
                item,
                cell,
                run,
                call,
                tool,
                made,
                time,
            } => format!(
                "  {work} of {item}, call {call} of the tool {tool} by run {run} of {cell}, since {}: {}",
                utc(*made),
                so_far(time, *made, "calls of its tool"),
                work = work_number(*work),
                item = item_number(*item)
            ),
        });
    }
    if system.under_way.len() > limit {
        lines.push(more(system.under_way.len() - limit));
    }
    if !system.left_behind.is_empty() {
        lines.push("Left running by a program as it ended, and stopped, the latest first:".to_string());
    }
    for left in system.left_behind.iter().take(limit) {
        let of = match &left.of {
            LeftOf::Try {
                cell,
                run,
                round,
                attempt,
            } => format!("try {attempt} of round {round} of run {run} of {cell}"),
            LeftOf::Act { cell, run, round } => format!("the check of round {round} of run {run} of {cell}"),
            LeftOf::Call { cell, run, call, tool } => {
                format!("the check of call {call} of the tool {tool} by run {run} of {cell}")
            }
            LeftOf::Ping { line, session } => format!("a keep-warm ping of session {session} of the line {line}"),
            LeftOf::Fork { cell, run, round } => format!("a fork of round {round} of run {run} of {cell}"),
        };
        lines.push(format!(
            "  {} of {}, {of}, ended {}: {} {}",
            work_number(left.work),
            item_number(left.item),
            utc(left.at),
            left.processes,
            if left.processes == 1 { "process" } else { "processes" }
        ));
    }
    if system.left_behind.len() > limit {
        lines.push(more(system.left_behind.len() - limit));
    }
    if !system.short_of_time.is_empty() {
        lines.push(
            "Calls of run_tests the fast check's budget kept tests of from their end, by day, the latest first:"
                .to_string(),
        );
    }
    for day in system.short_of_time.iter().take(limit) {
        lines.push(format!(
            "  {} on the day from {}: {} {}; tests stopped {}, not started {}, refused {}",
            // default: a day of no project is said as `no project`, in words.
            day.project.as_deref().unwrap_or("no project"),
            utc(day.day),
            day.calls,
            if day.calls == 1 { "call" } else { "calls" },
            day.stopped,
            day.not_started,
            day.refused
        ));
    }
    if system.short_of_time.len() > limit {
        lines.push(more(system.short_of_time.len() - limit));
    }
    for tests in &system.tests {
        lines.extend(tests_said(tests, days, limit));
    }
    lines.join("\n")
}

/// A time of a test or a job, in milliseconds or seconds.
fn millis_said(ms: u64) -> String {
    if ms < 1000 {
        format!("{ms} ms")
    } else {
        format!("{:.1} s", ms as f64 / 1000.0)
    }
}

/// What a project's merged checks say of how long its tests and jobs took, each list at most `limit` long, with how
/// many more there are and how to see them.
fn tests_said(tests: &web::system::TestTimes, days: u64, limit: usize) -> Vec<String> {
    // default: a project with no name is said as "a project with no name" in words.
    let project = tests.project.as_deref().unwrap_or("a project with no name");
    let mut lines = vec![format!(
        "Times of the tests and jobs of {project}, from its {} merged checks:",
        tests.checks
    )];
    let more = |left: usize| {
        format!(
            "  And {left} more: wf-agents system --days {days} --limit {}",
            limit + left
        )
    };
    if tests.machines.is_empty() {
        lines.push("  No machine is known of the tests of these merged checks.".to_string());
    }
    for m in tests.machines.iter().take(limit) {
        lines.push(match &m.standing {
            LatestStanding::Judged(l) => format!(
                "  Machine {}: {} merged checks; in the latest, {}'s, the {} tests it shares with the ones before it took {} \
                 against a median of {} in those, {} the line of {}.",
                m.machine,
                m.checks,
                work_number(l.work),
                l.tests,
                millis_said(l.sum),
                millis_said(l.median),
                if l.slower { "past" } else { "under" },
                millis_said(l.line)
            ),
            LatestStanding::TooFew => format!(
                "  Machine {}: {} merged checks, too few to judge how long its tests took.",
                m.machine, m.checks
            ),
            LatestStanding::Unshared => format!(
                "  Machine {}: {} merged checks; its latest has no test that is in every one of the ones before it, so \
                 nothing was compared.",
                m.machine, m.checks
            ),
        });
    }
    if tests.machines.len() > limit {
        lines.push(more(tests.machines.len() - limit));
    }
    lines.push("  The latest merges, the latest last, with what each check took and the tests it added:".to_string());
    let skipped = tests.merges.len().saturating_sub(limit);
    for m in tests.merges.iter().skip(skipped) {
        let jobs: Vec<String> = (m.jobs.iter())
            .map(|j| format!("{} {}", j.name, millis_said(j.millis)))
            .collect();
        lines.push(format!(
            "    {}: jobs {}; the tests {}; {} tests added, {}",
            work_number(m.work),
            if jobs.is_empty() {
                "none read".to_string()
            } else {
                jobs.join(", ")
            },
            millis_said(m.tests_millis),
            m.added,
            millis_said(m.added_millis)
        ));
    }
    if skipped > 0 {
        lines.push(more(skipped));
    }
    lines
}

/// What rounds took, as a clause.
fn spent(spent: &Spent) -> String {
    let rounds = if spent.rounds == 1 {
        "1 round".to_string()
    } else {
        format!("{} rounds", spent.rounds)
    };
    let dollars = spent.usd_micros / 1_000_000;
    let micros = spent.usd_micros % 1_000_000;
    let seconds = spent.working_ms / 1000;
    let tenths = spent.working_ms % 1000 / 100;
    // Where some of it is not known, what is said is a part of it, and said so.
    let unknown = match spent.unpriced {
        0 => String::new(),
        n => format!("; {n} of its rounds, pings and forks cost more than that, by how much is not known"),
    };
    format!("${dollars}.{micros:06} in {rounds}, under way for {seconds}.{tenths} s{unknown}")
}

#[cfg(test)]
mod tests {
    use web::works::{FirstItem, Item, ItemHistory, Summary};

    use super::*;

    // The clock is read as the milliseconds since 1970, and a clock set before 1970 stops the command saying so, where it
    // was read as time 0. Fails where the failed reading is taken as 0.
    #[test]
    fn the_clock_is_read_as_milliseconds_since_1970_and_one_set_before_it_stops_the_command() {
        assert_eq!(millis(Ok(std::time::Duration::from_millis(1_234))), 1_234);
        let before = std::time::UNIX_EPOCH
            .duration_since(std::time::UNIX_EPOCH + std::time::Duration::from_secs(5))
            .expect_err("a time before 1970");
        let stopped = std::panic::catch_unwind(|| millis(Err(before)));
        let said = stopped.expect_err("the command stops");
        let said = said.downcast_ref::<String>().cloned().unwrap_or_default();
        assert!(said.contains("set before 1970"), "{said}");
    }

    // The first line of `list` says the program the engine runs and since when; the answer of an engine that is too old to
    // say it has no such field, is read as one that does not say, and the line says so. Fails where the missing field is
    // not read as none, or the line then names a program or says nothing.
    #[test]
    fn the_program_the_engine_runs_is_said_and_an_engine_that_does_not_say_it_is_said_not_to() {
        let answer = r#"{"slots":3,"taken":1,"going":0,"pausedTogether":{"byOwner":0,"byEngine":0,"since":null},"keepWarm":true}"#;
        let old: Engine = serde_json::from_str(answer).expect("an old engine's answer is read");
        assert_eq!(old.running, None);
        assert_eq!(running(&old), "The engine does not say which program it runs.");
        let new = Engine {
            running: Some(web::works::Running {
                program: "0.1.0 (abc1234)".to_string(),
                since: 1_796_285_743_000,
            }),
            ..old
        };
        assert_eq!(
            running(&new),
            "Runs wf-agents 0.1.0 (abc1234) since 2026-12-03 08:15 UTC."
        );
    }

    // What rounds took is said with the part of it that is not known, never as if what is known were all of it.
    #[test]
    fn a_spend_some_of_whose_cost_is_not_known_says_so() {
        let known = Spent {
            usd_micros: 1_500_000,
            working_ms: 3_200,
            rounds: 2,
            ..Spent::default()
        };
        assert_eq!(spent(&known), "$1.500000 in 2 rounds, under way for 3.2 s");
        let part = Spent { unpriced: 1, ..known };
        assert_eq!(
            spent(&part),
            "$1.500000 in 2 rounds, under way for 3.2 s; 1 of its rounds, pings and forks cost more than that, by how \
             much is not known"
        );
    }

    /// An item of the trial flow, merged where `merged`, depending on these, carrying these tags.
    fn item(number: u64, merged: bool, depends_on: &[u64], tags: &[&str]) -> Item {
        Item {
            number,
            title: format!("item {number}"),
            level: Some("1".to_string()),
            project: Some("script".to_string()),
            added: 0,
            depends_on: depends_on.to_vec(),
            main_dependent: None,
            tags: tags.iter().map(|t| t.to_string()).collect(),
            continues: None,
            history: ItemHistory {
                first: FirstItem {
                    title: format!("item {number}"),
                    level: Some("1".to_string()),
                    depends_on: depends_on.to_vec(),
                    tags: Vec::new(),
                    continues: None,
                },
                changes: Vec::new(),
            },
            work: Summary {
                number,
                item: number,
                flow: "trial".to_string(),
                delivers: false,
                added: 0,
                paused: None,
                paused_by: None,
                batch: None,
                state: if merged { State::Merged } else { State::Halted },
                now: if merged {
                    Now::Merged { time: None }
                } else {
                    Now::Stalled {
                        at: "merge".to_string(),
                        on: Vec::new(),
                        by: Vec::new(),
                        why: "Nothing new runs this last cell, and no cell can write what runs it.".to_string(),
                    }
                },
                cells: Vec::new(),
                spent: Spent::default(),
                pinged: Spent::default(),
                forked: Spent::default(),
                last: None,
                from: None,
                bar: String::new(),
                sent_back: 0,
                waits: Vec::new(),
                ahead: 0,
                level: Some("1".to_string()),
                cell_level: None,
                raise: None,
                held: None,
                pull: None,
                changed: None,
                look_failed: None,
                unread: false,
                followed: false,
                news: Vec::new(),
                seen: 0,
            },
        }
    }

    fn items(items: Vec<Item>) -> Items {
        Items {
            items,
            outage: None,
            waits: Vec::new(),
        }
    }

    /// An observation of the plan's first round of this work, kept at this time.
    fn observation(number: u64, text: &str) -> Observation {
        Observation {
            number,
            text: text.to_string(),
            title: None,
            tags: Vec::new(),
            project: Some("wf-agents".to_string()),
            reported_by: Some("wf-agents".to_string()),
            round: Some(web::observations::Round {
                work: 3,
                item: 2,
                item_title: "Greet the user".to_string(),
                cell: "plan".to_string(),
                run: 4,
                round: 1,
            }),
            engine_work: None,
            kept: 1_800_000_000_000,
            taken_in_by: None,
            handled: false,
        }
    }

    /// An observation an architect added, of this project and reported by that one.
    fn an_added_observation(number: u64, text: &str, project: &str, reported_by: &str) -> Observation {
        Observation {
            round: None,
            project: Some(project.to_string()),
            reported_by: Some(reported_by.to_string()),
            ..observation(number, text)
        }
    }

    /// An open pull request of a project, a draft where its number is 2, updated an hour into the time, kept by this work.
    fn pull(project: &str, number: u64, work: Option<web::pulls::PullWork>) -> OpenPull {
        OpenPull {
            project: project.to_string(),
            number,
            title: format!("Pull {number}"),
            url: format!("https://host.example/pull/{number}"),
            draft: number == 2,
            updated: 3_600_000,
            work,
        }
    }

    // The open pull requests are a line each, with the work that keeps one, what it does and when something last happened
    // to it, or that no work keeps it; a project whose host could not say, and one whose host has no pull requests, are
    // said by themselves first, and the first is never said as having none.
    #[test]
    fn the_open_pull_requests_are_a_line_each_and_a_project_whose_host_could_not_say_is_said_by_itself() {
        let hour = 3_600_000;
        let kept = web::pulls::PullWork {
            work: 5,
            item: 40,
            now: Now::Cancelled { time: Some(hour) },
            last: Some(2 * hour),
        };
        let pulls = Pulls {
            pulls: vec![pull("wf", 1, Some(kept)), pull("wf", 2, None)],
            failed: vec![web::pulls::Unsaid {
                project: "halo".to_string(),
                why: "gh api GET repos/o/r/pulls failed: HTTP 403: rate limit".to_string(),
            }],
            without: vec!["local".to_string()],
        };
        assert_eq!(
            pulls_said(&pulls, None, 3 * hour),
            "Project halo: its host could not say which pull requests are open. gh api GET repos/o/r/pulls failed: \
             HTTP 403: rate limit.\n\
             Project local: its host has no pull requests.\n\
             wf pull request 1 \"Pull 1\", updated 2h 00m ago, https://host.example/pull/1: W5 of item #40: cancelled \
             (last happened 1h 00m ago)\n\
             wf pull request 2 \"Pull 2\" (draft), updated 2h 00m ago, https://host.example/pull/2: no work keeps it."
        );
        let nothing = Pulls {
            pulls: Vec::new(),
            failed: Vec::new(),
            without: Vec::new(),
        };
        assert_eq!(pulls_said(&nothing, None, hour), "No pull request is open.");
        assert_eq!(
            pulls_said(&nothing, Some(30), hour),
            "No pull request is open numbered 30 or more."
        );
        // From a number on, those numbered less are left out.
        let from = pulls_said(&pulls, Some(2), 3 * hour);
        assert!(
            from.contains(" pull request 2 ") && !from.contains(" pull request 1 "),
            "{from}"
        );
    }

    // At most a hundred are said, and what is left out is said by project, with the command that gives it from its first.
    #[test]
    fn the_open_pull_requests_past_the_most_said_are_counted_by_project_with_the_command_that_gives_them() {
        let many = |project: &str, from: u64, to: u64| (from..=to).map(|n| pull(project, n, None)).collect::<Vec<_>>();
        let pulls = Pulls {
            pulls: [many("a", 1, 60), many("b", 1, 60)].concat(),
            failed: Vec::new(),
            without: Vec::new(),
        };
        let said = pulls_said(&pulls, None, 3_600_000);
        let lines: Vec<&str> = said.lines().collect();
        assert_eq!(lines.len(), LISTED + 1, "{said}");
        assert_eq!(
            lines[LISTED], "And 20 more of b: wf-agents pulls --project b --from 41",
            "{said}"
        );
        assert!(lines[LISTED - 1].starts_with("b pull request 40 "), "{said}");
    }

    // A work whose state the engine could not work out is said as that, with the engine's words, on its own line of the list,
    // and the lines of the other items are as they are. Fails where the list says nothing of it or says it as a fault.
    #[test]
    fn a_list_says_a_state_that_cannot_be_worked_out_on_that_items_line_alone() {
        let mut broken = item(2, false, &[], &[]);
        broken.work.now = Now::Broken {
            words: "the driver says neither whose turn the work waits for nor since when".to_string(),
        };
        broken.work.state = State::Broken;
        broken.work.unread = true;
        let others = [item(1, false, &[], &[]), item(3, true, &[], &[])];
        let said = list(
            &items(vec![others[0].clone(), broken, others[1].clone()]),
            &Listing::default(),
            0,
        );
        let alone = list(&items(others.to_vec()), &Listing::default(), 0);
        let lines: Vec<&str> = said.lines().collect();
        // The first line counts the items by project and state.
        assert!(lines[0].contains("2 not ended (1 halted, 1 broken)"), "{said}");
        assert!(
            lines[2].contains(
                "its state cannot be worked out: the driver says neither whose turn the work waits for nor since when"
            ),
            "{said}"
        );
        assert!(!lines[2].contains("cannot go on"), "{said}");
        assert_eq!(lines[1], alone.lines().nth(1).unwrap(), "{said}");
    }

    // The owner's pause is said with why, and with the items it waits for until each has merged or been cancelled, and that
    // what it waited for is over once each has; one with neither is said as it always was, and the engine's keeps its words.
    #[test]
    fn the_owners_pause_is_said_with_its_reason_and_the_items_it_waits_for_until_they_end() {
        let paused = |by, why: Option<&str>, waits_for: &[u64], open: &[u64]| {
            now(
                &Now::Paused {
                    at: "plan".to_string(),
                    by,
                    ran: true,
                    why: why.map(str::to_string),
                    waits_for: waits_for.to_vec(),
                    open: open.to_vec(),
                },
                Fit::Excerpt(7),
            )
        };
        let owner = Pauser::Owner;
        assert_eq!(paused(owner, None, &[], &[]), "paused at plan");
        assert_eq!(
            paused(owner, Some("After the base."), &[], &[]),
            "paused at plan: After the base."
        );
        assert_eq!(
            paused(owner, None, &[12], &[12]),
            "paused at plan until #12 merges or is cancelled"
        );
        assert_eq!(
            paused(owner, Some("After both."), &[12, 14], &[12, 14]),
            "paused at plan until each of #12 and #14 merges or is cancelled: After both."
        );
        assert_eq!(
            paused(owner, Some("After both."), &[12, 14], &[14]),
            "paused at plan until #14 merges or is cancelled: After both."
        );
        assert_eq!(
            paused(owner, None, &[12, 14], &[]),
            "paused at plan, and what it waited for is over: each of #12 and #14 merged or was cancelled"
        );
        assert_eq!(
            paused(Pauser::Engine, Some("A round failed"), &[], &[]),
            "paused at plan by the engine. A round failed."
        );
        // A reason cut to its first line says so, and where the whole is, wherever the pause is said.
        assert_eq!(
            paused(owner, Some("After the base.\nThen the page."), &[], &[]),
            "paused at plan: After the base. (cut; more in `wf-agents show 7`)"
        );
    }

    /// The owner's pause of a work at its first cell, with this reason.
    fn paused_for(why: Option<&str>) -> Now {
        Now::Paused {
            at: "S1".to_string(),
            by: Pauser::Owner,
            ran: false,
            why: why.map(str::to_string),
            waits_for: vec![12],
            open: Vec::new(),
        }
    }

    // A pause that is over says the reason it was made for, so that whoever lets the work on reads it first: its first
    // line, and where more is left out, that and where the whole is; with no reason it says none.
    #[test]
    fn a_pause_that_is_over_says_its_reason_and_that_it_was_cut_and_where_more_is() {
        let said = |why: Option<&str>| {
            let line = Line::PauseOver {
                of: web::attention::Of {
                    work: 5,
                    item: 40,
                    title: "Greet".to_string(),
                },
                since: 0,
                items: vec![12],
                now: paused_for(why),
            };
            heed(&line, 3_600_000)
        };
        let head = "Item #40 \"Greet\", work W5: its pause waited for #12, which has merged or been cancelled, 1h 00m ago: \
                    it is paused still, and only `wf-agents resume 5` lets it on";
        assert_eq!(said(None), format!("{head}."));
        assert_eq!(said(Some("  ")), format!("{head}."));
        assert_eq!(
            said(Some("Built in the session, after #553.")),
            format!("{head}; its reason: Built in the session, after #553.")
        );
        assert_eq!(
            said(Some("Built in the session.\nThen the page is tuned.")),
            format!("{head}; its reason: Built in the session. (cut; more in `wf-agents show 5`).")
        );
        let long = "x".repeat(PARAGRAPH + 1);
        assert_eq!(
            said(Some(&long)),
            format!(
                "{head}; its reason: {}… (cut; more in `wf-agents show 5`).",
                "x".repeat(PARAGRAPH)
            )
        );
    }

    // `show` says the pause in its `Now` line with the reason as the owner gave it where it is within the bound, which the
    // lines of `list` and `wait` cut to the first line and point to `show` for.
    #[test]
    fn show_prints_the_whole_reason_of_the_owners_pause_where_the_pause_is_said_cut() {
        let said = |why: Option<&str>| {
            let mut page = work(0, 0, 0, 0, 0);
            page.summary.now = paused_for(why);
            show(&page, 0)
        };
        let whole = said(Some("Built in the session.\nThen the page is tuned."));
        assert!(
            whole.contains(": Built in the session.\nThen the page is tuned."),
            "{whole}"
        );
        assert!(!whole.contains("(cut;"), "{whole}");
        assert!(!said(None).contains("Reason for the pause"));
    }

    // A pause whose items have all ended is a line for the planner, which says whom it waited for, since when, and how to
    // let the work on; the candidates say how many paused items are none yet because their pause still waits.
    #[test]
    fn a_pause_that_is_over_is_a_line_and_the_candidates_count_the_pauses_that_still_wait() {
        let hour = 3_600_000;
        let line = Line::PauseOver {
            of: web::attention::Of {
                work: 5,
                item: 40,
                title: "Greet".to_string(),
            },
            since: hour,
            items: vec![12, 14],
            now: paused_for(None),
        };
        assert_eq!(
            heed(&line, 3 * hour),
            "Item #40 \"Greet\", work W5: its pause waited for #12 and #14, each of which has merged or been cancelled, \
             2h 00m ago: it is paused still, and only `wf-agents resume 5` lets it on."
        );
        let none = Candidates {
            slots: 3,
            taken: 1,
            total: 0,
            waiting: 2,
            rows: Vec::new(),
        };
        assert_eq!(
            candidates_said(&none),
            "1 of 3 slots taken; 0 items could be let on now.\n2 paused items are not among them: their pauses wait \
             for items that have neither merged nor been cancelled (`wf-agents list` says which)."
        );
    }

    #[test]
    fn observations_are_said_whole_a_bounded_few_at_a_time_with_the_number_to_ask_for_the_rest() {
        let page = ObservationsPage {
            observations: vec![
                observation(3, "Third.\nIn two lines."),
                observation(2, "Second."),
                observation(1, "First."),
            ],
        };
        assert_eq!(
            observations_said(&page, &Showing::default(), None, 2),
            "O3, kept 2027-01-15 08:00 UTC: item #2 \"Greet the user\", W3, cell plan, run 4, round 1\n  Third.\n  \
             In two lines.\nO2, kept 2027-01-15 08:00 UTC: item #2 \"Greet the user\", W3, cell plan, run 4, \
             round 1\n  Second.\nAnd 1 more, older: wf-agents observations --from 1"
        );
        let down = observations_said(&page, &Showing::default(), Some(2), 20);
        assert!(down.starts_with("O2, kept ") && down.ends_with("  First."), "{down}");
        assert!(!down.contains("O3") && !down.contains("more"), "{down}");
        assert_eq!(
            observations_said(&page, &Showing::default(), Some(0), 20),
            "No observation is numbered O0 or lower."
        );
        let none = ObservationsPage {
            observations: Vec::new(),
        };
        assert_eq!(
            observations_said(&none, &Showing::default(), None, 20),
            "There are no observations."
        );
    }

    #[test]
    fn the_line_of_an_added_observation_says_who_reported_it_what_it_is_of_and_its_title_tags_and_taker() {
        let mut one = an_added_observation(5, "The merge cell names no tests.", "wf-agents", "compiler");
        one.title = Some("Name the tests".to_string());
        one.tags = vec!["flow".to_string(), "tests".to_string()];
        let page = ObservationsPage {
            observations: vec![one.clone()],
        };
        assert_eq!(
            observations_said(&page, &Showing::default(), None, 20),
            "O5, kept 2027-01-15 08:00 UTC: reported by compiler\n  of wf-agents; title \"Name the tests\"; tags \
             flow, tests\n  The merge cell names no tests."
        );
        // An item that is cancelled took it in: it is said, and it is shown without --all.
        one.taken_in_by = Some(12);
        let page = ObservationsPage {
            observations: vec![one],
        };
        assert!(
            observations_said(&page, &Showing::default(), None, 20)
                .contains("tags flow, tests; taken in by #12, which is cancelled\n"),
        );
    }

    #[test]
    fn observations_are_filtered_by_tag_and_project_and_the_handled_are_left_out_unless_all() {
        let mut tagged = an_added_observation(4, "Tagged.", "wf-agents", "wf-agents");
        tagged.tags = vec!["flow".to_string()];
        let mut handled = an_added_observation(3, "Handled.", "wf-agents", "wf-agents");
        handled.tags = vec!["flow".to_string()];
        handled.taken_in_by = Some(7);
        handled.handled = true;
        let page = ObservationsPage {
            observations: vec![
                tagged,
                handled,
                an_added_observation(2, "Another project's.", "compiler", "compiler"),
                an_added_observation(1, "Untagged.", "wf-agents", "wf-agents"),
            ],
        };
        let numbers = |showing: &Showing| -> Vec<String> {
            let said = observations_said(&page, showing, None, 20);
            said.lines()
                .filter(|l| l.starts_with('O'))
                .map(|l| l[..2].to_string())
                .collect()
        };
        let by_tag = Showing {
            tag: Some("flow".to_string()),
            ..Showing::default()
        };
        assert_eq!(numbers(&by_tag), ["O4"]);
        assert_eq!(numbers(&Showing { all: true, ..by_tag }), ["O4", "O3"]);
        let by_project = Showing {
            project: Some("compiler".to_string()),
            ..Showing::default()
        };
        assert_eq!(numbers(&by_project), ["O2"]);
        assert_eq!(numbers(&Showing::default()), ["O4", "O2", "O1"]);
        // What is left to give is asked for with the same filters.
        let limited = observations_said(
            &page,
            &Showing {
                all: true,
                ..Showing::default()
            },
            None,
            1,
        );
        assert!(
            limited.ends_with("And 3 more, older: wf-agents observations --from 3 --all"),
            "{limited}"
        );
        let none = Showing {
            tag: Some("nothing".to_string()),
            ..Showing::default()
        };
        assert!(observations_said(&page, &none, None, 20).starts_with("No observation is shown"));
    }

    #[test]
    fn tags_lists_a_tag_only_observations_carry_beside_the_items_tags() {
        let items = Tags {
            tags: vec![web::plan::TagCount {
                tag: "page".to_string(),
                items: 3,
                open: 2,
            }],
        };
        let observed = TagsPage {
            tags: vec![
                web::observations::TagCount {
                    tag: "flow".to_string(),
                    carrying: 4,
                    unhandled: 1,
                },
                web::observations::TagCount {
                    tag: "page".to_string(),
                    carrying: 1,
                    unhandled: 1,
                },
            ],
        };
        assert_eq!(
            tags_said(&items, &observed),
            "flow: 1 not handled of 4 observations\npage: 2 open of 3; 1 not handled of 1 observations"
        );
        assert_eq!(tags_said(&items, &TagsPage { tags: Vec::new() }), "page: 2 open of 3");
        assert_eq!(
            tags_said(&Tags { tags: Vec::new() }, &TagsPage { tags: Vec::new() }),
            "No item or observation carries a tag."
        );
    }

    #[test]
    fn changes_of_observations_are_read_by_kind_and_a_wrong_one_is_refused() {
        let given = |changes: &[&str]| observation_changes(&changes.iter().map(|c| c.to_string()).collect::<Vec<_>>());
        assert_eq!(
            given(&[
                "O31:taken-in-by=#12",
                "32:title=Fix the test",
                "33:tag=flow",
                "O34:untag=flow",
                "35:delete"
            ]),
            Ok(vec![
                ObservationChangeAsked::TakenIn {
                    observation: 31,
                    item: 12
                },
                ObservationChangeAsked::Title {
                    observation: 32,
                    title: "Fix the test".to_string()
                },
                ObservationChangeAsked::Tag {
                    observation: 33,
                    tag: "flow".to_string()
                },
                ObservationChangeAsked::Untag {
                    observation: 34,
                    tag: "flow".to_string()
                },
                ObservationChangeAsked::Delete { observation: 35 },
            ])
        );
        for wrong in [
            "31",
            "x:delete",
            "31:merge=12",
            "31:delete=1",
            "31:taken-in-by",
            "31:taken-in-by=x",
            "31:tag",
        ] {
            assert!(given(&[wrong]).is_err(), "{wrong} was read");
        }
    }

    #[test]
    fn an_observation_is_given_its_text_by_words_or_by_a_file_and_never_by_neither_or_both() {
        let new = |text: Option<&str>, file: Option<&str>| {
            let file = file.map(std::path::Path::new);
            new_observation(
                "wf-agents".to_string(),
                "compiler".to_string(),
                None,
                vec!["flow".to_string()],
                text.map(str::to_string),
                file,
            )
        };
        let made = new(Some("Words."), None).expect("words are a text");
        assert_eq!(
            (made.text.as_str(), made.project.as_str(), made.reported_by.as_str()),
            ("Words.", "wf-agents", "compiler")
        );
        assert!(new(None, None).is_err());
        assert!(new(Some("Words."), Some("a-file")).is_err());
        assert!(new(None, Some("/no/such/file")).is_err());
    }

    // The list says what is down while the wait holds, as the latest check found it, since when, and when the engine
    // checks next; once a check found the outside well it holds nothing, and the list says nothing of it.
    #[test]
    fn a_list_says_what_is_down_since_when_and_when_the_engine_checks_next() {
        let hour = 3_600_000;
        let mut waiting = items(vec![item(1, false, &[], &[])]);
        waiting.outage = Some(Outage {
            service: web::works::Service::Agents,
            failure: Failure::Unavailable,
            why: "API Error: 529 Overloaded".to_string(),
            work: 1,
            run: 2,
            round: 1,
            since: hour,
            checked: Some(Checked {
                at: 2 * hour,
                taken: 2,
                found: Found::Down {
                    failure: Failure::CannotRun,
                    why: "No account is in use: choose one on the Settings view.".to_string(),
                },
            }),
            until: Until::Checked { at: 3 * hour },
            holds: true,
            first: None,
            may_move: false,
            unchecked: false,
        });
        let said = list(&waiting, &Listing::default(), 0);
        let first = said.lines().next().unwrap_or_default();
        assert_eq!(
            first,
            "No agent's round of any work begins. The agents' command line cannot run since 1970-01-01 01:00 UTC. The \
             engine checks the outside itself at 1970-01-01 03:00 UTC, touching no work's session, and one round goes \
             first once it is well. The check at 1970-01-01 02:00 UTC, the 2nd in the wait, found it down. No account is \
             in use: choose one on the Settings view. Round 1 of run 2 of W1 met it. API Error: 529 Overloaded."
        );
        let outage = waiting.outage.as_mut().unwrap();
        outage.until = Until::Well { at: 2 * hour };
        outage.holds = false;
        assert!(
            list(&waiting, &Listing::default(), 0)
                .lines()
                .nth(1)
                .unwrap()
                .starts_with("#1 ")
        );
    }

    // The system view says, by project and day, the latest first and bounded as every list is, how many calls of
    // run_tests the fast check's budget kept tests of from their end, and how many tests it stopped, did not start and
    // refused. Microseconds.
    #[test]
    fn the_system_says_by_project_and_day_how_often_the_fast_budget_kept_tests_from_their_end() {
        let day = |day: u64, calls: usize| web::system::ShortDay {
            project: Some("Firn-wf".to_string()),
            day,
            calls,
            stopped: 2,
            not_started: 3,
            refused: 0,
        };
        let system = System {
            now: 0,
            from: None,
            spent: Spent::default(),
            pinged: Spent::default(),
            weeks: Vec::new(),
            by_project: Vec::new(),
            by_cell: Vec::new(),
            by_model: Vec::new(),
            by_work: Vec::new(),
            merged: Vec::new(),
            cancelled: Vec::new(),
            added: Vec::new(),
            sent_back: Vec::new(),
            failed: Vec::new(),
            past: Vec::new(),
            under_way: Vec::new(),
            tests: Vec::new(),
            left_behind: Vec::new(),
            short_of_time: vec![day(2 * 86_400_000, 1), day(86_400_000, 4), day(0, 2)],
            stopping: None,
            red_main: Vec::new(),
            nightly_unknown: Vec::new(),
            unread_main: Vec::new(),
            outside_main: Vec::new(),
            waited: WaitedFor::default(),
        };
        let said = system_said(&system, &[], 7, 2);
        assert!(
            said.ends_with(
                "Calls of run_tests the fast check's budget kept tests of from their end, by day, the latest first:\n  \
                 Firn-wf on the day from 1970-01-03 00:00 UTC: 1 call; tests stopped 2, not started 3, refused 0\n  \
                 Firn-wf on the day from 1970-01-02 00:00 UTC: 4 calls; tests stopped 2, not started 3, refused 0\n  \
                 And 1 more: wf-agents system --days 7 --limit 3"
            ),
            "{said}"
        );
    }

    // The system view says, for each cause, how many stops ended and how long they took with the median and the longest,
    // what CI took, and the slots held; what it does not know it says so, never as nothing.
    #[test]
    fn the_system_says_what_the_works_waited_for_and_what_of_it_is_not_known() {
        let stopped =
            |stops: usize, total_ms: u64, median_ms: Option<u64>, longest_ms: Option<u64>| web::system::Stopped {
                stops,
                total_ms,
                median_ms,
                longest_ms,
            };
        let by = |reason: WaitReason, stopped: web::system::Stopped| web::system::WaitedBy { reason, stopped };
        let system = System {
            now: 0,
            from: None,
            spent: Spent::default(),
            pinged: Spent::default(),
            weeks: Vec::new(),
            by_project: Vec::new(),
            by_cell: Vec::new(),
            by_model: Vec::new(),
            by_work: Vec::new(),
            merged: Vec::new(),
            cancelled: Vec::new(),
            added: Vec::new(),
            sent_back: Vec::new(),
            failed: Vec::new(),
            past: Vec::new(),
            under_way: Vec::new(),
            tests: Vec::new(),
            left_behind: Vec::new(),
            short_of_time: Vec::new(),
            stopping: None,
            red_main: Vec::new(),
            nightly_unknown: Vec::new(),
            unread_main: Vec::new(),
            outside_main: Vec::new(),
            waited: WaitedFor {
                by: vec![
                    by(
                        WaitReason::Owner,
                        stopped(3, 5_400_000, Some(1_800_000), Some(3_600_000)),
                    ),
                    by(WaitReason::Items, stopped(0, 0, None, None)),
                    by(WaitReason::Slot, stopped(1, 90_000, None, None)),
                    by(WaitReason::Turn, stopped(2, 20_000, Some(10_000), Some(15_000))),
                    by(WaitReason::Paused, stopped(0, 0, None, None)),
                ],
                unseparated: stopped(0, 7_200_000, None, None),
                ci: web::system::CiWaited {
                    waited: stopped(4, 3_660_000, Some(900_000), Some(1_200_000)),
                    jobs: 1,
                    queued_median_ms: Some(5_000),
                    queued_longest_ms: Some(5_000),
                },
                occupancy: web::system::Occupancy {
                    taking_avg: 1_500,
                    taking_peak: 3,
                    running_avg: 1_250,
                    running_peak: 2,
                    slots: Some(4),
                    recorded: false,
                },
                uncounted: 2,
            },
        };
        let said = system_said(&system, &[], 7, 2);
        let waited: Vec<&str> = said
            .lines()
            .skip_while(|line| !line.starts_with("Waited"))
            .take_while(|line| line.starts_with("Waited") || line.starts_with("  "))
            .collect();
        assert_eq!(
            waited,
            [
                "Waited (stops that ended, the time they took, and the median and longest of them; waits before a work's \
                 first round are in none of these):",
                "  for the owner: 3 stops, 1h 30m in all; median 30m 00s, longest 1h 00m",
                "  for the items its item depends on: 0 stops, 0s in all; none ended",
                "  for a slot: 1 stop, 1m 30s in all; none ended",
                "  for the turn to check and merge: 2 stops, 20s in all; median 10s, longest 15s",
                "  for a pause: 0 stops, 0s in all; none ended",
                "  for CI (a call or a round that waited for a run): 4 waits, 1h 01m in all; median 15m 00s, longest \
                 20m 00s; 1 job said how long it waited for a runner, median 5s, longest 5s",
                "  slots: on average 1.5 works held one, at most 3, of 4 slots (the slots were kept only from part of \
                 the span); on average 1.2 ran, at most 2",
                "  2h 00m in all, of works that ended before a wait for a slot was told apart, is in none of the \
                 causes above",
                "  works not counted, their flow's version not having been kept: 2",
            ],
            "{said}"
        );
    }

    // The system view lists what each program run for a work left running and had stopped, the latest first, saying
    // which program it was: a try of a round, the check of an act's round or of a call, a keep-warm ping or a fork.
    // Microseconds.
    #[test]
    fn the_system_says_which_program_left_processes_running_and_how_many() {
        let left = |at: u64, of: LeftOf, processes: usize| web::system::LeftBehind {
            work: 4,
            item: 9,
            of,
            at,
            processes,
        };
        let system = System {
            now: 600_000,
            from: None,
            spent: Spent::default(),
            pinged: Spent::default(),
            weeks: Vec::new(),
            by_project: Vec::new(),
            by_cell: Vec::new(),
            by_model: Vec::new(),
            by_work: Vec::new(),
            merged: Vec::new(),
            cancelled: Vec::new(),
            added: Vec::new(),
            sent_back: Vec::new(),
            failed: Vec::new(),
            past: Vec::new(),
            under_way: Vec::new(),
            tests: Vec::new(),
            left_behind: vec![
                left(
                    300_000,
                    LeftOf::Fork {
                        cell: "I1".to_string(),
                        run: 7,
                        round: 1,
                    },
                    2,
                ),
                left(
                    240_000,
                    LeftOf::Ping {
                        line: "engineer".to_string(),
                        session: 2,
                    },
                    1,
                ),
                left(
                    180_000,
                    LeftOf::Call {
                        cell: "I1".to_string(),
                        run: 7,
                        call: 3,
                        tool: "run_tests".to_string(),
                    },
                    2,
                ),
                left(
                    120_000,
                    LeftOf::Act {
                        cell: "M1".to_string(),
                        run: 8,
                        round: 1,
                    },
                    3,
                ),
                left(
                    60_000,
                    LeftOf::Try {
                        cell: "I1".to_string(),
                        run: 7,
                        round: 2,
                        attempt: 1,
                    },
                    1,
                ),
            ],
            short_of_time: Vec::new(),
            stopping: None,
            red_main: Vec::new(),
            nightly_unknown: Vec::new(),
            unread_main: Vec::new(),
            outside_main: Vec::new(),
            waited: WaitedFor::default(),
        };
        let said = system_said(&system, &[], 7, 10);
        assert!(
            said.ends_with(
                "Left running by a program as it ended, and stopped, the latest first:\n  W4 of #9, a fork of round 1 \
                 of run 7 of I1, ended 1970-01-01 00:05 UTC: 2 processes\n  W4 of #9, a keep-warm ping of session 2 of \
                 the line engineer, ended 1970-01-01 00:04 UTC: 1 process\n  W4 of #9, the check of call 3 \
                 of the tool run_tests by run 7 of I1, ended 1970-01-01 00:03 UTC: 2 processes\n  W4 of #9, the check of \
                 round 1 of run 8 of M1, ended 1970-01-01 00:02 UTC: 3 processes\n  W4 of #9, try 1 of round 2 of run 7 \
                 of I1, ended 1970-01-01 00:01 UTC: 1 process"
            ),
            "{said}"
        );
    }

    // A work the wait every work shares holds while one round goes first says it waits for that round, not for the
    // cause the check found gone, and for the act that goes first where the wait is the acts'. Microseconds.
    #[test]
    fn a_work_held_while_one_round_goes_first_says_it_waits_for_that_one() {
        let mut outage = Outage {
            service: web::works::Service::Agents,
            failure: Failure::Offline,
            why: "Unable to connect to API".to_string(),
            work: 1,
            run: 2,
            round: 1,
            since: 0,
            checked: Some(Checked {
                at: 30_000,
                taken: 1,
                found: Found::Well,
            }),
            until: Until::Well { at: 30_000 },
            holds: true,
            first: Some(3),
            may_move: false,
            unchecked: false,
        };
        assert_eq!(
            waited(&Waited::Agents { outage: outage.clone() }, Fit::Whole),
            "W3's round to come back: it is well again, and that round goes first"
        );
        outage.service = web::works::Service::Host;
        assert_eq!(
            waited(&Waited::Agents { outage: outage.clone() }, Fit::Whole),
            "W3's act to come back: it is well again, and that act goes first"
        );
        outage.first = None;
        assert!(
            waited(&Waited::Agents { outage }, Fit::Whole).starts_with("the agents' rounds to begin again, as "),
            "a wait no round goes first in says its cause"
        );
    }

    // A cell at its limit of send-backs names the cell that sent it back, and a single send is said once, not "1 times".
    // Fails where the sender is left out or the count is said as it is for a row.
    #[test]
    fn a_cell_at_its_limit_of_send_backs_names_the_cell_that_sent_it_back() {
        let limit = |runs| Waited::Limit {
            runs,
            by: "T2".to_string(),
        };
        assert_eq!(
            waited(&limit(3), Fit::Whole),
            "the owner to let it go on, T2 having sent it back 3 times in a row"
        );
        assert_eq!(
            waited(&limit(1), Fit::Whole),
            "the owner to let it go on, T2 having sent it back once"
        );
    }

    // Where the owner lets the engine move at a usage limit and another account may yet be moved to, the planner is told
    // the wait ends by the engine's move as well; where it may not, or the wait holds nothing, the sentence is not there.
    #[test]
    fn a_wait_at_a_usage_limit_says_the_engine_may_move_to_another_account_only_where_it_may() {
        let hour = 3_600_000;
        let mut waiting = items(vec![item(1, false, &[], &[])]);
        waiting.outage = Some(Outage {
            service: web::works::Service::Agents,
            failure: Failure::UsageLimit,
            why: "You've hit your limit".to_string(),
            work: 1,
            run: 2,
            round: 1,
            since: hour,
            checked: None,
            until: Until::Checked { at: 3 * hour },
            holds: true,
            first: None,
            may_move: true,
            unchecked: false,
        });
        let moves = "The engine also checks the other accounts and moves every work to the first one it finds well.";
        let said = list(&waiting, &Listing::default(), 0);
        let first = said.lines().next().unwrap_or_default();
        assert_eq!(first.matches(moves).count(), 1, "{first}");
        assert!(first.contains("once it is well. The engine also checks"), "{first}");
        waiting.outage.as_mut().unwrap().may_move = false;
        let said = list(&waiting, &Listing::default(), 0);
        assert!(!said.contains(moves), "{said}");
    }

    // `wait` says what the owner does about the agents' command line once, on the line of the wait every work shares,
    // in the words beside the flows; a work's own line says its reasons alone.
    #[test]
    fn wait_says_how_to_mend_the_command_line_once_on_the_line_of_the_wait_every_work_shares() {
        let hour = 3_600_000;
        let mend = "Choose an account on the Settings view, add its token again, or install the command line. The \
                    engine lets the work go on once its check finds that the command line runs.";
        let outage = Outage {
            service: web::works::Service::Agents,
            failure: Failure::CannotRun,
            why: "Not logged in".to_string(),
            work: 1,
            run: 2,
            round: 1,
            since: hour,
            checked: None,
            until: Until::Checked { at: 3 * hour },
            holds: true,
            first: None,
            may_move: false,
            unchecked: false,
        };
        let line = Line::Agents {
            since: hour,
            outage,
            mend: Some(mend.to_string()),
        };
        let said = heed(&line, 2 * hour);
        assert!(
            said.starts_with(
                "No agent's round of any work begins, for 1h 00m. The agents' command line cannot run since "
            ),
            "{said}"
        );
        assert!(
            said.ends_with(&format!("Round 1 of run 2 of W1 met it. Not logged in. {mend}")),
            "{said}"
        );
        assert_eq!(said.matches("Choose an account").count(), 1, "{said}");
    }

    #[test]
    fn wait_says_a_red_main_with_its_tests_the_head_and_the_works_that_wait_for_it() {
        let hour = 3_600_000;
        let test = |name: &str, head: &str| RedTest {
            unit: "carry".to_string(),
            name: name.to_string(),
            head: head.to_string(),
        };
        let of = |work, item| Of {
            work,
            item,
            title: "Greet".to_string(),
        };
        let line = |tests: Vec<RedTest>, works: Vec<Of>| Line::MainRed {
            since: hour,
            project: "Firn-wf".to_string(),
            tests,
            checks: Vec::new(),
            works,
            nightly: Vec::new(),
        };
        assert_eq!(
            heed(
                &line(
                    vec![test("tools::a", "0123456789abcdef0123")],
                    vec![of(184, 90), of(185, 91)]
                ),
                3 * hour
            ),
            "The main branch of Firn-wf is red: `tools::a` fails on its head 0123456789ab, for 2h 00m. Waiting for it \
             to pass: W184 for item #90, W185 for item #91."
        );
        // Many tests are named by the first few and counted; no work waiting is said so.
        let many: Vec<RedTest> = (1..=7).map(|n| test(&format!("t{n}"), "abc")).collect();
        assert_eq!(
            heed(&line(many, vec![]), 2 * hour),
            "The main branch of Firn-wf is red: `t1`, `t2`, `t3`, `t4`, `t5` and 2 more fail on its head abc, for 1h \
             00m. No work waits for it."
        );
        // A check that fails on the head is named beside the tests, in the same sentence; a check alone is a red main.
        let check = |name: &str, head: &str| RedCheck {
            name: name.to_string(),
            head: head.to_string(),
        };
        let with_checks = |tests: Vec<RedTest>, checks: Vec<RedCheck>| Line::MainRed {
            since: hour,
            project: "Firn-wf".to_string(),
            tests,
            checks,
            works: vec![of(184, 90)],
            nightly: Vec::new(),
        };
        assert_eq!(
            heed(
                &with_checks(vec![], vec![check("lint", "0123456789abcdef0123")]),
                3 * hour
            ),
            "The main branch of Firn-wf is red: `lint` fails on its head 0123456789ab, for 2h 00m. Waiting for it to \
             pass: W184 for item #90."
        );
        assert_eq!(
            heed(
                &with_checks(vec![test("tools::a", "abc")], vec![check("lint", "abc")]),
                2 * hour
            ),
            "The main branch of Firn-wf is red: `tools::a`, `lint` fail on its head abc, for 1h 00m. Waiting for it to \
             pass: W184 for item #90."
        );
    }

    // A nightly workflow that failed is a red main with no test of its own: it says which workflow, on which commit and
    // where the run is, which jobs failed and which tests, the first few by name and the rest counted, and where the
    // results could not be read, that, with why; what a job's step printed is left to the System view. With tests that fail
    // on the head as well, the nightly follows the sentence of the tests.
    #[test]
    fn wait_says_a_nightly_workflow_that_failed_on_main_with_its_commit_its_run_and_what_failed() {
        let hour = 3_600_000;
        let job = |name: &str| web::system::NightlyJob {
            name: name.to_string(),
            url: Some(format!("https://github.example/jobs/{name}")),
            tail: None,
        };
        let test = |name: &str| web::system::NightlyTest {
            unit: "io".to_string(),
            name: name.to_string(),
        };
        let red = web::system::NightlyRed {
            workflow: "nightly.yml".to_string(),
            url: "https://github.example/actions/runs/77".to_string(),
            commit: "0123456789abcdef0123".to_string(),
            ended: hour,
            jobs: vec![job("sanitizers"), job("io-hosts")],
            jobs_unread: None,
            failed: (1..=7).map(|n| test(&format!("t{n}"))).collect(),
            unbuilt: Vec::new(),
            more: 3,
            tests_unread: None,
        };
        let line = |nightly: Vec<NightlyRed>, tests: Vec<RedTest>| Line::MainRed {
            since: hour,
            project: "Firn-wf".to_string(),
            tests,
            checks: Vec::new(),
            works: Vec::new(),
            nightly,
        };
        let said = heed(&line(vec![red.clone()], Vec::new()), 3 * hour);
        assert_eq!(
            said,
            "The main branch of Firn-wf is red, for 2h 00m: the nightly workflow nightly.yml failed on commit \
             0123456789ab (https://github.example/actions/runs/77); failed jobs: `sanitizers`, `io-hosts`; failed \
             tests: `t1`, `t2`, `t3`, `t4`, `t5` and 5 more. No work waits for it. The System view says more."
        );
        assert!(!said.contains("its head"), "{said}");
        // Where the run's results could not be read, that is said with why, and no test is said to have failed.
        let unread = NightlyRed {
            failed: Vec::new(),
            more: 0,
            tests_unread: Some("the run uploaded no artifact test-results".to_string()),
            jobs: Vec::new(),
            jobs_unread: Some("HTTP 404: Not Found".to_string()),
            ..red.clone()
        };
        let said = heed(&line(vec![unread], Vec::new()), 3 * hour);
        assert!(
            said.contains(
                "; its jobs could not be read: HTTP 404: Not Found; the results of its tests could not be read: the \
                 run uploaded no artifact test-results. No work waits"
            ),
            "{said}"
        );
        assert!(!said.contains("failed tests"), "{said}");
        // Units that were not built are named, and the jobs beyond the first few are counted.
        let unbuilt = NightlyRed {
            failed: Vec::new(),
            more: 0,
            unbuilt: vec![web::system::NightlyUnbuilt {
                unit: "soak".to_string(),
                why: "error[E0432]".to_string(),
            }],
            jobs: (1..=6).map(|n| job(&format!("j{n}"))).collect(),
            ..red.clone()
        };
        let said = heed(&line(vec![unbuilt], Vec::new()), 3 * hour);
        assert!(
            said.contains("failed jobs: `j1`, `j2`, `j3`, `j4`, `j5` and 1 more; units not built: `soak`."),
            "{said}"
        );
        // Beside tests that fail on the head, the nightly is said after them, and the work that waits is still said.
        let test = RedTest {
            unit: "carry".to_string(),
            name: "tools::a".to_string(),
            head: "abc".to_string(),
        };
        let said = heed(&line(vec![red], vec![test]), 3 * hour);
        assert!(
            said.starts_with(
                "The main branch of Firn-wf is red: `tools::a` fails on its head abc, for 2h 00m. No work waits for \
                 it. Also, the nightly workflow nightly.yml failed on commit 0123456789ab"
            ),
            "{said}"
        );
    }

    // A nightly workflow that has not run on main as it usually does, and one GitHub refused, are lines of their own, said
    // with since when and why, and with when the workflow last ran where it did; one that ran once says its pace is not
    // known.
    #[test]
    fn wait_says_a_nightly_workflow_that_has_not_run_or_that_github_refused_with_since_when_and_why() {
        let (hour, day) = (3_600_000, 86_400_000);
        let line = |reason| Line::NightlyUnknown {
            since: hour,
            project: "Firn-wf".to_string(),
            workflow: "nightly.yml".to_string(),
            reason,
        };
        assert_eq!(
            heed(
                &line(NightlyReason::NotRun {
                    why: "its latest run began longer ago than the longest gap between its recent runs, 1d".to_string(),
                    last: Some(hour),
                }),
                hour + 2 * day
            ),
            "The nightly workflow nightly.yml of Firn-wf has not run on main as it usually does, for 2d 00h: its \
             latest run began longer ago than the longest gap between its recent runs, 1d; its latest run began 2d \
             00h ago."
        );
        assert_eq!(
            heed(
                &line(NightlyReason::NotRun {
                    why: "it has no run on main".to_string(),
                    last: None,
                }),
                2 * hour
            ),
            "The nightly workflow nightly.yml of Firn-wf has not run on main as it usually does, for 1h 00m: it has no \
             run on main."
        );
        assert_eq!(
            heed(
                &line(NightlyReason::Unreadable {
                    why: "HTTP 404: Not Found".to_string(),
                    held: false,
                }),
                2 * hour
            ),
            "GitHub refused the engine's read of the nightly workflow nightly.yml of Firn-wf, which waiting does not \
             mend, for 1h 00m: HTTP 404: Not Found."
        );
        assert_eq!(
            heed(&line(NightlyReason::CadenceUnknown), 2 * hour),
            "The nightly workflow nightly.yml of Firn-wf has run once, so how often it runs is not known, for 1h 00m."
        );
    }

    // An observation the engine added for a work that had ended is said with its number and title, the item and the work
    // it was added for, how long it has stood, and that it stands until an item takes it in or it is deleted.
    #[test]
    fn wait_says_an_observation_the_engine_added_with_its_number_title_and_work_and_how_it_is_handled() {
        let hour = 3_600_000;
        let line = |title: Option<&str>| Line::Observed {
            of: Some(Of {
                work: 184,
                item: 90,
                title: "Greet".to_string(),
            }),
            since: hour,
            observation: 7,
            title: title.map(str::to_string),
        };
        assert_eq!(
            heed(&line(Some("A refusal for a work that had ended")), 3 * hour),
            "The engine added observation O7 \"A refusal for a work that had ended\" for item #90 \"Greet\", work \
             W184, 2h 00m ago; it stands until an item takes it in or it is deleted (`wf-agents observations` lists it)."
        );
        assert!(heed(&line(None), 2 * hour).starts_with("The engine added observation O7 for item #90"));
        // One that says a step became slower from a commit no work merged is of no work.
        let none = Line::Observed {
            of: None,
            since: hour,
            observation: 8,
            title: Some("A step became slower: compiling (whole-rebuild)".to_string()),
        };
        assert_eq!(
            heed(&none, 3 * hour),
            "The engine added observation O8 \"A step became slower: compiling (whole-rebuild)\", 2h 00m ago; it \
             stands until an item takes it in or it is deleted (`wf-agents observations` lists it)."
        );
    }

    #[test]
    fn wait_says_a_stalled_work_by_the_engines_sentence_after_how_long_it_stood_so() {
        let hour = 3_600_000;
        let stalled = item(2, false, &[], &[]);
        let line = Line::Stalled {
            of: web::attention::Of {
                work: 2,
                item: 2,
                title: "item 2".to_string(),
            },
            since: hour,
            now: stalled.work.now,
        };
        assert_eq!(
            heed(&line, 2 * hour),
            "Item #2 \"item 2\", work W2: for 1h 00m, stalled at merge. Nothing new runs this last cell, and no cell can \
             write what runs it."
        );
    }

    // What holds work back with no one asked, what the owner may answer ahead, a pause with no reason and an item at a
    // root are each said with how long they have stood; an answer that gives what stands whole says so first, with
    // when it gives it again.
    #[test]
    fn wait_says_each_thing_that_stands_with_how_long_it_has_stood() {
        let (minute, hour) = (60_000, 3_600_000);
        let of = |work| web::attention::Of {
            work,
            item: work,
            title: format!("item {work}"),
        };
        let round = Now::Round {
            cell: "merge".to_string(),
            run: 3,
            round: 1,
            since: hour,
            at: Some("https://ci.example/runs/9".to_string()),
            queued_for: Some("14900k".to_string()),
        };
        let turn = Line::Turn {
            since: hour,
            project: Some("Whitefoot".to_string()),
            holder: of(7),
            now: round.clone(),
            waiting: vec![of(8), of(9)],
        };
        assert_eq!(
            heed(&turn, 2 * hour),
            "The turn of Whitefoot to check and merge is held by item #7 \"item 7\", work W7, whose round or call has \
             been under way for 1h 00m; now a round of merge is under way, queued for 14900k, round 1 of run 3. Waiting \
             for the turn: W8, W9."
        );
        let queued = Line::Queued {
            of: of(7),
            since: hour,
            runner: "14900k".to_string(),
            now: round,
        };
        assert_eq!(
            heed(&queued, hour + 20 * minute),
            "Item #7 \"item 7\", work W7: has waited for the runner 14900k for 20m 00s: a round of merge is under way, \
             queued for 14900k, round 1 of run 3."
        );
        let machine = Line::Machine {
            of: of(4),
            since: hour,
            machine: "14900k".to_string(),
            behind: Some(of(7)),
            now: Now::Merged { time: Some(hour) },
        };
        assert_eq!(
            heed(&machine, 2 * hour + 5 * minute),
            "Item #4 \"item 4\", work W4: its measurement has waited for its turn on the machine 14900k for 1h 05m, \
             behind item #7 \"item 7\", work W7: merged."
        );
        let ahead = Line::Ahead {
            of: of(3),
            since: hour,
            questions: vec![
                AskedAhead {
                    name: "scope".to_string(),
                    since: hour,
                },
                AskedAhead {
                    name: "bench".to_string(),
                    since: hour + 50 * minute,
                },
            ],
        };
        assert_eq!(
            heed(&ahead, 2 * hour),
            "Item #3 \"item 3\", work W3: has questions the owner may answer ahead: scope (1h 00m), bench (10m 00s)."
        );
        let mut unremarked = vec![
            Unremarked {
                name: "bench".to_string(),
                version: 2,
                since: hour + 50 * minute,
            },
            Unremarked {
                name: "scope".to_string(),
                version: 1,
                since: hour,
            },
        ];
        let no_remark = |questions: &[Unremarked]| {
            let line = Line::Unremarked {
                of: of(3),
                since: hour,
                questions: questions.to_vec(),
            };
            heed(&line, 2 * hour)
        };
        assert_eq!(
            no_remark(&unremarked),
            "Item #3 \"item 3\", work W3: has questions the architect has written no remark on: version 2 of bench (10m \
             00s), version 1 of scope (1h 00m): `wf-agents show 3 questions` gives them."
        );
        unremarked.truncate(1);
        assert_eq!(
            no_remark(&unremarked),
            "Item #3 \"item 3\", work W3: has a question the architect has written no remark on: version 2 of bench (10m \
             00s): `wf-agents show 3 questions` gives it."
        );
        let paused = item(4, false, &[], &[]).work.now;
        let unexplained = Line::Unexplained {
            of: of(4),
            since: hour,
            now: paused,
        };
        assert!(
            heed(&unexplained, 3 * hour)
                .starts_with("Item #4 \"item 4\", work W4: the owner paused it 2h 00m ago and said no reason: "),
            "{}",
            heed(&unexplained, 3 * hour)
        );
        let slots = Line::Slots {
            since: hour,
            slots: 16,
            free: 11,
            items: 121,
        };
        assert_eq!(
            heed(&slots, 2 * hour),
            "11 of 16 slots are free while 121 items could be let on, the first of them for 1h 00m (`wf-agents \
             candidates` lists them)."
        );
        let root = Line::Roots {
            since: hour,
            items: vec![
                web::attention::Rooted {
                    of: of(5),
                    ended: false,
                    since: hour,
                },
                web::attention::Rooted {
                    of: of(6),
                    ended: true,
                    since: 2 * hour,
                },
            ],
            more: 3,
            others: vec![7, 8, 9],
        };
        assert_eq!(
            heed(&root, 26 * hour),
            "Items stand at a root of the tree, no deliverable and with no parent of their own project: item #5 \"item \
             5\" for 1d 01h; item #6 \"item 6\" (ended) for 1d 00h. 3 more are not said whole: #7, #8, #9. An item \
             that has not ended needs a parent of its own project that has not ended; give each a parent with \
             `wf-agents change PARENT:depends-on=N`, PARENT an item of the same project."
        );
        // Past the numbers the line names, it says how many there are, and that they come as these are given a parent.
        let many = Line::Roots {
            since: hour,
            items: vec![],
            more: 130,
            others: (7..107).collect(),
        };
        let said = heed(&many, 2 * hour);
        assert!(
            said.contains(" 130 more are not said whole: #7, #8, ")
                && said.contains(", #105, #106, and 30 more, which come as these are given a parent."),
            "{said}"
        );
        let answer = Attention {
            whole: true,
            lines: vec![root],
            left_out: 2,
            mark: "1.2.1".to_string(),
            again: 5 * minute,
        };
        let said = attention(&answer, 26 * hour);
        assert_eq!(
            said.lines().next(),
            Some(
                "Everything that stands to be handled, most pressing first, given again every 5m 00s until it is gone:"
            )
        );
        assert!(
            said.ends_with("And 2 more, given at once from this mark.\nNext: wf-agents wait --since 1.2.1"),
            "{said}"
        );
    }

    #[test]
    fn a_work_waiting_for_items_is_said_to_wait_for_them_to_merge() {
        let items = Waited::Items { items: vec![5, 7] };
        assert_eq!(
            waited(&items, Fit::Whole),
            "the items it depends on to merge: #5 and #7"
        );
    }

    // The engine's wait before a round is tried again is said with the time it is until and how many times in a row, and,
    // where the host only kept the round's act from running for now, what kept it.
    #[test]
    fn the_engines_wait_before_a_round_is_said_with_what_kept_the_host_where_the_host_did() {
        use web::works::Obstacle;
        let wait = |obstacle| {
            called(
                &Call::Wait {
                    until: 1_700_000_000_000,
                    failed: 3,
                    obstacle,
                },
                Fit::Whole,
            )
        };
        let until = utc(1_700_000_000_000);
        assert_eq!(
            wait(None),
            format!(
                "the engine's wait until {until}, before the round that failed in passing (3 in a row) is tried again"
            )
        );
        for (obstacle, why) in [
            (Obstacle::Limit, "GitHub's limit on its requests"),
            (Obstacle::Fault, "GitHub failed"),
            (Obstacle::NoRunner, "no machine took the run"),
            (Obstacle::Network, "the network failed"),
        ] {
            assert_eq!(
                wait(Some(obstacle)),
                format!(
                    "the engine's wait until {until}, before the round the host kept from running is tried again: {why} (3 in a row)"
                )
            );
        }
    }

    // A call the host could not carry out for now is said with the time its wait is until, how many times in a row it
    // was held and what kept the host, and a call not held as it was.
    #[test]
    fn a_call_held_is_said_with_the_time_of_its_wait_and_what_kept_the_host() {
        let call = |held| Waited::Call {
            call: 2,
            who: None,
            what: Call::Tool {
                name: "run_tests".to_string(),
                input: "x".to_string(),
            },
            made: 1,
            at: None,
            queued_for: None,
            machine: None,
            held,
        };
        let held = |obstacle| {
            Some(web::works::HeldCall {
                until: 1_700_000_000_000,
                failed: 2,
                obstacle,
            })
        };
        let said = |obstacle| waited(&call(held(obstacle)), Fit::Whole);
        let until = utc(1_700_000_000_000);
        assert_eq!(
            said(web::works::Obstacle::Limit),
            format!(
                "call 2, the tool run_tests on \"x\", held until {until} (2 in a row): GitHub's limit on its requests"
            )
        );
        assert!(said(web::works::Obstacle::Fault).ends_with(": GitHub failed"));
        assert!(said(web::works::Obstacle::NoRunner).ends_with(": no machine took the run"));
        assert!(said(web::works::Obstacle::Network).ends_with(": the network failed"));
        assert_eq!(waited(&call(None), Fit::Whole), "call 2, the tool run_tests on \"x\"");
        // A call that waits for its turn on a machine says which and since when.
        let waits = Waited::Call {
            call: 2,
            who: None,
            what: Call::Tool {
                name: "run_tests".to_string(),
                input: "x".to_string(),
            },
            made: 1,
            at: None,
            queued_for: None,
            machine: Some(web::works::MachineWait {
                machine: "14900k".to_string(),
                since: 1_700_000_000_000,
                behind: Some(33),
            }),
            held: None,
        };
        assert_eq!(
            waited(&waits, Fit::Whole),
            format!(
                "call 2, the tool run_tests on \"x\", waiting since {until} for its turn on the machine 14900k, where \
                 one measurement runs at a time, behind work W33"
            )
        );
    }

    // A dependency on a cancelled item holds nothing, and the words for it say so; one on an item that has not ended
    // is waited for.
    #[test]
    fn an_item_that_comes_to_depend_on_a_cancelled_one_is_said_not_to_wait_for_it() {
        let mut cancelled = item(1, false, &[], &[]);
        cancelled.work.now = Now::Cancelled { time: None };
        let some = items(vec![cancelled, item(2, false, &[], &[]), item(3, false, &[1, 2], &[])]);
        let asked = [
            ChangeAsked::DependsOn { item: 3, on: 1 },
            ChangeAsked::DependsOn { item: 3, on: 2 },
        ];
        assert_eq!(
            changed(&asked, &[true, true], Some(&some)),
            "#3 depends on #1, which is cancelled: its work does not wait for it.\n#3 depends on #2: its work waits \
             for it to merge."
        );
    }

    #[test]
    fn a_list_gives_at_most_a_hundred_items_and_says_how_to_see_the_rest() {
        let many = items((1..=105).map(|n| item(n, false, &[], &[])).collect());
        let said = list(&many, &Listing::default(), 0);
        let lines: Vec<&str> = said.lines().collect();
        // The count of every item comes first, then each of the hundred, then what is left out.
        assert_eq!(lines.len(), LISTED + 2);
        assert_eq!(lines[0], "script: 105 not ended (105 halted).");
        assert_eq!(lines[LISTED + 1], "And 5 more: wf-agents list --from 101");
        let from = Listing {
            from: Some(101),
            ..Listing::default()
        };
        let rest = list(&many, &from, 0);
        // Which items are given from changes no count.
        assert_eq!(rest.lines().next(), Some("script: 105 not ended (105 halted)."));
        assert_eq!(rest.lines().count(), 6);
        assert!(rest.lines().nth(1).unwrap().starts_with("#101 "), "{rest}");
    }

    #[test]
    fn a_list_by_tag_gives_the_items_that_carry_it_and_says_what_one_waits_for() {
        // The engine says which items the work waits for; the list says what the engine says.
        let mut waiting = item(2, false, &[1], &["page"]);
        waiting.work.now = Now::Waits {
            at: "S1".to_string(),
            on: vec![Waited::Items { items: vec![1] }],
        };
        let some = items(vec![item(1, false, &[], &[]), waiting, item(3, true, &[], &["page"])]);
        let page = |all: bool| Listing {
            tag: Some("page".to_string()),
            project: None,
            from: None,
            all,
            followed: false,
        };
        // What ended is left out, and counted, unless all are asked for.
        assert_eq!(
            list(&some, &page(false), 0),
            "script: 1 not ended (1 halted).\n#2 (project script) \"item 2\" at level 1, W2 on trial, after #1, tagged \
             page: waits at S1 for the items it depends on to merge: #1 (nothing has happened yet)\nAnd 1 item that \
             ended, merged or cancelled: wf-agents list --tag page --all"
        );
        assert_eq!(
            list(&some, &page(true), 0),
            "script: 1 not ended (1 halted); 1 merged.\n#2 (project script) \"item 2\" at level 1, W2 on trial, after \
             #1, tagged page: waits at S1 for the items it depends on to merge: #1 (nothing has happened yet)\n#3 \
             (project script) \"item 3\" at level 1, W3 on trial, tagged page: merged (nothing has happened yet)"
        );
        let none = Listing {
            tag: Some("none".to_string()),
            ..Listing::default()
        };
        assert_eq!(
            list(&some, &none, 0),
            "No item that has not ended carries the tag none."
        );
        // A list of none that has not ended still says how many ended.
        let ended = items(vec![item(3, true, &[], &[])]);
        assert_eq!(
            list(&ended, &Listing::default(), 0),
            "script: 0 not ended.\nNo item that has not ended.\nAnd 1 item that ended, merged or cancelled: wf-agents \
             list --all"
        );
    }

    // The items the owner follows are given with how many areas are new in each, those that ended among them, and an item
    // that is not followed is left out; the others say nothing of it.
    #[test]
    fn a_list_of_the_followed_gives_the_items_that_ended_too_and_says_how_much_is_new_in_each() {
        let mut ended = item(1, true, &[], &[]);
        ended.work.followed = true;
        let mut open = item(2, false, &[], &[]);
        open.work.followed = true;
        open.work.news = vec![
            Region::Reply {
                block: "plan_words".to_string(),
                at: 7,
                version: 2,
            },
            Region::Section {
                block: "plan".to_string(),
                read: None,
            },
        ];
        let other = item(3, false, &[], &[]);
        let some = items(vec![ended, open, other]);
        let followed = Listing {
            followed: true,
            ..Listing::default()
        };
        let said = list(&some, &followed, 0);
        let lines: Vec<&str> = said.lines().collect();
        assert_eq!(lines.len(), 3, "{said}");
        assert_eq!(lines[0], "script: 1 not ended (1 halted); 1 merged.");
        assert!(
            lines[1].starts_with("#1 ") && lines[1].contains(", followed: merged"),
            "{said}"
        );
        assert!(
            lines[2].starts_with("#2 ") && lines[2].contains(", followed with 2 new: "),
            "{said}"
        );
        // A list of everything not ended says nothing of what is followed: it is for what the works do.
        let all = list(&some, &Listing::default(), 0);
        assert_eq!(all.lines().count(), 4, "{all}");
        assert!(!all.contains("followed"), "{all}");
        let none = list(&items(vec![item(3, false, &[], &[])]), &followed, 0);
        assert_eq!(none, "No item that is followed.");
    }

    // What `show` says of the follow is bounded: it names at most NEWS_SHOWN areas and counts the rest, however many a
    // work holds.
    #[test]
    fn show_says_whether_the_item_is_followed_and_names_the_areas_that_are_new_up_to_a_bound() {
        let mut page = work(0, 0, 0, 0, 0);
        assert!(show(&page, 0).contains("\nFollowed: no.\n"));
        page.summary.followed = true;
        assert!(show(&page, 0).contains("\nFollowed: yes, and nothing is new.\n"));
        // A reply is named by its version's number among its block's versions, not by the place of the entry that wrote it.
        page.summary.news = vec![Region::Reply {
            block: "plan_words".to_string(),
            at: 14,
            version: 3,
        }];
        let shown = show(&page, 0);
        assert!(
            shown.contains("\nFollowed: yes, and 1 area is new (clear with `wf-agents clear 1`):\n  reply in plan_words, version 3\n"),
            "{shown}"
        );
        assert!(!shown.contains("place 14"), "{shown}");
        // A message of the architect in the item's talk is named by its number there.
        page.summary.news.push(Region::Talk { n: 3 });
        let shown = show(&page, 0);
        assert!(
            shown.contains("\n  reply in plan_words, version 3\n  message 3 of the architect in the item's talk\n"),
            "{shown}"
        );
        page.summary.news = (0..NEWS_SHOWN + 7)
            .map(|n| Region::Section {
                block: format!("block{n}"),
                read: None,
            })
            .collect();
        let long = show(&page, 0);
        let named = long.lines().filter(|l| l.starts_with("  section block")).count();
        assert_eq!(named, NEWS_SHOWN, "{long}");
        assert!(long.contains("\n  and 7 more\n"), "{long}");
        // The bound is on what is named: a hundred times as many areas make no longer a text.
        page.summary.news = (0..NEWS_SHOWN * 100)
            .map(|n| Region::Section {
                block: format!("block{n}"),
                read: None,
            })
            .collect();
        assert_eq!(show(&page, 0).lines().count(), long.lines().count());
    }

    #[test]
    fn a_list_says_each_items_project_and_an_item_kept_before_projects_as_none() {
        let mut other = item(1, false, &[], &[]);
        other.project = Some("wf-agents".to_string());
        let mut kept = item(2, false, &[], &[]);
        kept.project = None;
        let said = list(&items(vec![other, kept]), &Listing::default(), 0);
        let lines: Vec<&str> = said.lines().collect();
        // Each project is counted on a line of its own, the one that names none first.
        assert_eq!(lines[0], "no project: 1 not ended (1 halted).");
        assert_eq!(lines[1], "wf-agents: 1 not ended (1 halted).");
        assert!(
            lines[2].starts_with("#1 (project wf-agents) \"item 1\" at level 1, W1 on trial: "),
            "{said}"
        );
        assert!(
            lines[3].starts_with("#2 (no project) \"item 2\" at level 1, W2 on trial: "),
            "{said}"
        );
    }

    // Every command that lists items begins each line of an item with its number and its project, as one function
    // writes them, so that items of several projects are told apart in a list that holds them together.
    #[test]
    fn every_command_that_lists_items_says_the_project_of_each_item() {
        use web::plan::{Candidate, Hit, PlanLine};
        let row = |item: u64, project: Option<&str>| Row {
            item,
            work: item,
            title: format!("item {item}"),
            level: Some("1".to_string()),
            project: project.map(str::to_string),
            tags: Vec::new(),
            standing: Standing::Paused,
        };
        let projects = [Some("alpha"), None];
        let mut said: Vec<(&str, String)> = Vec::new();

        let mut listed = vec![item(1, false, &[], &[]), item(2, false, &[], &[])];
        listed[0].project = Some("alpha".to_string());
        listed[1].project = None;
        said.push(("list", list(&items(listed), &Listing::default(), 0)));

        let candidates = Candidates {
            slots: 3,
            taken: 1,
            total: 2,
            waiting: 0,
            rows: (1..=2)
                .map(|n| Candidate {
                    row: row(n, projects[n as usize - 1]),
                    started: false,
                    waited_by: 0,
                })
                .collect(),
        };
        said.push(("candidates", candidates_said(&candidates)));

        let hits = Hits {
            hits: (1..=2)
                .map(|n| Hit {
                    item: n,
                    title: format!("item {n}"),
                    project: projects[n as usize - 1].map(str::to_string),
                    field: Field::Title,
                    snippet: "item".to_string(),
                    again: 0,
                })
                .collect(),
            more: 0,
        };
        said.push(("search", hits_said(&hits, "item")));

        // Each change at a time of its own, so that each is a line of its own.
        let line = |n: u64, time: u64, what: PlanChange| PlanLine {
            item: n,
            title: format!("item {n}"),
            project: projects[n as usize - 1].map(str::to_string),
            time,
            why: None,
            what,
        };
        let changes = PlanChanges {
            lines: vec![
                line(
                    1,
                    1,
                    PlanChange::Added {
                        level: Some("1".to_string()),
                        depends_on: Vec::new(),
                        tags: Vec::new(),
                    },
                ),
                line(
                    2,
                    2,
                    PlanChange::Changed {
                        change: ItemChanged::Tagged {
                            tag: "page".to_string(),
                        },
                    },
                ),
                line(1, 3, PlanChange::Cancelled),
                line(2, 4, PlanChange::Reopened),
            ],
            left_out: 0,
            mark: "2".to_string(),
        };
        said.push(("changes", plan_changes(&changes, false)));

        let graph = Graph {
            item: row(1, projects[0]),
            up: Vec::new(),
            down: vec![Node {
                row: row(2, projects[1]),
                main: true,
                again: false,
                next: Vec::new(),
                beyond: 0,
            }],
            left_out: 0,
        };
        said.push(("graph", graph_said(&graph, 3, None)));

        for (command, said) in said {
            let items: Vec<&str> = said
                .lines()
                .map(str::trim_start)
                .filter(|l| l.starts_with('#') || l.contains(": #"))
                .collect();
            assert!(!items.is_empty(), "{command} said no item: {said}");
            for line in items {
                let has = line.contains("(project alpha)") || line.contains("(no project)");
                assert!(has, "{command} left the project out of {line:?}");
            }
        }
        // Each is written as `#n (project p)`, the project of an item kept before projects as none.
        assert_eq!(item_ref(7, Some("alpha")), "#7 (project alpha)");
        assert_eq!(item_ref(7, None), "#7 (no project)");
    }

    #[test]
    fn a_list_and_a_show_say_when_something_last_happened_to_the_work_and_a_show_says_its_pull_request() {
        let hour = 3_600_000;
        let mut stood = item(1, false, &[], &[]);
        stood.work.last = Some(hour);
        let said = list(
            &items(vec![stood, item(2, false, &[], &[])]),
            &Listing::default(),
            3 * hour,
        );
        let lines: Vec<&str> = said.lines().collect();
        assert!(lines[1].ends_with(" (last happened 2h 00m ago)"), "{said}");
        assert!(lines[2].ends_with(" (nothing has happened yet)"), "{said}");

        let mut page = work(0, 0, 0, 0, 0);
        page.summary.last = Some(hour);
        page.summary.pull = Some(web::works::Pull {
            number: 7,
            url: "https://example.test/pull/7".to_string(),
        });
        let shown = show(&page, 3 * hour);
        let lines: Vec<&str> = shown.lines().collect();
        assert!(
            lines.contains(&"Last happened: 1970-01-01 01:00 UTC, 2h 00m ago."),
            "{shown}"
        );
        assert!(
            lines.contains(&"Pull request: 7, https://example.test/pull/7."),
            "{shown}"
        );
        let bare = show(&work(0, 0, 0, 0, 0), 3 * hour);
        assert!(bare.lines().any(|l| l == "Last happened: nothing yet."), "{bare}");
        assert!(bare.lines().any(|l| l == "Pull request: none."), "{bare}");
    }

    // A wait every work shares that holds nothing any more is said whole in the past, as the engine's check found it
    // well, with nothing to mend: no part of it says the command line cannot run, or that the owner is to do anything.
    #[test]
    fn a_wait_every_work_shares_that_holds_nothing_any_more_is_said_whole_in_the_past() {
        let hour = 3_600_000;
        let outage = Outage {
            service: web::works::Service::Agents,
            failure: Failure::CannotRun,
            why: "Not logged in".to_string(),
            work: 1,
            run: 2,
            round: 1,
            since: hour,
            checked: Some(Checked {
                at: 2 * hour,
                taken: 1,
                found: Found::Well,
            }),
            until: Until::Well { at: 2 * hour },
            holds: false,
            first: None,
            may_move: false,
            unchecked: false,
        };
        let line = Line::Agents {
            since: hour,
            outage,
            mend: Some("Choose an account on the Settings view.".to_string()),
        };
        assert_eq!(
            heed(&line, 3 * hour),
            "The agents' command line could not run from 1970-01-01 01:00 UTC. The engine's check at 1970-01-01 02:00 \
             UTC found it well. Round 1 of run 2 of W1 met it. Not logged in."
        );
    }

    /// A work of the trial flow with this many runs, new sessions and changes of its item, and this many questions, the
    /// first `open` of them not answered.
    fn work(runs: u64, sessions: u64, changes: u64, questions: u64, open: u64) -> WorkPage {
        let item = item(1, false, &[], &[]);
        let mut history = item.history;
        history.changes = (1..=changes)
            .map(|n| web::works::ItemChange {
                time: n * 10,
                why: None,
                by: (n % 2 == 0).then(|| work::Actor::Session("architect".to_string())),
                what: ItemChanged::Tagged { tag: format!("t{n}") },
            })
            .collect();
        let mut steps: Vec<Step> = (1..=runs)
            .map(|n| {
                Step::Run(Run {
                    run: n,
                    cell: "plan".to_string(),
                    at: n,
                    time: n,
                    because: Vec::new(),
                    basis: Vec::new(),
                    rounds: Vec::new(),
                    calls: Vec::new(),
                    end: None,
                    spent: Spent::default(),
                })
            })
            .collect();
        steps.extend((1..=sessions).map(|n| Step::Session {
            at: n,
            time: n,
            line: "engineer".to_string(),
            why: SessionWhy::Owner,
        }));
        let questions = (1..=questions)
            .map(|n| QuestionPage {
                name: format!("q{n:03}"),
                cell: "plan".to_string(),
                version: Some(n),
                engine: false,
                waits: true,
                withdrawn: None,
                ask: Some(format!("Which way, {n}?")),
                options: Vec::new(),
                recommends: None,
                answer: (n > open).then_some(web::works::AnswerPage {
                    option: 1,
                    at: n,
                    why: None,
                }),
                remark: None,
                skipped: None,
            })
            .collect();
        WorkPage {
            summary: item.work,
            title: item.title,
            level: item.level,
            project: item.project,
            tags: Vec::new(),
            history,
            dependencies: web::works::Dependencies {
                on: Vec::new(),
                by: Vec::new(),
            },
            outline: web::view::OutlineView {
                kept: true,
                cells: Vec::new(),
                lines: Vec::new(),
                groups: Vec::new(),
                card: Vec::new(),
            },
            flow: Some(web::view::Flow {
                name: "trial".to_string(),
                limits: web::view::Limits {
                    runs: 3,
                    returns: 3,
                    calls: 3,
                },
                lines: Vec::new(),
                tests: Vec::new(),
                tools: Vec::new(),
                groups: Vec::new(),
                card: Vec::new(),
                every_agent: web::view::EveryAgent::default(),
                cells: Vec::new(),
                blocks: Vec::new(),
            }),
            cells: Vec::new(),
            blocks: Vec::new(),
            steps,
            questions,
            speaking: Vec::new(),
        }
    }

    // What a work grows by, its item's history, its questions, its runs and its sessions, is shown at most ten of each,
    // with how many more there are and the command that gives them, so that a work a thousand runs long shows in as
    // many lines as one of twenty.
    // A session begun because what a new one would begin with changed says so, and says the tokens of context of the
    // session it left only where one was told. Milliseconds; the one test of these words.
    #[test]
    fn a_session_begun_for_a_changed_prompt_or_form_says_the_context_it_left_only_where_one_was_told() {
        let changed = "a new one, the rules or the form of return its agents are given having changed since it began";
        assert_eq!(
            session_why(&SessionWhy::Changed { context: Some(86_953) }),
            format!("{changed}, the session it left holding 86953 tokens of context")
        );
        assert_eq!(session_why(&SessionWhy::Changed { context: None }), changed);
    }

    #[test]
    fn a_work_is_shown_in_as_many_lines_however_long_it_grows_and_says_what_it_left_out_and_how_to_see_it() {
        let shown = show(&work(25, 13, 12, 14, 12), 0);
        let lines: Vec<&str> = shown.lines().collect();
        let runs: Vec<&str> = lines.iter().copied().filter(|l| l.starts_with("  run ")).collect();
        assert_eq!(runs.len(), SHOWN, "{shown}");
        assert!(runs[0].starts_with("  run 16 of plan: ") && runs[9].starts_with("  run 25 of plan: "));
        assert!(lines.contains(&"  And 15 earlier: wf-agents show 1 runs"), "{shown}");
        // The latest of the item's history: the third change on.
        let history = format!(
            "; changed since:\n  And 2 earlier: wf-agents show 1 history\n  {}: tagged t3\n",
            utc(30)
        );
        assert!(shown.contains(&history), "{shown}");
        let sessions = lines.iter().filter(|l| l.starts_with("  engineer at ")).count();
        assert_eq!(sessions, SHOWN, "{shown}");
        assert!(lines.contains(&"  And 3 earlier: wf-agents show 1 sessions"), "{shown}");
        // The questions not answered come first: of the twelve, ten are shown, and the four left out are said with how
        // many of them are not answered.
        let asked = lines.iter().filter(|l| l.contains(": Which way, ")).count();
        assert_eq!(asked, SHOWN, "{shown}");
        assert!(
            lines.contains(&"  q001 (of plan, version 1, waits): Which way, 1?"),
            "{shown}"
        );
        assert!(
            !shown.contains("Which way, 13?"),
            "an answered one is left out first: {shown}"
        );
        assert!(
            lines.contains(&"  And 4 more, 2 of them not answered: wf-agents show 1 questions"),
            "{shown}"
        );
        let long = show(&work(1000, 400, 300, 200, 150), 0);
        assert_eq!(long.lines().count(), lines.len(), "{long}");
        assert!(long.contains("  And 990 earlier: wf-agents show 1 runs\n"), "{long}");
        assert!(long.contains("  And 390 earlier: wf-agents show 1 sessions"), "{long}");
        assert!(long.contains("  And 190 more, 140 of them not answered: wf-agents show 1 questions"));
        // Fewer than the bound are each shown, and nothing is said of more.
        let few = show(&work(3, 3, 0, 1, 1), 0);
        assert_eq!(
            few.lines().filter(|l| l.starts_with("  engineer at ")).count(),
            3,
            "{few}"
        );
        assert_eq!(few.lines().filter(|l| l.starts_with("  run ")).count(), 3, "{few}");
        assert!(!few.contains(" earlier: ") && !few.contains(" more"), "{few}");
    }

    /// Question `scope` of version 2 as its page gives it, not answered, with this remark.
    fn scope(remark: Option<web::works::RemarkPage>) -> QuestionPage {
        QuestionPage {
            name: "scope".to_string(),
            cell: "plan".to_string(),
            version: Some(2),
            engine: false,
            waits: true,
            withdrawn: None,
            ask: Some("Which scope?".to_string()),
            options: Vec::new(),
            recommends: None,
            answer: None,
            remark,
            skipped: None,
        }
    }

    /// The remark of this version, written at the start of 1970, saying this.
    fn remark_of(version: Option<u64>, text: &str) -> Option<web::works::RemarkPage> {
        Some(web::works::RemarkPage {
            version,
            at: 0,
            text: text.to_string(),
        })
    }

    /// The lines of a question after what it asks and whether it is answered: those of its remark.
    fn remark_lines(q: &QuestionPage, whole: bool) -> Vec<String> {
        question(q, whole).split_off(2)
    }

    const NONE_YET: &str = "    no remark on it yet: wf-agents remark <work> scope 2 --text TEXT";

    // Reference: `wf-agents help show` and `help remark`: under each question its remark, when it was written and that
    // it is on what was asked before where the question was asked anew since; and that its latest version has none,
    // with how to write one, where it stands unanswered. Fails where a remark on an earlier version is taken for one on
    // the latest, or where an answered question or one no version names is said to want one.
    #[test]
    fn a_question_is_shown_with_its_remark_or_that_its_latest_version_has_none_yet() {
        assert_eq!(remark_lines(&scope(None), false), [NONE_YET]);
        assert_eq!(
            remark_lines(&scope(remark_of(Some(2), "Take 1.")), false),
            ["    remark, 1970-01-01 00:00 UTC: Take 1."]
        );
        for earlier in [Some(1), None] {
            assert_eq!(
                remark_lines(&scope(remark_of(earlier, "Take 1.")), false),
                [
                    "    remark on what was asked before, 1970-01-01 00:00 UTC: Take 1.",
                    NONE_YET
                ]
            );
        }
        // Answered, it wants no remark, and the one it has is shown.
        let answered = |remark| QuestionPage {
            answer: Some(web::works::AnswerPage {
                option: 1,
                at: 5,
                why: None,
            }),
            ..scope(remark)
        };
        assert_eq!(remark_lines(&answered(None), false), Vec::<String>::new());
        assert_eq!(
            remark_lines(&answered(remark_of(Some(2), "Take 1.")), false),
            ["    remark, 1970-01-01 00:00 UTC: Take 1."]
        );
        // No version of its cell's questions names it, so none can be written on it.
        let unnamed = QuestionPage {
            version: None,
            ..scope(None)
        };
        assert_eq!(remark_lines(&unnamed, false), Vec::<String>::new());
    }

    // Reference: principle a-look-brings-back-little: among the rest of a work a remark is one line, cut and saying how
    // to see it whole, however long it is; the questions alone give it whole, line by line. Fails where a remark's
    // length reaches what `show` prints of the work, or where the whole is not given or the cut not said.
    #[test]
    fn a_remark_is_one_line_among_the_rest_of_a_work_and_whole_among_its_questions() {
        let lines = scope(remark_of(Some(2), "Take 1.\n\nIt is short.\n"));
        assert_eq!(
            remark_lines(&lines, false),
            ["    remark, 1970-01-01 00:00 UTC: Take 1. (cut: wf-agents show <work> questions)"]
        );
        assert_eq!(
            remark_lines(&lines, true),
            [
                "    remark, 1970-01-01 00:00 UTC:",
                "      Take 1.",
                "      ",
                "      It is short."
            ]
        );
        let long = scope(remark_of(Some(2), &"字".repeat(5_000)));
        let cut = remark_lines(&long, false);
        assert_eq!(cut.len(), 1);
        assert!(cut[0].chars().count() < 2 * PARAGRAPH, "{}", cut[0].chars().count());
        assert!(
            cut[0].ends_with("… (cut: wf-agents show <work> questions)"),
            "{}",
            cut[0]
        );
        assert!(remark_lines(&long, true).concat().contains(&"字".repeat(5_000)));
        // The part of a work that is its questions gives each remark so.
        let mut page = work(0, 0, 0, 1, 1);
        page.questions[0].remark = remark_of(Some(1), "Take 1.\nIt is short.");
        assert!(
            show_part(&page, Part::Questions, 1).ends_with(":\n      Take 1.\n      It is short."),
            "{}",
            show_part(&page, Part::Questions, 1)
        );
        assert!(show(&page, 0).contains(": Take 1. (cut: wf-agents show <work> questions)\n"));
    }

    // A remark that is kept is said with what it is on.
    #[test]
    fn a_remark_that_is_kept_is_said_with_the_version_and_the_question_it_is_on() {
        let act = Act::Remark {
            question: "scope".to_string(),
            version: 2,
            text: "Take 1.".to_string(),
        };
        assert_eq!(
            done(7, &act, None),
            "The remark on version 2 of the question scope of work W7 is kept."
        );
    }

    // A remark is on a version of a question of a work, and is given its text by one of two ways: the command has no
    // default for any of them. Fails where it is read with one left out, with both texts or with a version that is no
    // number.
    #[test]
    fn a_remark_is_refused_where_it_does_not_say_what_it_is_on_or_what_it_says() {
        use clap::Parser;
        let said = |args: &[&str]| crate::Cli::try_parse_from(["wf-agents"].into_iter().chain(args.iter().copied()));
        assert!(said(&["remark", "7", "scope", "2", "--text", "Take 1."]).is_ok());
        assert!(said(&["remark", "7", "scope", "2", "--file", "remark.md"]).is_ok());
        assert!(said(&["remark", "7", "scope", "2"]).is_err());
        assert!(said(&["remark", "7", "scope", "--text", "Take 1."]).is_err());
        assert!(said(&["remark", "7", "scope", "latest", "--text", "Take 1."]).is_err());
        assert!(said(&["remark", "7", "scope", "2", "--text", "Take 1.", "--file", "remark.md"]).is_err());
    }

    // A round's miss of its session's cache says why: what differed, that the records do not say, or that nothing
    // before the messages differed, which is a fault of wf-agents.
    #[test]
    fn a_round_that_missed_its_cache_says_why_by_what_differed_or_that_it_is_not_known_or_a_fault() {
        let missed = |differs: &[&str], unknown: bool| web::works::Missed {
            read: 1_200,
            held: 34_340,
            differs: differs.iter().map(|part| part.to_string()).collect(),
            unknown,
        };
        assert_eq!(
            missed_said(2, &missed(&["model", "program_tools"], false)),
            "    round 2 missed its session's cache: read 1200 of the 34340 tokens it held; model, program_tools differed from the call before"
        );
        let unknown = missed_said(2, &missed(&[], true));
        assert!(
            unknown.contains("the cause is not known") && !unknown.contains("fault"),
            "{unknown}"
        );
        let fault = missed_said(2, &missed(&[], false));
        assert!(
            fault.ends_with("nothing before the messages differed, a fault of wf-agents"),
            "{fault}"
        );
    }

    // A part given alone comes a hundred entries at a time, from the place asked, each answer saying how to ask for the
    // next.
    #[test]
    fn a_part_of_a_work_is_given_alone_a_hundred_at_a_time_from_the_place_asked() {
        let page = work(250, 0, 0, 0, 0);
        let first = show_part(&page, Part::Runs, 1);
        let lines: Vec<&str> = first.lines().collect();
        assert_eq!(lines[0], "Work W1, its runs, 1 to 100 of 250:");
        assert_eq!(lines.len(), LISTED + 2);
        assert!(lines[1].starts_with("  run 1 of plan: ") && lines[LISTED].starts_with("  run 100 of plan: "));
        assert_eq!(lines[LISTED + 1], "And 150 more: wf-agents show 1 runs --from 101");
        let last = show_part(&page, Part::Runs, 201);
        assert!(
            last.starts_with("Work W1, its runs, 201 to 250 of 250:\n  run 201 of plan: "),
            "{last}"
        );
        assert_eq!(last.lines().count(), 51, "the last answer says nothing more: {last}");
        assert_eq!(
            show_part(&page, Part::Runs, 251),
            "Work W1, its runs: 250, fewer than 251."
        );
        assert_eq!(show_part(&page, Part::Sessions, 1), "Work W1, its sessions: none.");
    }

    // What happened to an item is one history in the order it happened: the changes made to it, and the cancels and
    // reopens of its work.
    #[test]
    fn an_items_history_holds_its_changes_cancels_and_reopens_in_the_order_they_happened() {
        let mut page = work(0, 0, 2, 0, 0);
        page.steps.push(Step::Cancelled {
            at: 1,
            time: 15,
            why: None,
            actor: Some(work::Actor::Session("assistant".to_string())),
        });
        page.steps.push(Step::Reopened {
            at: 2,
            time: 25,
            why: "Wanted after all.".to_string(),
            actor: Some(work::Actor::Owner),
        });
        page.steps.push(Step::Paused {
            at: 3,
            time: 17,
            by: Pauser::Owner,
            why: Some("Wait for the review.".to_string()),
            actor: None,
        });
        let said = show_part(&page, Part::History, 1);
        let lines = [
            "Work W1, what happened to its item, 1 to 5 of 5:".to_string(),
            format!("  {}: tagged t1, by someone who was not kept", utc(10)),
            format!("  {}: cancelled, by the session assistant, no reason being given", utc(15)),
            format!(
                "  {}: paused, by someone who was not kept, because \"Wait for the review.\"",
                utc(17)
            ),
            format!("  {}: tagged t2, by the session architect", utc(20)),
            format!("  {}: reopened, by the owner, because \"Wanted after all.\"", utc(25)),
        ];
        assert_eq!(said, lines.join("\n"));
        assert!(show(&page, 0).contains("; changed since:\n"));
        assert!(show(&work(0, 0, 0, 0, 0), 0).contains(", and has not changed.\nCells:\n"));
    }

    // The item's own text is what the owner wrote in a block people write, as the flow declares them: never the owner's
    // words to a cell or an answer, which the owner wrote as well, nor what a cell or the outside wrote.
    #[test]
    fn the_item_s_own_text_is_what_the_owner_wrote_in_the_blocks_people_write() {
        use web::view::{Block as Declared, ReadBy, WrittenBy};
        use web::works::{Block, Version};

        let declared = |name: &str, people: bool, outside: Option<&str>| Declared {
            name: name.to_string(),
            values: None,
            default: None,
            what: None,
            writes: Vec::new(),
            written_by: WrittenBy {
                cells: Vec::new(),
                people,
                note: false,
                outside: outside.map(str::to_string),
                changed_by: None,
            },
            read_by: ReadBy {
                cells: Vec::new(),
                conditions: Vec::new(),
                tests: Vec::new(),
                shown: false,
            },
        };
        let written = |name: &str, at: u64, by: Writer| Block {
            name: name.to_string(),
            versions: vec![Version {
                at,
                number: 1,
                time: at,
                by,
                meaning: Some(1),
                value: None,
                said_to: None,
                chars: 5,
                empty: false,
                reply: false,
                read: false,
            }],
        };
        let mut page = work(0, 0, 0, 0, 0);
        page.flow.as_mut().expect("a work going on has its flow").blocks = vec![
            declared("request", true, None),
            declared("plan_words", false, Some("words")),
            declared("plan_questions", false, Some("answer")),
            declared("main", false, Some("main")),
        ];
        page.blocks = vec![
            written("request", 1, Writer::Owner),
            written("plan_words", 2, Writer::Owner),
            written("plan_questions", 3, Writer::Owner),
            written("main", 4, Writer::Outside),
        ];
        assert_eq!(texts_of(&page, None), Ok(vec![("request".to_string(), 1)]));
        // A work that ended is given no flow: its item's text is what the card of its version shows.
        page.flow = None;
        page.outline.card = vec!["request".to_string()];
        assert_eq!(texts_of(&page, None), Ok(vec![("request".to_string(), 1)]));
    }

    #[test]
    fn a_text_in_short_is_each_sections_heading_and_first_paragraph_cut() {
        let long = "word ".repeat(100);
        let text = format!("Before any heading.\n\n# One\nFirst of one.\n\nSecond of one.\n## Two\n{long}\n");
        let said = short(&text);
        assert!(said.cut);
        assert_eq!(
            said.lines[..4],
            ["Before any heading.", "# One", "First of one.", "## Two"]
        );
        assert_eq!(said.lines[4].chars().count(), PARAGRAPH + 1);
        assert!(said.lines[4].ends_with('…'));
        let whole = short("Only this.");
        assert_eq!((whole.lines, whole.cut), (vec!["Only this.".to_string()], false));
    }

    #[test]
    fn a_change_is_read_as_item_kind_and_value_and_a_wrong_one_is_refused_saying_how() {
        let given: Vec<String> = [
            "12:title=Parse: the header",
            "#3:depends-on=#9",
            "4:cancel",
            "4:reopen",
            "5:tag=a",
            "#6:merged-outside=559",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(
            changes(&given),
            Ok(vec![
                ChangeAsked::Title {
                    item: 12,
                    title: "Parse: the header".to_string()
                },
                ChangeAsked::DependsOn { item: 3, on: 9 },
                ChangeAsked::Cancel { item: 4 },
                ChangeAsked::Reopen { item: 4 },
                ChangeAsked::Tag {
                    item: 5,
                    tag: "a".to_string()
                },
                ChangeAsked::MergedOutside { item: 6, pull: 559 },
            ])
        );
        for wrong in [
            "3:merged-outside",
            "3:merged-outside=x",
            "3:merged-outside=#559",
            "title=x",
            "x:title=y",
            "3:depends-on=x",
            "3:cancel=now",
            "3:title",
            "3:frob",
        ] {
            let refused = changes(&[wrong.to_string()]).expect_err(wrong);
            assert!(
                refused.contains("A change is ITEM:KIND or ITEM:KIND=VALUE"),
                "{refused}"
            );
        }
    }

    #[test]
    fn what_an_item_continues_is_given_by_two_flags_and_changed_by_three_kinds() {
        assert_eq!(continues(None, None), None);
        assert_eq!(
            continues(Some("old".to_string()), None),
            Some(Continues::Branch {
                name: "old".to_string()
            })
        );
        assert_eq!(continues(None, Some(226)), Some(Continues::Pull { number: 226 }));
        let given: Vec<String> = [
            "3:continue-branch=work-226-0a1b2c3d",
            "#4:continue-pull=226",
            "5:no-longer-continues",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(
            changes(&given),
            Ok(vec![
                ChangeAsked::Continues {
                    item: 3,
                    continues: Some(Continues::Branch {
                        name: "work-226-0a1b2c3d".to_string()
                    })
                },
                ChangeAsked::Continues {
                    item: 4,
                    continues: Some(Continues::Pull { number: 226 })
                },
                ChangeAsked::Continues {
                    item: 5,
                    continues: None
                },
            ])
        );
        for wrong in [
            "3:continue-branch",
            "3:continue-pull=x",
            "3:continue-pull",
            "3:no-longer-continues=x",
        ] {
            let refused = changes(&[wrong.to_string()]).expect_err(wrong);
            assert!(
                refused.contains("A change is ITEM:KIND or ITEM:KIND=VALUE"),
                "{refused}"
            );
        }
    }

    #[test]
    fn an_item_that_continues_something_says_so_where_it_is_listed_and_where_its_history_is_told() {
        let continuing = Some(Continues::Pull { number: 226 });
        let mut history = item(1, false, &[], &[]).history;
        assert!(!added(&history, true).contains("continuing"));
        history.first.continues = continuing.clone();
        assert!(
            added(&history, true).contains(", continuing pull request 226"),
            "{}",
            added(&history, true)
        );
        assert_eq!(
            item_changed(&ItemChanged::Continues {
                continues: Some(Continues::Branch {
                    name: "old".to_string()
                })
            }),
            "came to continue the branch old"
        );
        assert_eq!(
            item_changed(&ItemChanged::Continues { continues: None }),
            "no longer continues anything"
        );
    }

    #[test]
    fn the_system_lists_at_most_its_limit_of_what_went_past_its_lines_and_says_how_to_see_the_rest() {
        let line = web::works::Line {
            value: 25_000,
            samples: 19,
            scope: web::works::Scope::Cell,
        };
        let time = Against {
            value: 100_000,
            line,
            past: true,
        };
        let past = |n: u64| Past::Round {
            work: n,
            item: n,
            cell: "I1".to_string(),
            run: 1,
            round: 1,
            ended: 0,
            judged: web::works::Judged {
                cost: None,
                time: Some(time),
            },
        };
        let system = System {
            now: 0,
            from: Some(0),
            spent: Spent::default(),
            pinged: Spent::default(),
            weeks: Vec::new(),
            by_project: Vec::new(),
            by_cell: Vec::new(),
            by_model: Vec::new(),
            by_work: Vec::new(),
            merged: Vec::new(),
            cancelled: Vec::new(),
            added: Vec::new(),
            sent_back: Vec::new(),
            failed: Vec::new(),
            past: (1..=12).map(past).collect(),
            under_way: Vec::new(),
            tests: Vec::new(),
            left_behind: Vec::new(),
            short_of_time: Vec::new(),
            stopping: None,
            red_main: Vec::new(),
            nightly_unknown: Vec::new(),
            unread_main: Vec::new(),
            outside_main: Vec::new(),
            waited: WaitedFor::default(),
        };
        let said = system_said(&system, &[], 7, 10);
        let lines: Vec<&str> = said.lines().collect();
        assert_eq!(lines.len(), 14, "{said}");
        assert_eq!(lines[1], "Past the lines of their history, the latest first:");
        assert_eq!(
            lines[2],
            "  W1 of #1, round 1 of run 1 of I1, ended 1970-01-01 00:00 UTC: took 1m 40s, past the line of 25s that 19 \
             rounds of its cell give"
        );
        assert_eq!(lines[12], "  And 2 more: wf-agents system --days 7 --limit 12");
        assert_eq!(lines[13], "Nothing is under way.");
    }

    // A project whose main's head the engine could not read is said with since when and why, in the report as on the
    // page; one whose head is read is said nothing of.
    #[test]
    fn a_head_of_main_the_engine_could_not_read_is_said_with_since_when_and_why() {
        let system = |unread_main: Vec<web::system::UnreadMain>| System {
            now: 0,
            from: Some(0),
            spent: Spent::default(),
            pinged: Spent::default(),
            weeks: Vec::new(),
            by_project: Vec::new(),
            by_cell: Vec::new(),
            by_model: Vec::new(),
            by_work: Vec::new(),
            merged: Vec::new(),
            cancelled: Vec::new(),
            added: Vec::new(),
            sent_back: Vec::new(),
            failed: Vec::new(),
            past: Vec::new(),
            under_way: Vec::new(),
            tests: Vec::new(),
            left_behind: Vec::new(),
            short_of_time: Vec::new(),
            stopping: None,
            red_main: Vec::new(),
            nightly_unknown: Vec::new(),
            unread_main,
            outside_main: Vec::new(),
            waited: WaitedFor::default(),
        };
        let unread = web::system::UnreadMain {
            project: "Firn-wf".to_string(),
            since: 3_600_000,
            why: "GitHub answered 502".to_string(),
        };
        let said = system_said(&system(vec![unread]), &[], 7, 10);
        assert!(
            said.contains(
                "The head of the main branch of Firn-wf could not be read since 1970-01-01 01:00 UTC: GitHub answered 502\n"
            ),
            "{said}"
        );
        let said = system_said(&system(Vec::new()), &[], 7, 10);
        assert!(!said.contains("could not be read"), "{said}");
    }

    // The commits of a project's main that did not come in through the flow and the merges main does not hold are said
    // as the page says them, each list at most the limit with how many more there are and how to see them, so that a
    // long history is a short report; a project the engine cannot say them of is said with why and no count. Fails where
    // a list is not cut at the limit, or a project that cannot say is read as having none.
    #[test]
    fn the_commits_outside_the_flow_are_said_bounded_and_a_project_that_cannot_say_is_said_why() {
        use web::outside::{OutsideCommit, OutsideMain, UnreachableMerge, Untold};
        let system = |outside_main: Vec<OutsideMain>| System {
            now: 0,
            from: Some(0),
            spent: Spent::default(),
            pinged: Spent::default(),
            weeks: Vec::new(),
            by_project: Vec::new(),
            by_cell: Vec::new(),
            by_model: Vec::new(),
            by_work: Vec::new(),
            merged: Vec::new(),
            cancelled: Vec::new(),
            added: Vec::new(),
            sent_back: Vec::new(),
            failed: Vec::new(),
            past: Vec::new(),
            under_way: Vec::new(),
            tests: Vec::new(),
            left_behind: Vec::new(),
            short_of_time: Vec::new(),
            stopping: None,
            red_main: Vec::new(),
            nightly_unknown: Vec::new(),
            unread_main: Vec::new(),
            outside_main,
            waited: WaitedFor::default(),
        };
        let commit = |n: u64| OutsideCommit {
            sha: format!("{n}{}", "0".repeat(39)),
            time: n * 60_000,
            author: "Ada".to_string(),
            subject: format!("Fix {n}"),
            pulls: if n == 1 { vec![4] } else { Vec::new() },
        };
        let merge = |n: u64| UnreachableMerge {
            work: n,
            item: n + 100,
            at: n * 60_000,
            pull: 500 + n,
            by: By::Outside,
            why: Some("in a session".to_string()),
        };
        let main = OutsideMain {
            project: "Firn-wf".to_string(),
            cannot: None,
            since: Some(60_000),
            untold: (3..=5)
                .map(|n| Untold {
                    work: n,
                    item: n + 100,
                    at: 60_000,
                })
                .collect(),
            commits: (1..=5).rev().map(commit).collect(),
            unreachable: (1..=3).rev().map(merge).collect(),
        };
        let said = system_said(&system(vec![main]), &[], 7, 2);
        let lines: Vec<&str> = said.lines().collect();
        let at = lines
            .iter()
            .position(|l| l.starts_with("The main branch of Firn-wf"))
            .expect("the project is said");
        assert_eq!(
            lines[at],
            "The main branch of Firn-wf, counted from 1970-01-01 00:01 UTC: 5 commits did not come in through the flow, \
             and 3 merges are recorded that main does not hold."
        );
        assert_eq!(
            lines[at + 1],
            "  W3 of #103 merged 1970-01-01 00:01 UTC with no pull request kept: no commit of main is counted before it."
        );
        assert!(lines[at + 2].starts_with("  W4 of #104 merged "), "{said}");
        assert_eq!(lines[at + 3], "  And 1 more: wf-agents system --days 7 --limit 3");
        assert_eq!(
            lines[at + 4],
            "  500000000 1970-01-01 00:05 UTC Ada: Fix 5 (no pull request)"
        );
        assert!(lines[at + 5].starts_with("  400000000 "), "{said}");
        assert_eq!(lines[at + 6], "  And 3 more: wf-agents system --days 7 --limit 5");
        assert_eq!(
            lines[at + 7],
            "  W3 of #103, ended as merged outside the engine 1970-01-01 00:03 UTC: pull request 503 is the pull request \
             of no commit of main (in a session)"
        );
        assert!(lines[at + 8].starts_with("  W2 of #102, "), "{said}");
        assert_eq!(lines[at + 9], "  And 1 more: wf-agents system --days 7 --limit 3");
        // One that cannot be said is said with why, and no count.
        let unread = OutsideMain {
            project: "Firn-wf".to_string(),
            cannot: Some(Cannot::Unread {
                since: 3_600_000,
                why: "git failed".to_string(),
            }),
            since: None,
            untold: Vec::new(),
            commits: Vec::new(),
            unreachable: Vec::new(),
        };
        let said = system_said(&system(vec![unread]), &[], 7, 2);
        assert!(
            said.contains(
                "The commits of the main branch of Firn-wf could not be read since 1970-01-01 01:00 UTC: git failed\n"
            ),
            "{said}"
        );
        assert!(!said.contains("did not come in through the flow"), "{said}");
        let without = OutsideMain {
            cannot: Some(Cannot::Without),
            ..OutsideMain {
                project: "Local".to_string(),
                cannot: None,
                since: None,
                untold: Vec::new(),
                commits: Vec::new(),
                unreachable: Vec::new(),
            }
        };
        let said = system_said(&system(vec![without]), &[], 7, 2);
        assert!(
            said.contains("Local has no pull requests: the engine cannot say"),
            "{said}"
        );
    }

    // What a project's merged checks say of time is bounded as every list of the report is: the machines and the latest
    // merges each at most the limit, with how many more there are and how to see them; a machine with too few checks is
    // said so, and a latest that is past its line is said as past it.
    #[test]
    fn the_times_of_a_projects_merged_checks_are_said_bounded_with_how_many_more_there_are() {
        use web::system::{JobTime, LatestTime, MachineTime, MergeTimes, TestTimes};
        let machine = |name: &str, checks: usize, standing: LatestStanding| MachineTime {
            machine: name.to_string(),
            checks,
            standing,
        };
        let latest = |slower: bool| LatestTime {
            work: 22,
            sum: 1_100_000,
            median: 600_000,
            line: 1_020_000,
            tests: 2_771,
            slower,
        };
        let tests = TestTimes {
            project: Some("wf-agents".to_string()),
            checks: 40,
            machines: vec![
                machine("14900k", 38, LatestStanding::Judged(latest(true))),
                machine("ci-a", 30, LatestStanding::Judged(latest(false))),
                machine("ci-b", 2, LatestStanding::TooFew),
                machine("ci-c", 1, LatestStanding::TooFew),
            ],
            merges: (1..=8)
                .map(|n| MergeTimes {
                    work: n,
                    jobs: vec![JobTime {
                        name: "lint".to_string(),
                        millis: 7_000,
                    }],
                    tests_millis: 100_000 + n * 10,
                    added: 2,
                    added_millis: 300,
                })
                .collect(),
        };
        let said = tests_said(&tests, 7, 3);
        assert_eq!(said.len(), 10, "{said:#?}");
        assert_eq!(
            said[0],
            "Times of the tests and jobs of wf-agents, from its 40 merged checks:"
        );
        assert_eq!(
            said[1],
            "  Machine 14900k: 38 merged checks; in the latest, W22's, the 2771 tests it shares with the ones before it \
             took 1100.0 s against a median of 600.0 s in those, past the line of 1020.0 s."
        );
        assert!(
            said[2].ends_with("in those, under the line of 1020.0 s."),
            "{}",
            said[2]
        );
        assert_eq!(
            said[3],
            "  Machine ci-b: 2 merged checks, too few to judge how long its tests took."
        );
        assert_eq!(said[4], "  And 1 more: wf-agents system --days 7 --limit 4");
        assert_eq!(
            said[6],
            "    W6: jobs lint 7.0 s; the tests 100.1 s; 2 tests added, 300 ms"
        );
        assert_eq!(
            said[8],
            "    W8: jobs lint 7.0 s; the tests 100.1 s; 2 tests added, 300 ms"
        );
        assert_eq!(said[9], "  And 5 more: wf-agents system --days 7 --limit 8");
        let none = TestTimes {
            machines: Vec::new(),
            merges: Vec::new(),
            ..tests
        };
        let said = tests_said(&none, 7, 3);
        assert_eq!(said.len(), 3, "{said:#?}");
        assert_eq!(said[1], "  No machine is known of the tests of these merged checks.");
    }

    // A machine whose merged checks are enough but whose latest shares no test with the ones before it is said so, and not
    // as having too few checks, which is false of it. Fails where it is said to have too few.
    #[test]
    fn a_machine_whose_latest_check_shares_no_test_with_the_ones_before_it_is_not_said_to_have_too_few() {
        use web::system::{MachineTime, TestTimes};
        let tests = TestTimes {
            project: Some("wf-agents".to_string()),
            checks: 26,
            machines: vec![MachineTime {
                machine: "ci-d".to_string(),
                checks: 25,
                standing: LatestStanding::Unshared,
            }],
            merges: Vec::new(),
        };
        let said = tests_said(&tests, 7, 3);
        assert_eq!(
            said[1],
            "  Machine ci-d: 25 merged checks; its latest has no test that is in every one of the ones before it, so nothing was compared."
        );
        assert!(!said.iter().any(|line| line.contains("too few")), "{said:#?}");
    }

    // A round under way is said with what its calls have come to so far, each against the line the run guard judges it
    // by and whether it is past it, and one whose carrier has said nothing yet is said as before. Fails where a figure is
    // left out, joined to another round's, or its line or its being past it is misread. Microseconds.
    #[test]
    fn a_round_under_way_is_said_with_what_its_calls_have_come_to_against_their_lines() {
        let round = |work: u64| UnderWay::Round {
            work,
            item: work + 10,
            cell: "I1".to_string(),
            run: 2,
            round: 1,
            began: 0,
            time: None,
            rest: None,
        };
        let line = |value: u64| web::works::Line {
            value,
            samples: 5,
            scope: web::works::Scope::Cell,
        };
        let figure = |value: u64, line: Option<web::works::Line>, past: bool| Figure { value, line, past };
        let system = System {
            now: 600_000,
            from: Some(0),
            spent: Spent::default(),
            pinged: Spent::default(),
            weeks: Vec::new(),
            by_project: Vec::new(),
            by_cell: Vec::new(),
            by_model: Vec::new(),
            by_work: Vec::new(),
            merged: Vec::new(),
            cancelled: Vec::new(),
            added: Vec::new(),
            sent_back: Vec::new(),
            failed: Vec::new(),
            past: Vec::new(),
            under_way: vec![round(3), round(4)],
            tests: Vec::new(),
            left_behind: Vec::new(),
            short_of_time: Vec::new(),
            stopping: None,
            red_main: Vec::new(),
            nightly_unknown: Vec::new(),
            unread_main: Vec::new(),
            outside_main: Vec::new(),
            waited: WaitedFor::default(),
        };
        let going = [Going {
            work: 3,
            run: 2,
            round: 1,
            context: Some(12_000),
            added: Some(figure(4_000, Some(line(3_000)), true)),
            per_call: Some(figure(2_000, Some(line(2_500)), false)),
            cost: Some(figure(250_000, None, false)),
        }];
        let said = system_said(&system, &going, 7, 10);
        let lines: Vec<&str> = said.lines().filter(|l| l.starts_with("  W")).collect();
        assert_eq!(lines.len(), 2, "{said}");
        assert!(
            lines[0].ends_with(
                "; its context is 12000 tokens, its context has grown by 4000 tokens, past the line of 3000 tokens \
                 that 5 rounds of its cell give, and by 2000 tokens a call after the first, within the line of 2500 \
                 tokens a call after the first that 5 rounds of its cell give, its calls cost $0.25, no line yet"
            ),
            "{}",
            lines[0]
        );
        assert!(
            !lines[1].contains("context"),
            "a round its carrier has said nothing of has no figures: {}",
            lines[1]
        );
    }

    // A stop says each round under way it waits for, or would cut off, with how long it has taken and how much longer
    // it is expected to take, and when the engine is expected to end, the latest of them; the system view says the
    // stop that stands and each round's rest. Fails where a round is left out, its rest misread, or the end not the
    // latest. Microseconds.
    #[test]
    fn a_stop_says_the_rounds_it_waits_for_or_would_cut_off_with_how_long_each_has_to_go() {
        let round = |work: u64, began: u64, rest| UnderWay::Round {
            work,
            item: work + 10,
            cell: "I1".to_string(),
            run: 2,
            round: 1,
            began,
            time: None,
            rest,
        };
        let mut system = System {
            now: 600_000,
            from: Some(0),
            spent: Spent::default(),
            pinged: Spent::default(),
            weeks: Vec::new(),
            by_project: Vec::new(),
            by_cell: Vec::new(),
            by_model: Vec::new(),
            by_work: Vec::new(),
            merged: Vec::new(),
            cancelled: Vec::new(),
            added: Vec::new(),
            sent_back: Vec::new(),
            failed: Vec::new(),
            past: Vec::new(),
            under_way: vec![
                round(1, 0, Some(Rest::Expected { ms: 120_000 })),
                round(2, 540_000, Some(Rest::Expected { ms: 300_000 })),
            ],
            tests: Vec::new(),
            left_behind: Vec::new(),
            short_of_time: Vec::new(),
            stopping: None,
            red_main: Vec::new(),
            nightly_unknown: Vec::new(),
            unread_main: Vec::new(),
            outside_main: Vec::new(),
            waited: WaitedFor::default(),
        };
        let listed =
            "  W1 of #11 at I1: 10m 00s so far, about 2m 00s more\n  W2 of #12 at I1: 1m 00s so far, about 5m 00s more";
        assert_eq!(
            stop_said(&system, Stopped::NotYet),
            format!(
                "Nothing is stopped: `wf-agents stop --now --yes` stops the engine at once and cuts off these 2 rounds, \
                 which `wf-agents stop` waits for:\n{listed}"
            )
        );
        assert_eq!(
            stop_said(&system, Stopped::Once),
            format!(
                "The engine is stopping: no round begins, and it ends once these 2 rounds have ended, expected in about \
                 5m 00s:\n{listed}"
            )
        );
        system.under_way[0] = round(1, 0, Some(Rest::Longer {}));
        assert!(
            stop_said(&system, Stopped::Once).starts_with(
                "The engine is stopping: no round begins, and it ends once these 2 rounds have ended, once a round \
                 that has taken longer than any before has ended:\n  W1 of #11 at I1: 10m 00s so far, longer than any \
                 round of its history\n"
            ),
            "{}",
            stop_said(&system, Stopped::Once)
        );
        system.stopping = Some(web::system::Stop {
            since: 0,
            at_once: false,
            rest: Rest::Longer {},
        });
        let said = system_said(&system, &[], 7, 10);
        assert!(
            said.contains(
                "The engine was asked 1970-01-01 00:00 UTC to stop once what is under way has ended: no round begins, \
                 and it is to end once a round that has taken longer than any before has ended.\nUnder way"
            ),
            "{said}"
        );
        assert!(
            said.contains(
                "Under way, the oldest first:\n  W1 of #11, round 1 of run 2 of I1, since 1970-01-01 00:00 UTC: 10m 00s \
                 so far, no line yet, too few rounds of its cell having ended; longer than any round of its history\n  \
                 W2 of #12, round 1 of run 2 of I1, since 1970-01-01 00:09 UTC: 1m 00s so far, no line yet, too few \
                 rounds of its cell having ended; about 5m 00s more"
            ),
            "{said}"
        );
    }

    #[test]
    fn a_call_past_its_line_by_the_size_of_its_result_is_said_with_its_bytes_beside_its_time() {
        let line = |value| web::works::Line {
            value,
            samples: 2,
            scope: web::works::Scope::Tool,
        };
        let against = |value, line_at, past| Against {
            value,
            line: line(line_at),
            past,
        };
        let call = |time, size| Past::Call {
            work: 7,
            item: 3,
            cell: "I1".to_string(),
            run: 2,
            call: 9,
            tool: "run_tests".to_string(),
            done: 0,
            time,
            size,
        };
        let system = System {
            now: 0,
            from: Some(0),
            spent: Spent::default(),
            pinged: Spent::default(),
            weeks: Vec::new(),
            by_project: Vec::new(),
            by_cell: Vec::new(),
            by_model: Vec::new(),
            by_work: Vec::new(),
            merged: Vec::new(),
            cancelled: Vec::new(),
            added: Vec::new(),
            sent_back: Vec::new(),
            failed: Vec::new(),
            past: vec![
                call(Some(against(2_000, 2_000, false)), Some(against(60_000, 12_500, true))),
                call(
                    Some(against(100_000, 25_000, true)),
                    Some(against(60_000, 12_500, true)),
                ),
            ],
            under_way: Vec::new(),
            tests: Vec::new(),
            left_behind: Vec::new(),
            short_of_time: Vec::new(),
            stopping: None,
            red_main: Vec::new(),
            nightly_unknown: Vec::new(),
            unread_main: Vec::new(),
            outside_main: Vec::new(),
            waited: WaitedFor::default(),
        };
        let said = system_said(&system, &[], 7, 10);
        let lines: Vec<&str> = said.lines().collect();
        let head = "  W7 of #3, call 9 of the tool run_tests by run 2 of I1, done 1970-01-01 00:00 UTC: ";
        let size = "returned 60000 bytes, past the line of 12500 bytes that 2 calls of its tool give";
        assert_eq!(lines[2], format!("{head}{size}"), "{said}");
        assert_eq!(
            lines[3],
            format!("{head}took 1m 40s, past the line of 25s that 2 calls of its tool give; {size}"),
            "{said}"
        );
    }

    #[test]
    fn a_text_in_a_query_is_written_so_that_no_byte_of_it_ends_the_query() {
        assert_eq!(encoded("a b&c=d/é"), "a%20b%26c%3Dd%2F%C3%A9");
        assert_eq!(encoded("3,2.1.0"), "3%2C2.1.0");
    }

    /// A row of the list of talks: item 7, in the project `trial`, with this many messages, the last said by this side
    /// at this time, and what each side said that is unanswered.
    fn row(
        item: u64,
        messages: u64,
        last: Side,
        last_at: u64,
        owner: Option<(u64, u64)>,
        architect: Option<(u64, u64)>,
    ) -> web::talks::TalkRow {
        let pending = |(count, first): (u64, u64)| web::talks::Pending {
            count,
            first,
            last: first,
        };
        web::talks::TalkRow {
            item,
            title: format!("item {item}"),
            project: Some("trial".to_string()),
            messages,
            last,
            last_at,
            owner: owner.map(pending),
            architect: architect.map(pending),
        }
    }

    // The list says each item's talk in a line with what waits for whom and for how long, the engine's order kept, and
    // is cut at its limit with how many more there are and the command that gives them. Fails where a line leaves out
    // who waits for whom, or where the cut says nothing of what it left out.
    #[test]
    fn the_list_of_talks_says_who_waits_for_whom_and_is_cut_at_its_limit_with_what_it_left_out() {
        let hour = 3_600_000;
        let page = TalksPage {
            talks: vec![
                row(7, 3, Side::Owner, 9 * hour, Some((2, 7 * hour)), None),
                row(3, 2, Side::Architect, 8 * hour, None, Some((1, 8 * hour))),
                row(9, 2, Side::Architect, 4 * hour, None, None),
            ],
        };
        let said = talks_said(&page, None, 2, None, 10 * hour);
        assert_eq!(
            said,
            "1. Item #7 \"item 7\" of trial: 3 messages, the owner spoke last 1h 00m ago; waits for the architect: 2 \
             messages of the owner's unanswered, the oldest 3h 00m ago.\n\
             2. Item #3 \"item 3\" of trial: 2 messages, the architect spoke last 2h 00m ago; waits for the owner: 1 \
             message of the architect's unanswered, the oldest 2h 00m ago.\n\
             And 1 more: wf-agents talks --from 3\n\
             Read one with `wf-agents talk ITEM`; say something in it with `wf-agents talk-say ITEM --after N --text TEXT`."
        );
        let in_project = talks_said(&page, None, 2, Some("trial"), 10 * hour);
        assert!(
            in_project.contains("\nAnd 1 more: wf-agents talks --from 3 --project trial\n"),
            "{in_project}"
        );
        let rest = talks_said(&page, Some(3), 2, Some("trial"), 10 * hour);
        assert!(
            rest.starts_with(
                "3. Item #9 \"item 9\" of trial: 2 messages, the architect spoke last 6h 00m ago; answered.\n"
            ),
            "{rest}"
        );
        assert!(!rest.contains("And "), "{rest}");
        assert_eq!(
            talks_said(&TalksPage { talks: Vec::new() }, None, 20, Some("other"), 0),
            "No item of other that the owner follows has a talk."
        );
        assert_eq!(
            talks_said(&page, Some(4), 20, None, 0),
            "The list holds 3 items; none is numbered 4."
        );
    }

    /// An item's talk of this many messages, the owner's and the architect's by turns from the owner's, each said an hour
    /// after the one before.
    fn talk_of(count: u64) -> TalkPage {
        TalkPage {
            item: 7,
            title: "Greet".to_string(),
            project: Some("trial".to_string()),
            messages: (1..=count)
                .map(|n| web::talks::TalkMessage {
                    n,
                    at: 1_794_268_800_000 + n * 3_600_000,
                    from: if n % 2 == 1 { Side::Owner } else { Side::Architect },
                    after: n.saturating_sub(1),
                    text: format!("Words {n}.\nMore words."),
                    answered: n < count,
                })
                .collect(),
        }
    }

    // A talk is said whole up to its limit, the latest messages first left out of nothing and the earlier ones left out
    // with how many and the command that gives them; from a message on, those after it are cut at the limit with how many
    // are left. Each message says who, when, how far its speaker had read, whether it is answered, and its whole text.
    // Fails where the cut says nothing of what it left out, or a message loses a line of its text.
    #[test]
    fn a_talk_is_said_with_its_latest_messages_and_what_is_left_out_and_how_to_get_it() {
        let said = talk_said(&talk_of(25), None, 20, false);
        let lines: Vec<&str> = said.lines().collect();
        assert_eq!(lines[0], "Item #7 \"Greet\" of trial: 25 messages.");
        assert_eq!(lines[1], "5 messages earlier, left out: wf-agents talk 7 --from 1");
        assert_eq!(
            lines[2],
            "Message 6, the architect, 2026-11-10 06:00 UTC, read up to 5, answered:"
        );
        assert_eq!(&lines[3..5], ["  Words 6.", "  More words."]);
        assert!(said.contains("Message 25, the owner, "), "{said}");
        assert!(said.contains("read up to 24, unanswered:"), "{said}");
        assert!(
            said.ends_with("The latest message is 25: `wf-agents talk-say 7 --after 25 --text TEXT` says something as having read up to it."),
            "{said}"
        );
        assert!(!said.contains("Message 5,"), "{said}");
        let part = talk_said(&talk_of(25), Some(3), 5, false);
        assert!(
            part.contains("2 messages earlier, left out: wf-agents talk 7 --from 1"),
            "{part}"
        );
        assert!(
            part.contains("Message 3, ") && part.contains("Message 7, ") && !part.contains("Message 8, "),
            "{part}"
        );
        assert!(
            part.contains("18 messages later, left out: wf-agents talk 7 --from 8"),
            "{part}"
        );
        let none = TalkPage {
            messages: Vec::new(),
            ..talk_of(0)
        };
        assert_eq!(
            talk_said(&none, None, 20, false),
            "Item #7 \"Greet\" of trial: no one has said anything in its talk yet."
        );
    }

    // The line of `wait` for what the owner said in a talk says how many messages and since when, and which command reads
    // them. Fails where the line names no item or no command.
    #[test]
    fn what_the_owner_said_in_a_talk_is_said_in_a_line_of_wait_with_the_command_that_reads_it() {
        let hour = 3_600_000;
        let of = Of {
            work: 3,
            item: 7,
            title: "Greet".to_string(),
        };
        let line = Line::Talk {
            of,
            since: hour,
            messages: 2,
        };
        assert_eq!(
            heed(&line, 3 * hour),
            "Item #7 \"Greet\", work W3: the owner said 2 messages in its talk that the architect has not answered, the \
             oldest 2h 00m ago: `wf-agents talk 7` reads it."
        );
    }

    // A talk asked from a message number past its latest says so, and gives the latest, and how to say something as
    // having read it. Fails where it gives nothing of why it gives no message.
    #[test]
    fn a_talk_asked_from_past_its_latest_message_says_there_is_none_and_which_is_the_latest() {
        let said = talk_said(&talk_of(25), Some(99), 20, false);
        assert!(
            said.contains("No message is numbered 99 or more; the latest is 25."),
            "{said}"
        );
        assert!(!said.contains("Message 25, "), "{said}");
    }

    // A talk asked for no messages says the limit is why none is given, and not that there is no such message number.
    // Fails where it says no message is numbered so.
    #[test]
    fn a_talk_asked_for_no_message_says_the_limit_is_why_none_is_given() {
        let said = talk_said(&talk_of(25), None, 0, false);
        assert!(
            said.contains("The limit is 0, so no message is given; the latest is 25."),
            "{said}"
        );
        assert!(!said.contains("No message is numbered"), "{said}");
        assert!(!said.contains("Message 25, "), "{said}");
    }

    // A message is given its text by --text or by --file, one of them. Fails where neither or both are taken.
    #[test]
    fn a_message_is_given_by_words_or_by_a_file_and_by_neither_nor_both_is_refused() {
        assert_eq!(
            words_of(Some("Hi.".to_string()), None, "A message"),
            Ok("Hi.".to_string())
        );
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("words.txt");
        std::fs::write(&file, "From a file.").unwrap();
        assert_eq!(words_of(None, Some(&file), "A message"), Ok("From a file.".to_string()));
        let refused = "A message is given its text by --text or by --file, one of them.".to_string();
        assert_eq!(words_of(None, None, "A message"), Err(refused.clone()));
        assert_eq!(
            words_of(Some("Hi.".to_string()), Some(&file), "A message"),
            Err(refused)
        );
    }

    // A message says how far into the talk its writer had read, and the command has no default for it: a message that
    // does not is refused as the command is read. Fails where it takes a message with no `--after`.
    #[test]
    fn a_message_is_refused_where_it_does_not_say_how_far_into_the_talk_it_was_read() {
        use clap::Parser;
        let said = |args: &[&str]| crate::Cli::try_parse_from(["wf-agents"].into_iter().chain(args.iter().copied()));
        assert!(said(&["talk-say", "7", "--after", "0", "--text", "Hi."]).is_ok());
        assert!(said(&["talk-say", "7", "--text", "Hi."]).is_err());
    }

    // `talks` gives twenty items and `talk` twenty messages where no limit is asked. Fails where either has another
    // default.
    #[test]
    fn the_list_and_one_talk_give_twenty_where_no_limit_is_asked() {
        use clap::Parser;
        let read = |args: &[&str]| {
            crate::Cli::try_parse_from(["wf-agents"].into_iter().chain(args.iter().copied()))
                .expect("the command is read")
                .command
        };
        let crate::Command::Talks { limit, .. } = read(&["talks"]) else {
            panic!("`talks` is not the command of the list of talks");
        };
        assert_eq!(limit, 20);
        let crate::Command::Talk { limit, .. } = read(&["talk", "7"]) else {
            panic!("`talk` is not the command of one talk");
        };
        assert_eq!(limit, 20);
    }

    /// A text of an agent, a person or the engine as long as a failed check: a first line over a paragraph, then more.
    fn long_text() -> String {
        format!("{}\n{}", "a".repeat(300), "b".repeat(4_700))
    }

    /// A place a free text enters a line of `list`, by what it is, and the state that holds the text.
    type Texted = (&'static str, fn(&str) -> Now);

    /// Each place a free text enters a line of `list`.
    fn texted() -> Vec<Texted> {
        vec![
            ("the engine's pause reason", |text| Now::Paused {
                at: "plan".to_string(),
                by: Pauser::Engine,
                ran: true,
                why: Some(text.to_string()),
                waits_for: Vec::new(),
                open: Vec::new(),
            }),
            ("the owner's pause reason", |text| Now::Paused {
                at: "plan".to_string(),
                by: Pauser::Owner,
                ran: true,
                why: Some(text.to_string()),
                waits_for: Vec::new(),
                open: Vec::new(),
            }),
            ("a wait on the outside", |text| Now::Waits {
                at: "merge".to_string(),
                on: vec![Waited::Outside {
                    source: "main".to_string(),
                    cell: "merge".to_string(),
                    why: text.to_string(),
                }],
            }),
            ("a precondition", |text| Now::Waits {
                at: "merge".to_string(),
                on: vec![Waited::Precondition {
                    test: "checked".to_string(),
                    words: text.to_string(),
                    by: vec![Maker::Owner],
                }],
            }),
            ("a question for a person", |text| Now::Waits {
                at: "plan".to_string(),
                on: vec![Waited::Call {
                    call: 3,
                    who: Some(Person::Owner),
                    what: Call::Question {
                        who: Person::Owner,
                        question: text.to_string(),
                    },
                    made: 0,
                    at: None,
                    queued_for: None,
                    machine: None,
                    held: None,
                }],
            }),
            ("a fault", |text| Now::Fault {
                words: text.to_string(),
            }),
            ("a state that cannot be worked out", |text| Now::Broken {
                words: text.to_string(),
            }),
            ("a stall", |text| Now::Stalled {
                at: "merge".to_string(),
                on: Vec::new(),
                by: Vec::new(),
                why: text.to_string(),
            }),
        ]
    }

    /// The list of one item whose work does this now.
    fn listed_doing(now: Now) -> String {
        let mut one = item(1, false, &[], &[]);
        one.work.now = now;
        list(&items(vec![one]), &Listing::default(), 0)
    }

    // The lines of a list are bounded: whatever free text a clause holds, the line gives its first line cut to a
    // paragraph and where more is. Fails where a source of text enters a line whole, or the pointer is not a command
    // that runs: `show` takes the work's number bare.
    #[test]
    fn a_list_line_is_bounded_whatever_text_its_clause_holds() {
        let pointer = " (cut; more in `wf-agents show 1`)";
        for (source, now_of) in texted() {
            let base = listed_doing(now_of("Short.")).lines().nth(1).unwrap().chars().count();
            let said = listed_doing(now_of(&long_text()));
            let line = said.lines().nth(1).unwrap();
            assert!(line.contains(pointer), "{source}: {line}");
            assert!(
                line.chars().count() <= base + PARAGRAPH + 1 + pointer.chars().count(),
                "{source}: a line of {} characters, where its skeleton takes {base}",
                line.chars().count()
            );
            assert!(!said.contains(&"b".repeat(10)), "{source}: {line}");
        }
    }

    // `show` is where more of each text is, which a line of `list` cuts to its first line: its `Now` line gives each up
    // to a bound, and a reason of a wait on the owner is in its own section, given so too; each says how many characters
    // it left out and the command that gives the whole, and `show --whole` gives the whole. Fails where a text enters
    // `show` past the bound, or is cut without saying so, or is not whole where the whole is asked for.
    #[test]
    fn show_gives_each_text_the_list_cuts_within_a_bound_and_whole_where_asked() {
        let text = long_text();
        let length = text.chars().count();
        let left = format!(" (cut: {SHOWN_TEXT} of {length} characters; the whole: `wf-agents show 1 --whole`)");
        let head: String = text.chars().take(SHOWN_TEXT).collect();
        // What the first SHOWN_TEXT characters hold of the text's second line, and one more than that.
        let past = "b".repeat(SHOWN_TEXT - 301 + 1);
        assert!(length > SHOWN_TEXT && head.contains(&past[1..]) && !head.contains(&past));
        for (source, now_of) in texted() {
            let mut page = work(0, 0, 0, 0, 0);
            let base = {
                page.summary.now = now_of("Short.");
                show(&page, 0).chars().count()
            };
            page.summary.now = now_of(&text);
            let shown = show(&page, 0);
            // A question for a person is said in quotes, its newline written as the two characters of it.
            let (said_head, said_whole) = if source == "a question for a person" {
                (format!("{head:?}"), format!("{text:?}"))
            } else {
                (head.clone(), text.clone())
            };
            assert!(shown.contains(&format!("{said_head}{left}")), "{source}: {shown}");
            assert!(
                !shown.contains(&past),
                "{source}: more than the bound of the text is in `show`"
            );
            assert!(
                shown.chars().count() <= base + SHOWN_TEXT + left.chars().count() + 1,
                "{source}: `show` of {} characters, where its skeleton takes {base}",
                shown.chars().count()
            );
            let whole = show_as(&page, 0, Fit::Whole);
            assert!(
                whole.contains(&said_whole),
                "{source}: the whole text is not in `show --whole`"
            );
            assert!(!whole.contains("(cut"), "{source}");
        }
        let mut page = work(0, 0, 0, 0, 0);
        page.summary.waits = vec![web::works::Wait {
            key: "answer-way".to_string(),
            why: text.clone(),
            ends: web::works::Ends::Answer {
                question: "way".to_string(),
                version: Some(1),
            },
        }];
        let shown = show(&page, 0);
        assert!(shown.contains("\nWaits for the owner:\n  answer-way: "), "{shown}");
        for line in head.lines() {
            assert!(shown.contains(line), "a line of the reason's beginning is left out");
        }
        assert!(shown.contains(&left), "{shown}");
        assert!(!shown.contains(&past), "{shown}");
        let whole = show_as(&page, 0, Fit::Whole);
        for line in text.lines() {
            assert!(
                whole.contains(line),
                "a line of the reason is left out of `show --whole`"
            );
        }
        assert!(!whole.contains("(cut"), "{whole}");
    }

    // A text within the bound is given as it is, where `show` is not asked for the whole, and a tool's call is given
    // with its input, cut as any text is.
    #[test]
    fn show_gives_a_text_within_the_bound_as_it_is_and_a_tool_calls_input_cut() {
        let mut page = work(0, 0, 0, 0, 0);
        let short = "c".repeat(SHOWN_TEXT);
        page.summary.now = Now::Fault { words: short.clone() };
        let shown = show(&page, 0);
        assert!(shown.contains(&short) && !shown.contains("(cut"), "{shown}");
        page.summary.now = Now::Fault {
            words: format!("{short}c"),
        };
        assert!(show(&page, 0).contains("(cut: 2000 of 2001 characters;"));
        let input = format!("{{\"checks\":[\"{}\"]}}", "lint".repeat(1_000));
        page.summary.now = Now::Waits {
            at: "plan".to_string(),
            on: vec![Waited::Call {
                call: 2,
                who: None,
                what: Call::Tool {
                    name: "run_tests".to_string(),
                    input: input.clone(),
                },
                made: 0,
                at: None,
                queued_for: None,
                machine: None,
                held: None,
            }],
        };
        let shown = show(&page, 0);
        assert!(
            shown.contains("the tool run_tests on \"{\\\"checks\\\":[\\\"lintlint"),
            "{shown}"
        );
        assert!(shown.contains("wf-agents show 1 --whole"), "{shown}");
        assert!(!shown.contains(&"lint".repeat(1_000)), "{shown}");
        assert!(show_as(&page, 0, Fit::Whole).contains(&"lint".repeat(1_000)));
    }

    // A cancel that left the work as it was says what it does, as a line of a list does: a long text of it is cut to its
    // first line with where more is. Fails where the text enters the message whole.
    #[test]
    fn a_cancel_that_left_the_work_as_it_was_says_what_it_does_within_a_line() {
        let said = not_cancelled(4, &Now::Fault { words: long_text() });
        assert!(said.starts_with("Work W4 is not cancelled: it "), "{said}");
        assert!(said.contains("(cut; more in `wf-agents show 4`)"), "{said}");
        assert!(!said.contains(&"b".repeat(10)), "{said}");
    }

    // A work that waits for two things says both: a long text of the first is cut where it enters the clause, and the
    // second is whole after it.
    #[test]
    fn a_work_waiting_for_two_things_keeps_the_second_whole() {
        let on = vec![
            Waited::Outside {
                source: "main".to_string(),
                cell: "merge".to_string(),
                why: long_text(),
            },
            Waited::Slot {},
        ];
        let said = now(
            &Now::Waits {
                at: "merge".to_string(),
                on,
            },
            Fit::Excerpt(4),
        );
        assert!(
            said.ends_with("(cut; more in `wf-agents show 4`); and for a free slot"),
            "{said}"
        );
    }

    // A tool's call is named by the tool in a list and its input, a request's JSON, is left to `show`, which gives it.
    #[test]
    fn a_tool_call_is_named_without_its_input_in_the_list() {
        let input = format!("{{\"checks\":[\"{}\"]}}", "lint".repeat(1_000));
        let tool = Waited::Call {
            call: 2,
            who: None,
            what: Call::Tool {
                name: "run_tests".to_string(),
                input: input.clone(),
            },
            made: 0,
            at: None,
            queued_for: None,
            machine: None,
            held: None,
        };
        assert_eq!(
            waited(&tool, Fit::Excerpt(4)),
            "call 2, the tool run_tests (its input is in `wf-agents show 4`)"
        );
        assert!(waited(&tool, Fit::Whole).contains(&"lint".repeat(1_000)));
    }

    // A hundred lines of a list, each holding the longest text, stay a hundred bounded lines.
    #[test]
    fn a_list_of_a_hundred_items_with_long_texts_is_a_hundred_bounded_lines() {
        let one = |text: &str| {
            let mut one = item(1, false, &[], &[]);
            one.work.now = Now::Fault {
                words: text.to_string(),
            };
            one
        };
        let line = list(&items(vec![one("Short.")]), &Listing::default(), 0)
            .lines()
            .nth(1)
            .unwrap()
            .chars()
            .count();
        let many = items(
            (1..=LISTED as u64)
                .map(|n| {
                    let mut it = one(&long_text());
                    it.number = n;
                    it.work.number = n;
                    it
                })
                .collect(),
        );
        let said = list(&many, &Listing::default(), 0);
        let bound = LISTED * (line + 10 + PARAGRAPH + 50) + 200;
        assert!(
            said.chars().count() <= bound,
            "{} characters of a list",
            said.chars().count()
        );
    }

    // A line of `wait` for what waits on the owner, and the lines of a halt, give the first line of a reason, say it was
    // cut and where the whole is.
    #[test]
    fn a_wait_line_cuts_a_reason_and_says_so() {
        let of = |work| web::attention::Of {
            work,
            item: 40,
            title: "Greet".to_string(),
        };
        let for_a_person = Line::ForAPerson {
            of: of(5),
            since: 0,
            waits: vec![web::works::Wait {
                key: "answer-way".to_string(),
                why: long_text(),
                ends: web::works::Ends::Answer {
                    question: "way".to_string(),
                    version: Some(1),
                },
            }],
            now: Now::Next {
                cell: "plan".to_string(),
            },
        };
        let said = heed(&for_a_person, 0);
        assert!(said.contains("(cut; more in `wf-agents show 5`)"), "{said}");
        assert!(
            said.chars().count() <= 500,
            "{} characters: {said}",
            said.chars().count()
        );
        let engine = Line::Unexplained {
            of: of(6),
            since: 0,
            now: Now::Paused {
                at: "plan".to_string(),
                by: Pauser::Engine,
                ran: true,
                why: Some(long_text()),
                waits_for: Vec::new(),
                open: Vec::new(),
            },
        };
        let said = heed(&engine, 0);
        assert!(said.contains("(cut; more in `wf-agents show 6`)"), "{said}");
        assert!(
            said.chars().count() <= 500,
            "{} characters: {said}",
            said.chars().count()
        );
        let stalled = Line::Stalled {
            of: of(7),
            since: 0,
            now: Now::Stalled {
                at: "merge".to_string(),
                on: Vec::new(),
                by: Vec::new(),
                why: long_text(),
            },
        };
        let said = heed(&stalled, 0);
        assert!(said.contains("(cut; more in `wf-agents show 7`)"), "{said}");
        assert!(
            said.chars().count() <= 500,
            "{} characters: {said}",
            said.chars().count()
        );
    }

    // A pause of a work that has begun no round is said not started, as the page says it, and one that has begun a round
    // is said paused, in each of `list`, `show` and `wait`.
    #[test]
    fn a_pause_with_no_round_says_not_started_and_one_with_a_round_says_paused() {
        let pause = |ran: bool| Now::Paused {
            at: "plan".to_string(),
            by: Pauser::Owner,
            ran,
            why: None,
            waits_for: Vec::new(),
            open: Vec::new(),
        };
        let engine = |ran: bool| Now::Paused {
            at: "plan".to_string(),
            by: Pauser::Engine,
            ran,
            why: None,
            waits_for: Vec::new(),
            open: Vec::new(),
        };
        for (before, after) in [(pause(false), pause(true)), (engine(false), engine(true))] {
            let said = listed_doing(before.clone());
            assert!(said.contains(": not started, "), "{said}");
            assert!(!listed_doing(after.clone()).contains("not started"));
            let mut page = work(0, 0, 0, 0, 0);
            page.summary.now = before.clone();
            assert!(show(&page, 0).contains("\nNow: not started, "));
            page.summary.now = after.clone();
            assert!(!show(&page, 0).contains("not started"));
            let line = |now: Now| Line::Unexplained {
                of: web::attention::Of {
                    work: 5,
                    item: 40,
                    title: "Greet".to_string(),
                },
                since: 0,
                now,
            };
            assert!(heed(&line(before), 0).contains("not started, "));
            assert!(!heed(&line(after), 0).contains("not started"));
        }
    }

    // A paused item's line gives its reason and the items it waits for together.
    #[test]
    fn a_paused_item_says_why_and_what_it_waits_for_on_one_line() {
        let said = listed_doing(Now::Paused {
            at: "plan".to_string(),
            by: Pauser::Owner,
            ran: true,
            why: Some("After the base.".to_string()),
            waits_for: vec![5],
            open: vec![5],
        });
        assert!(
            said.contains("paused at plan until #5 merges or is cancelled: After the base."),
            "{said}"
        );
    }

    /// An item of this project in this state, with the work doing what it does in that state.
    fn in_state(number: u64, project: &str, state: State) -> Item {
        let mut it = item(number, false, &[], &["t"]);
        it.project = Some(project.to_string());
        it.work.state = state;
        it.work.now = match state {
            State::Merged => Now::Merged { time: None },
            State::Cancelled => Now::Cancelled { time: None },
            _ => Now::Next {
                cell: "plan".to_string(),
            },
        };
        it
    }

    // The head of a list counts, for each project, the items that have not ended and the state of each, from the state the
    // engine gives; those that ended only where they are listed; and whichever items `from` leaves out.
    #[test]
    fn the_counts_say_each_project_by_state() {
        let some = items(vec![
            in_state(1, "a", State::Owner),
            in_state(2, "a", State::Running),
            in_state(3, "a", State::Paused),
            in_state(4, "b", State::NotStarted),
            in_state(5, "b", State::Merged),
            in_state(6, "a", State::Cancelled),
            in_state(7, "b", State::Calling),
        ]);
        let head = |listing: &Listing| list(&some, listing, 0).lines().take(2).collect::<Vec<_>>().join("|");
        let open = "a: 3 not ended (1 waiting for the owner, 1 running, 1 paused).|b: 2 not ended (1 waiting for calls, 1 not started).";
        assert_eq!(head(&Listing::default()), open);
        // Those that ended are counted where they are listed: with `--all`, and with `--followed`.
        let ended = "a: 3 not ended (1 waiting for the owner, 1 running, 1 paused); 1 cancelled.|b: 2 not ended (1 waiting for calls, 1 not started); 1 merged.";
        assert_eq!(
            head(&Listing {
                all: true,
                ..Listing::default()
            }),
            ended
        );
        let mut followed = some.clone();
        followed.items.iter_mut().for_each(|item| item.work.followed = true);
        assert_eq!(
            list(
                &followed,
                &Listing {
                    followed: true,
                    ..Listing::default()
                },
                0
            )
            .lines()
            .take(2)
            .collect::<Vec<_>>()
            .join("|"),
            ended
        );
        // Where the list begins changes none of it.
        assert_eq!(
            head(&Listing {
                from: Some(6),
                ..Listing::default()
            }),
            open
        );
        // What waits on the owner is said as the command line says it, to whoever plans the work.
        assert!(!open.contains("you"));
        // The tag chooses what is counted; the others are left out of it.
        let tagged = list(
            &some,
            &Listing {
                tag: Some("t".to_string()),
                ..Listing::default()
            },
            0,
        );
        assert_eq!(tagged.lines().take(2).collect::<Vec<_>>().join("|"), open);
    }

    /// Every state a work is in.
    const EVERY_STATE: [State; 11] = [
        State::Owner,
        State::Running,
        State::Calling,
        State::Items,
        State::Waiting,
        State::Paused,
        State::NotStarted,
        State::Halted,
        State::Broken,
        State::Merged,
        State::Cancelled,
    ];

    // The words of every state are different from each other, and each state has a place of its own in a count.
    #[test]
    fn each_state_has_words_and_a_place_of_its_own_in_the_command_line() {
        let words: std::collections::BTreeSet<&str> = EVERY_STATE.iter().map(|state| state_words(*state)).collect();
        assert_eq!(words.len(), EVERY_STATE.len());
        let places: Vec<usize> = EVERY_STATE.iter().map(|state| state.place()).collect();
        assert_eq!(places, (0..EVERY_STATE.len()).collect::<Vec<_>>());
    }

    // What a line of the counts says of each state adds up to the items it counts as not ended, whichever states they
    // are in: no state is left out of the count. Fails where a state has no place in the count.
    #[test]
    fn the_counts_name_every_state_an_item_is_in() {
        let some = items(
            EVERY_STATE
                .iter()
                .enumerate()
                .flat_map(|(k, state)| (0..=k as u64).map(move |n| in_state(100 * k as u64 + n + 1, "a", *state)))
                .collect(),
        );
        let said = counts_said(&some.items.iter().collect::<Vec<_>>(), true);
        assert_eq!(said.len(), 1);
        let line = &said[0];
        let not_ended = line.split(" not ended").next().unwrap().trim_start_matches("a: ");
        let (inside, after) = line.split_once('(').unwrap().1.split_once(')').unwrap();
        let sum: usize = inside
            .split(", ")
            .map(|part| part.split(' ').next().unwrap().parse::<usize>().unwrap())
            .sum();
        assert_eq!(not_ended.parse::<usize>().unwrap(), sum, "{line}");
        // The ended are named after them, merged and cancelled each.
        assert!(after.contains("10 merged, 11 cancelled"), "{line}");
        for state in EVERY_STATE
            .iter()
            .filter(|s| !matches!(s, State::Merged | State::Cancelled))
        {
            assert!(inside.contains(state_words(*state)), "{line}");
        }
    }

    // A list of a project gives its items and counts alone, and says to go on in the same project.
    #[test]
    fn a_list_by_project_gives_that_projects_items_and_counts_and_goes_on_in_it() {
        let mut many: Vec<Item> = (1..=105).map(|n| in_state(n, "a", State::Running)).collect();
        many.push(in_state(106, "b", State::Running));
        let some = items(many);
        let by = Listing {
            project: Some("a".to_string()),
            tag: Some("t".to_string()),
            ..Listing::default()
        };
        let said = list(&some, &by, 0);
        assert_eq!(said.lines().next(), Some("a: 105 not ended (105 running)."));
        assert!(!said.contains("b: "), "{said}");
        assert!(!said.contains("#106"), "{said}");
        assert!(
            said.ends_with("And 5 more: wf-agents list --project a --tag t --from 101"),
            "{said}"
        );
        let none = Listing {
            project: Some("c".to_string()),
            ..Listing::default()
        };
        assert_eq!(list(&some, &none, 0), "No item that has not ended of the project c.");
    }

    // A message of a talk longer than the bound is cut, says so, and gives the command that reads it whole; `--whole`
    // gives it whole, and a shorter one is as it was.
    #[test]
    fn a_long_message_of_a_talk_is_cut_with_the_command_that_gives_it_whole() {
        let mut page = talk_of(2);
        page.messages[0].text = "z".repeat(5_000);
        let said = talk_said(&page, None, 20, false);
        assert!(
            !said.contains(&"z".repeat(TALK_MESSAGE + 1)),
            "{} characters",
            said.chars().count()
        );
        assert!(said.contains(&"z".repeat(TALK_MESSAGE)));
        assert!(
            said.contains(
                "(cut: 2000 of 5000 characters; the whole message: `wf-agents talk 7 --from 1 --limit 1 --whole`)"
            ),
            "{said}"
        );
        let whole = talk_said(&page, Some(1), 1, true);
        assert!(whole.contains(&"z".repeat(5_000)), "{whole}");
        assert!(!whole.contains("(cut:"), "{whole}");
        assert!(said.contains("Words 2.\n  More words."), "{said}");
    }
}

/// The most of each field of a fork's return that is said, in characters: the whole is kept on the engine's machine, in
/// the file the words name.
const FORK_FIELD: usize = 4_000;

/// What a fork answered, in words: each field of its return that holds something, by its key, each cut at
/// [`FORK_FIELD`] characters, saying where it is kept whole; else what its program said; then what it cost, the share
/// of the session its first request read from the cache, said plainly where it missed it ([`driver::cache::missed`]); where the
/// session went on past the round asked of, that the fork began at that round's end; and where the account the session
/// ran under was removed, or it ran under none, that the fork ran under the account in use instead.
pub fn forked_said(page: &ForkPage) -> String {
    let mut out = String::new();
    let cut = |text: &str| -> String {
        match text.chars().count() > FORK_FIELD {
            true => format!(
                "{}… (cut; whole in {})",
                text.chars().take(FORK_FIELD).collect::<String>(),
                page.kept
            ),
            false => text.to_string(),
        }
    };
    // default: an answer that is no JSON gives no fields, and the fork's own text is said instead.
    let answer: Option<serde_json::Value> = page.answer.as_deref().and_then(|a| serde_json::from_str(a).ok());
    let mut fields = Vec::new();
    if let Some(answer) = &answer {
        gather("", answer, &mut fields);
    }
    match fields.is_empty() {
        true => out.push_str(&format!("The fork said:\n{}\n", cut(page.text.trim()))),
        false => {
            for (key, text) in fields {
                out.push_str(&format!("{key}:\n{}\n", cut(&text)));
            }
        }
    }
    out.push_str(&format!("\nIt cost ${:.4}.\n", page.usd_micros as f64 / 1e6));
    if page.left > 0 {
        let processes = if page.left == 1 { "process" } else { "processes" };
        out.push_str(&format!(
            "Its program left {} {processes} running in its group as it ended, which were stopped.\n",
            page.left
        ));
    }
    let share = match (page.read, page.held) {
        (Some(read), Some(held)) if held > 0 => Some((read.min(held) * 100 / held, read, held)),
        _ => None,
    };
    match (share, page.expired) {
        (Some((share, read, held)), _) if !driver::cache::missed(read, held) => out.push_str(&format!(
            "Its first request read {share}% of the session from the cache ({read} of the {held} tokens it held).\n"
        )),
        (Some((share, read, held)), Some(minutes)) => out.push_str(&format!(
            "Its first request read only {share}% of the session from the cache ({read} of the {held} tokens it held): the \
             session's cache had expired {minutes} minutes before.\n"
        )),
        (Some((share, read, held)), None) => out.push_str(&format!(
            "Its first request read only {share}% of the session from the cache ({read} of the {held} tokens it held), \
             under half: the fork did not begin as the session did, and was not read from the cache.\n"
        )),
        (None, _) => out.push_str("What its first request read from the cache, or what the session held, is not known.\n"),
    }
    if !page.later.is_empty() {
        let later: Vec<String> = page
            .later
            .iter()
            .map(|(run, round)| format!("run {run} round {round}"))
            .collect();
        let (run, round) = page.round;
        out.push_str(&format!(
            "It began at the end of run {run} round {round}, the session's later rounds left out: {}.\n",
            later.join(", ")
        ));
    }
    let ran = &page.account;
    match &page.instead {
        Some(ForkInstead::Removed { account }) => out.push_str(&format!(
            "The session ran under the account {account}, which was removed: the fork ran under the account in use, \
             {ran}, whose cache holds nothing of the session.\n"
        )),
        Some(ForkInstead::NoAccount) => out.push_str(&format!(
            "The session ran under no account: the fork ran under the account in use, {ran}, whose cache holds \
             nothing of the session.\n"
        )),
        Some(ForkInstead::AtLimit { account }) => out.push_str(&format!(
            "The session ran under the account {account}, which is at its usage limit: the fork ran under the account \
             in use, {ran}, whose cache holds nothing of the session.\n"
        )),
        None => {}
    }
    out.push_str(&format!("The answer is kept in {}.\n", page.kept));
    out
}

/// Each field of a return that holds text, by its key, its path through the return joined by dots.
fn gather(at: &str, value: &serde_json::Value, out: &mut Vec<(String, String)>) {
    let key = |k: &str| {
        if at.is_empty() {
            k.to_string()
        } else {
            format!("{at}.{k}")
        }
    };
    match value {
        serde_json::Value::Object(map) => map.iter().for_each(|(k, v)| gather(&key(k), v, out)),
        serde_json::Value::Array(items) => {
            let texts: Vec<String> = items.iter().filter_map(|i| i.as_str().map(str::to_string)).collect();
            if texts.len() == items.len() && !texts.is_empty() {
                out.push((at.to_string(), texts.join("\n")));
            } else {
                items
                    .iter()
                    .enumerate()
                    .for_each(|(n, v)| gather(&key(&(n + 1).to_string()), v, out));
            }
        }
        serde_json::Value::String(text) if !text.trim().is_empty() => out.push((at.to_string(), text.clone())),
        serde_json::Value::Bool(_) | serde_json::Value::Number(_) => out.push((at.to_string(), value.to_string())),
        _ => {}
    }
}

#[cfg(test)]
mod fork_tests {
    use super::*;

    fn page() -> ForkPage {
        ForkPage {
            answer: Some(r#"{"outcome":{"dealt_with":[],"observations":["Read two ways."],"outputs":{}}}"#.to_string()),
            text: String::new(),
            usd_micros: 41_000,
            read: Some(9_000),
            held: Some(10_000),
            expired: None,
            round: (7, 1),
            later: Vec::new(),
            kept: "/k/7-1.fork.1.answer".to_string(),
            account: "work".to_string(),
            instead: None,
            left: 0,
        }
    }

    #[test]
    fn a_forks_answer_is_said_field_by_field_with_its_cost_and_the_share_of_the_session_read_from_the_cache() {
        assert_eq!(
            forked_said(&page()),
            "outcome.observations:\nRead two ways.\n\nIt cost $0.0410.\nIts first request read 90% of the session from \
             the cache (9000 of the 10000 tokens it held).\nThe answer is kept in /k/7-1.fork.1.answer.\n"
        );
        let under = ForkPage {
            read: Some(3_000),
            ..page()
        };
        assert!(forked_said(&under).contains(
            "read only 30% of the session from the cache (3000 of the 10000 tokens it held), under half: the fork did \
             not begin as the session did, and was not read from the cache."
        ));
        // The one test of a miss, a round's and a fork's: under half. A fork that read 60% read the session, and one
        // that read 40% did not.
        let said = |read| {
            forked_said(&ForkPage {
                read: Some(read),
                ..page()
            })
        };
        assert!(said(6_000).contains("Its first request read 60% of the session from the cache"));
        assert!(said(4_000).contains("Its first request read only 40% of the session from the cache"));
        assert!(
            said(5_000).contains("Its first request read 50% of the session from the cache"),
            "half is not under"
        );
        let expired = ForkPage {
            read: Some(0),
            expired: Some(42),
            ..page()
        };
        assert!(forked_said(&expired).contains("the session's cache had expired 42 minutes before."));
        let unknown = ForkPage { held: None, ..page() };
        assert!(
            forked_said(&unknown)
                .contains("What its first request read from the cache, or what the session held, is not known.")
        );
        let removed = ForkPage {
            instead: Some(ForkInstead::Removed {
                account: "home".to_string(),
            }),
            ..page()
        };
        assert!(forked_said(&removed).contains(
            "The session ran under the account home, which was removed: the fork ran under the account in use, work"
        ));
        let none = ForkPage {
            instead: Some(ForkInstead::NoAccount),
            ..page()
        };
        assert!(
            forked_said(&none)
                .contains("The session ran under no account: the fork ran under the account in use, work, whose cache")
        );
        let limited = ForkPage {
            instead: Some(ForkInstead::AtLimit {
                account: "home".to_string(),
            }),
            ..page()
        };
        assert!(forked_said(&limited).contains(
            "The session ran under the account home, which is at its usage limit: the fork ran under the account in \
             use, work"
        ));
        assert!(!forked_said(&page()).contains("the fork ran under the account in use"));
        // What its program left running, stopped as it ended, is said with its cost, and nothing where it left none.
        let left = ForkPage { left: 2, ..page() };
        assert!(forked_said(&left).contains(
            "It cost $0.0410.\nIts program left 2 processes running in its group as it ended, which were stopped.\n"
        ));
        assert!(!forked_said(&page()).contains("running in its group"));
    }

    #[test]
    fn a_long_field_is_cut_saying_where_it_is_whole_and_the_later_rounds_the_fork_left_out_are_named() {
        let long = ForkPage {
            answer: Some(serde_json::json!({ "outcome": { "observations": ["x".repeat(5_000)] } }).to_string()),
            later: vec![(8, 1), (8, 2)],
            ..page()
        };
        let said = forked_said(&long);
        assert!(
            said.contains(&format!(
                "{}… (cut; whole in /k/7-1.fork.1.answer)",
                "x".repeat(FORK_FIELD)
            )),
            "{said}"
        );
        assert!(
            said.contains(
                "It began at the end of run 7 round 1, the session's later rounds left out: run 8 round 1, run 8 \
                 round 2."
            ),
            "{said}"
        );
        // No return: what the program said is said.
        let text = ForkPage {
            answer: None,
            text: "It said this.".to_string(),
            ..page()
        };
        assert!(forked_said(&text).starts_with("The fork said:\nIt said this.\n"));
    }
}
