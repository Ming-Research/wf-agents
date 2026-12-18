//! The commands that talk to a running engine over the owner's interface, for the owner and their assistant to manage
//! items from a terminal: each sends one request on the loopback address and says, in plain text a person and an
//! agent can both read, what came of it. A refusal is said on the error stream in the engine's own words, and the
//! command fails.

mod attention;
#[cfg(test)]
#[path = "talk/tests/fixtures.rs"]
mod fixtures;
mod forks;
mod items;
mod observations;
mod overseer;
mod plan;
mod present;
mod said;
mod system;
mod talks;
mod works;

pub use items::{Listing, Paused, Written, changes, continues, new_item};
pub use observations::{Showing, new_observation, observation_changes};
pub(crate) use system::{rounds_under_way, stop};
pub use works::Part;

use std::net::{Ipv4Addr, SocketAddr};
use std::process::ExitCode;

use http_body_util::{BodyExt, Full};
use hyper::body::Bytes;
use hyper::{Method, Request, StatusCode, header};
use hyper_util::rt::TokioIo;
use serde::Serialize;
use serde::de::DeserializeOwned;
use web::observations::{NewObservation, ObservationChangeAsked};
use web::works::{Act, ChangeAsked, Engine, NewItem, ProjectSlots, Refusal};

use said::utc;

/// What a command asks of the engine.
pub enum Asked {
    Add(NewItem),
    /// The items a listing gives.
    List(Listing),
    /// A work; or one part of it alone: its history or its questions from the entry at this place, the first being one;
    /// its runs or its sessions back from before this place of its history, or its latest. Each free text of a work is
    /// given up to [`said::SHOWN_TEXT`] characters, unless `whole`.
    Show {
        work: u64,
        part: Option<Part>,
        from: Option<usize>,
        before: Option<u64>,
        before_time: Option<u64>,
        whole: bool,
    },
    /// How the system ran over this many days until now, at most this many of each kind of thing listed.
    System {
        days: u64,
        limit: usize,
    },
    Act(u64, Act),
    /// A fork of the session of a round of a run asked a question: the run's last round that ended where none is named.
    Fork {
        work: u64,
        run: u64,
        round: Option<usize>,
        question: String,
        into: String,
    },
    ForkLater {
        mark: String,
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
        to: String,
        after: u64,
        text: String,
    },
    /// A project's messages between the overseer and its architect, from this message on where one is named, else the
    /// latest, at most this many.
    OverseerMessages {
        project: String,
        from: Option<u64>,
        limit: usize,
        /// Each message whole, however long.
        whole: bool,
    },
    /// The overseer tells the project's architect this, as having read the project's messages up to this one.
    Tell {
        project: String,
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
            Asked::Add(item) => items::ask_add(address, item).await,
            Asked::List(listing) => items::ask_list(address, listing).await,
            Asked::Change { why, changes } => items::ask_change(address, why, changes).await,
            Asked::Changes { since } => plan::ask_changes(address, since).await,
            Asked::Pulls { project, from } => items::ask_pulls(address, project, from).await,
            Asked::Candidates => plan::ask_candidates(address).await,
            Asked::Search { text, limit } => plan::ask_search(address, text, limit).await,
            Asked::Graph { item, way, depth } => plan::ask_graph(address, item, way, depth).await,
            Asked::Tags => observations::ask_tags(address).await,
            Asked::Text { item, block, whole } => works::ask_text(address, item, block, whole).await,
            Asked::Observations { from, limit, showing } => {
                observations::ask_observations(address, from, limit, showing).await
            }
            Asked::Talks { from, limit, project } => talks::ask_talks(address, from, limit, project).await,
            Asked::Talk {
                item,
                from,
                limit,
                whole,
            } => talks::ask_talk(address, item, from, limit, whole).await,
            Asked::TalkSay { item, to, after, text } => talks::ask_talk_say(address, item, to, after, text).await,
            Asked::OverseerMessages {
                project,
                from,
                limit,
                whole,
            } => overseer::ask_messages(address, project, from, limit, whole).await,
            Asked::Tell { project, after, text } => overseer::ask_tell(address, project, after, text).await,
            Asked::AddObservation(observation) => observations::ask_add_observation(address, observation).await,
            Asked::ChangeObservations { why, changes } => {
                observations::ask_change_observations(address, why, changes).await
            }
            Asked::PauseAll => system::together(address, true).await,
            Asked::StartAll => system::together(address, false).await,
            Asked::Stop { now, yes } => system::stop(address, now, yes).await,
            Asked::Show {
                work,
                part,
                from,
                before,
                before_time,
                whole,
            } => works::ask_show(address, work, part, from, before, before_time, whole).await,
            Asked::System { days, limit } => system::ask_system(address, days, limit).await,
            Asked::Fork {
                work,
                run,
                round,
                question,
                into,
            } => forks::ask_fork(address, work, run, round, (question, into)).await,
            Asked::ForkLater { mark } => forks::ask_later(address, &mark).await,
            Asked::Act(work, act) => works::ask_act(address, work, act).await,
            Asked::Clear { work, upto } => works::ask_clear(address, work, upto).await,
            Asked::Cancel(work, why) => works::ask_cancel(address, work, why).await,
            Asked::Wait { since, longest } => attention::ask_wait(address, since, longest).await,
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

/// An item's number as the engine writes it in words, everywhere: `#5`.
fn item_number(number: u64) -> String {
    store::ItemNumber(number).to_string()
}

/// The program the engine runs and since when, in a line, as `wf-agents --version` says the program; or that the engine
/// does not say, where it is too old to.
fn running(engine: &Engine) -> String {
    match &engine.running {
        Some(running) => format!("Runs wf-agents {} since {}.", running.program, utc(running.since)),
        None => "The engine does not say which program it runs.".to_string(),
    }
}

/// The slots of each project, how many are taken of how many, in the order of the projects' names:
/// `slots taken: firn 1 of 2, wf 0 of 3`.
fn slots_said(slots: &[ProjectSlots]) -> String {
    if slots.is_empty() {
        return "no project has slots".to_string();
    }
    let each: Vec<String> = (slots.iter())
        .map(|slots| format!("{} {} of {}", slots.project, slots.taken, slots.slots))
        .collect();
    format!("slots taken: {}", each.join(", "))
}

/// The engine as a whole, in a line: whether it is stopping, how many works are paused together and by whom, and the
/// slots of each project.
fn standing(engine: &Engine) -> String {
    if let Some(stop) = engine.stopping {
        let how = if stop.at_once {
            "at once"
        } else {
            "once what is under way has ended"
        };
        return format!(
            "The engine is stopping {how}: no round begins; {}.",
            slots_said(&engine.slots)
        );
    }
    let held = &engine.paused_together;
    let paused = match (held.by_owner, held.by_engine) {
        (0, 0) => "Works go on".to_string(),
        (owner, 0) => format!(
            "{owner} paused together by the owner, a session or an architect of a project; each is let on by \
             `wf-agents resume --all` or by itself"
        ),
        (owner, engine) => format!(
            "{engine} paused together by the engine as it started with works going on{}; none begins a round but to \
             answer a note, until `wf-agents resume --all` or each is let on",
            if owner > 0 {
                format!(", and {owner} paused together by the owner, a session or an architect of a project")
            } else {
                String::new()
            }
        ),
    };
    format!("{paused}; {}.", slots_said(&engine.slots))
}

/// The most items `list` gives in one answer, the most pull requests `pulls` gives in one, the most entries of a part
/// of a work `show` gives alone, and the most items `talks` gives.
pub(crate) const LISTED: usize = 100;

/// What a message says, from the words given or from a file, one of them; what it is called where it is neither.
pub fn words_of(text: Option<String>, file: Option<&std::path::Path>, what: &str) -> Result<String, String> {
    match (text, file) {
        (Some(text), None) => Ok(text),
        (None, Some(path)) => std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display())),
        _ => Err(format!("{what} is given its text by --text or by --file, one of them.")),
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

#[cfg(test)]
mod tests {
    use super::*;
    use web::attention::Line;
    use web::plan::{Candidates, Field, Graph, Hits, Node, PlanChange, PlanChanges, Row, Standing};
    use web::works::{ItemChanged, Now, Pauser};

    use super::attention::heed;
    use super::fixtures::{item, items, listed_doing, paused_for, record, work};
    use super::items::list;
    use super::plan::{candidates_said, graph_said, hits_said, plan_changes};
    use super::said::item_ref;
    use super::works::show;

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
        let answer = r#"{"slots":[{"project":"wf","slots":3,"taken":1}],"going":0,"pausedTogether":{"byOwner":0,"byEngine":0,"since":null},"keepWarm":true}"#;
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

    // The engine's batch and a person's batch stand together, and the line says each in the words the wait's line uses:
    // the engine's as it started, a person's as the owner, a session or an architect of a project. Fails where a person's
    // batch is said as paused by the owner alone, or where the two are said in other words.
    #[test]
    fn the_engines_batch_and_a_persons_batch_stand_together_each_said_in_its_own_words() {
        let answer = r#"{"slots":[{"project":"wf","slots":3,"taken":1}],"going":0,"pausedTogether":{"byOwner":1,"byEngine":1,"since":null},"keepWarm":true}"#;
        let both: Engine = serde_json::from_str(answer).expect("the engine's answer is read");
        assert_eq!(
            standing(&both),
            "1 paused together by the engine as it started with works going on, and 1 paused together by the owner, \
             a session or an architect of a project; none begins a round but to answer a note, until `wf-agents resume \
             --all` or each is let on; slots taken: wf 1 of 3."
        );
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
            slots: vec![ProjectSlots {
                project: "wf".to_string(),
                slots: 3,
                taken: 1,
            }],
            total: 0,
            waiting: 2,
            rows: Vec::new(),
        };
        assert_eq!(
            candidates_said(&none),
            "slots taken: wf 1 of 3; 0 items could be let on now.\n2 paused items are not among them: their pauses wait \
             for items that have neither merged nor been cancelled (`wf-agents list` says which)."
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
            slots: Vec::new(),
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
            by: None,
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
        let shown = show(&page, &record(0, &[], 10), 3 * hour);
        let lines: Vec<&str> = shown.lines().collect();
        assert!(
            lines.contains(&"Last happened: 1970-01-01 01:00 UTC, 2h 00m ago."),
            "{shown}"
        );
        assert!(
            lines.contains(&"Pull request: 7, https://example.test/pull/7."),
            "{shown}"
        );
        let bare = show(&work(0, 0, 0, 0, 0), &record(0, &[], 10), 3 * hour);
        assert!(bare.lines().any(|l| l == "Last happened: nothing yet."), "{bare}");
        assert!(bare.lines().any(|l| l == "Pull request: none."), "{bare}");
    }

    #[test]
    fn a_text_in_a_query_is_written_so_that_no_byte_of_it_ends_the_query() {
        assert_eq!(encoded("a b&c=d/é"), "a%20b%26c%3Dd%2F%C3%A9");
        assert_eq!(encoded("3,2.1.0"), "3%2C2.1.0");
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
            actor: Some(service::Actor::Owner),
        };
        let engine = |ran: bool| Now::Paused {
            at: "plan".to_string(),
            by: Pauser::Engine,
            ran,
            why: None,
            waits_for: Vec::new(),
            open: Vec::new(),
            actor: None,
        };
        for (before, after) in [(pause(false), pause(true)), (engine(false), engine(true))] {
            let said = listed_doing(before.clone());
            assert!(said.contains(": not started, "), "{said}");
            assert!(!listed_doing(after.clone()).contains("not started"));
            let mut page = work(0, 0, 0, 0, 0);
            page.summary.now = before.clone();
            assert!(show(&page, &record(0, &[], 10), 0).contains("\nNow: not started, "));
            page.summary.now = after.clone();
            assert!(!show(&page, &record(0, &[], 10), 0).contains("not started"));
            let line = |now: Now| Line::Unexplained {
                of: web::attention::Of {
                    work: 5,
                    item: 40,
                    title: "Greet".to_string(),
                },
                since: 0,
                actor: Some(service::Actor::Owner),
                now,
            };
            assert!(heed(&line(before), 0).contains("not started, "));
            assert!(!heed(&line(after), 0).contains("not started"));
        }
    }
}
