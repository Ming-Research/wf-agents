//! The tool `look`: a cell reads views of the items, their works, questions and talks as the engine works them out at
//! that moment, by the same code as the owner's page (`agents/tools/look.toml`). The engine's loop answers a call of it
//! itself, through [`service::Views`], which [`Looking`] is: it reads the driver as the loop holds it, changes nothing,
//! and gives the views in the words of the tool's file, each within its bound and all of them within the bound of one
//! request. Every result begins with the moment it was worked out; a time is written as a moment with how long ago it
//! was, and what the engine does not know is said as not known.
//!
//! The views built here are `item` ([`item`]), `items` ([`items`]), `text` ([`text`]), `recent` ([`recent`]),
//! `order` ([`order`]), `layer` ([`layer`]), `search` ([`search`]), `observations` ([`observations`]), `owner` ([`owner`]),
//! `pulls` ([`pulls`]), `main` ([`main`]) and `accounts` ([`accounts`]). `pulls` reads the host of the asking work's project, which the loop reads
//! once for the request, off the loop, before the views are worked out ([`service::HostRead`]).

mod accounts;
mod item;
mod items;
mod layer;
mod main;
mod messages;
mod observations;
mod order;
mod owner;
mod pulls;
mod recent;
mod search;
mod text;

use std::cell::OnceCell;
use std::sync::Arc;

use driver::{AtOnce, Driver, OwnerWaitStatus, UncheckedWait};
use flow::agents::{Tool, ViewBounds, fill};
use serde_json::{Map, Value};
use service::item_text::cut_at;
use service::{AccountProgram, HostRead};
use store::{ItemNumber, WorkNumber};
use work::{Actor, Time};

use crate::ended::Shown;
use crate::works::{Failure, Halt, Maker, Now, Obstacle, Outages, Pauser, Summary, Waited, pause_actor};

/// The least room a view is run in: enough for the view of an item to say, for each of its parts, that it is cut and
/// how to ask for the rest. A view that would have less is not run, and is named as past the bound of the request.
const LEAST_ROOM: usize = 2048;

/// The views a request may name, each by its key.
const VIEWS: [&str; 14] = [
    "item",
    "items",
    "text",
    "recent",
    "order",
    "layer",
    "search",
    "observations",
    "owner",
    "pulls",
    "main",
    "accounts",
    "messages",
    "queue",
];

/// The views of the tool `look`, in the words of its file, as the engine's loop asks for them.
#[derive(Clone)]
pub struct Looking {
    tool: Tool,
    bounds: ViewBounds,
    /// The levels of the settings in force, among what they give: a view takes them as it begins.
    standing: Arc<service::Swap<service::Standing>>,
    /// What each agents' program says of its accounts: the list the Settings page reads, so that the view of the
    /// accounts and the page say the same of whether a program says usage.
    account_programs: Arc<service::Swap<Vec<AccountProgram>>>,
}

impl Looking {
    /// The views in the words of this file of the tool, the rounds of the works at the levels in the cell, the accounts'
    /// programs as the carriers give them; both cells are replaced as settings are put in force while the engine runs.
    /// Refused where the file gives no bounds, as a view could then give anything.
    pub fn live(
        tool: Tool,
        standing: Arc<service::Swap<service::Standing>>,
        account_programs: Arc<service::Swap<Vec<AccountProgram>>>,
    ) -> Result<Looking, String> {
        let bounds =
            (tool.bounds.clone()).ok_or_else(|| "the file of the tool `look` gives no `[bounds]`".to_string())?;
        Ok(Looking {
            tool,
            bounds,
            standing,
            account_programs,
        })
    }
}

/// A view as a request names it.
#[derive(Clone, Debug, PartialEq, Eq)]
enum View {
    /// The item of this number, whole, or one of its parts from a byte of it on, the course read before a time where
    /// one is asked.
    Item {
        item: u64,
        part: Option<item::Asked>,
    },
    Recipients(ItemNumber),
    /// The tree of the asking work's project, or the tree under the item of this number.
    Items {
        under: Option<u64>,
    },
    /// A version of a block of an item, the latest where none is named, from a byte of it on.
    Text {
        item: u64,
        block: String,
        version: Option<u64>,
        from: usize,
        numbered: bool,
    },
    Messages {
        start: store::MessageCursor,
        filter: store::MessageFilter,
    },
    /// What happened to the project's items in the last days of this number, none naming the bound's, up to a moment,
    /// in milliseconds since 1970, where one is named.
    Recent {
        days: u64,
        to: Option<u64>,
    },
    /// The project's items not ended in the order its free slots go to them, each with how it stands, and its slots.
    Order,
    /// The items the item of this number depends on, in their order, each with how it stands; the project's root where
    /// the number is 0.
    Layer {
        parent: u64,
    },
    /// Where a text is mentioned: in the asking work's project, or in another project's titles and backgrounds; in
    /// every item where `ended` says, else in those not ended.
    Search {
        text: String,
        ended: bool,
        project: Option<String>,
    },
    /// The project's observations no item has taken in, of the tag where one is named, the newest first and numbered
    /// at most `to` where that is named, or the oldest first, numbered above `after` where that is named.
    Observations {
        tag: Option<String>,
        order: observations::Order,
        /// At most this many, where named.
        count: Option<usize>,
    },
    /// One observation whole, from a byte of its text on.
    Observation {
        number: u64,
        from: usize,
    },
    /// What in the project waits on the owner.
    Owner {
        wait: Option<String>,
    },
    Reserved {
        after: Option<owner::ReservationCursor>,
    },
    /// The open pull requests and the branches of the asking work's project on its host, from where one is named.
    Pulls(pulls::From),
    Queue,
    /// Main of the asking work's project: its head, whether it is red, and its nightly workflows.
    Main,
    /// The accounts the agents' programs run under, whichever project asks.
    Accounts,
}

struct ParsedViews {
    names: Vec<String>,
    views: Vec<Result<View, String>>,
}

impl service::Views for Looking {
    fn prepare_call(
        self: Arc<Self>,
        driver: &Driver,
        asking: (WorkNumber, Option<&str>),
        call: decide::HaltId,
        input: &str,
    ) -> service::PreparedViews {
        let tool = driver
            .call_tool_file(asking.0, call, service::LOOK)
            .map_err(|_| "queue_definition_unread")
            .and_then(|text| text.ok_or("queue_definition_missing"))
            .and_then(|text| toml::from_str(&text).map_err(|_| "queue_definition_invalid"))
            .and_then(|tool| {
                Self::live(tool, self.standing.clone(), self.account_programs.clone())
                    .map_err(|_| "queue_definition_no_bounds")
            });
        match tool {
            Ok(looking) => Arc::new(looking).prepare(driver, asking.1, input),
            Err(why) => service::PreparedViews {
                reads: service::ViewReads::default(),
                render: Box::new(move |_, _, _, _, _| {
                    // default: a legacy installed definition can lack the specific words but must have "unknown".
                    let words = self.tool.texts.get(why).unwrap_or_else(|| &self.tool.texts["unknown"]);
                    (words.clone(), Vec::new())
                }),
            },
        }
    }

    // Keep the view's bounds and cut notices. Leave conversation out of the automatic
    // view so the service can supply just the messages the architect was sent.
    fn item(&self, driver: &Driver, now: Time, asking: (WorkNumber, Option<&str>), item: ItemNumber) -> String {
        let request = serde_json::json!([{ "item": item.0 }]);
        self.look_views(
            driver,
            now,
            (asking.0, asking.1, None),
            &self.parse(asking.1, &request.to_string()),
            None,
            true,
        )
        .0
    }
}

impl Looking {
    /// Prepare views using this tool definition.
    pub fn prepare(self: Arc<Self>, driver: &Driver, project: Option<&str>, input: &str) -> service::PreparedViews {
        let parsed = self.parse(project, input);
        let reads = match (&parsed, project) {
            (Ok(parsed), Some(project)) => self.host_reads(driver, project, parsed),
            // default: unreadable requests and requests with no project have no host to read.
            _ => service::ViewReads::default(),
        };
        let render: service::RenderViews = Box::new(move |driver, now, (work, project), halt, host| {
            self.look_views(driver, now, (work, project, Some(halt)), &parsed, host, false)
        });
        service::PreparedViews { reads, render }
    }

    pub fn look(
        &self,
        driver: &Driver,
        now: Time,
        asking: (WorkNumber, Option<&str>),
        input: &str,
        host: Option<&HostRead>,
    ) -> String {
        let parsed = self.parse(asking.1, input);
        self.look_views(driver, now, (asking.0, asking.1, None), &parsed, host, false)
            .0
    }

    fn host_reads(&self, driver: &Driver, project: &str, parsed: &ParsedViews) -> service::ViewReads {
        let mut reads = service::ViewReads::default();
        let mut items = std::collections::BTreeSet::new();
        for view in &parsed.views {
            // default: a refused view requests no host reads and its error stays in the result.
            let Ok(view) = view else {
                continue;
            };
            match view {
                View::Pulls(_) => reads.pulls = true,
                View::Queue => reads.queue = true,
                View::Item { item, part } if part.as_ref().is_none_or(|part| part.name == "pull") => {
                    if let Some(work) = driver.work_of_item(ItemNumber(*item))
                        && let Some(kept) = driver.work(work)
                        && kept.item.project.as_deref() == Some(project)
                        && driver::changes::placed(kept.flow, kept.work)
                    {
                        items.insert(work);
                    }
                }
                _ => {}
            }
        }
        if !reads.pulls {
            reads.items.extend(items);
        }
        reads
    }

    fn parse(&self, project: Option<&str>, input: &str) -> Result<ParsedViews, String> {
        let asked = match serde_json::from_str::<Value>(input) {
            Ok(Value::Array(views)) => views,
            Ok(view @ Value::Object(_)) => vec![view],
            Ok(other) => return Err(shortened(&other.to_string(), 200).to_string()),
            Err(error) => return Err(error.to_string()),
        };
        let said = Said {
            tool: &self.tool,
            bounds: &self.bounds,
            now: Time(0),
            project,
            host: None,
            automatic: false,
            shared: OnceCell::new(),
        };
        let names = asked
            .iter()
            .map(|view| {
                let name = view.to_string();
                if view.get("messages").is_some() && name.len() > LEAST_ROOM {
                    format!("{}…", &name[..name.floor_char_boundary(LEAST_ROOM)])
                } else {
                    name
                }
            })
            .collect();
        let views = asked
            .iter()
            .take(self.bounds.views)
            .map(|view| read(&said, view))
            .collect();
        Ok(ParsedViews { names, views })
    }

    fn look_views(
        &self,
        driver: &Driver,
        now: Time,
        (work, project, halt): (WorkNumber, Option<&str>, Option<decide::HaltId>),
        parsed: &Result<ParsedViews, String>,
        host: Option<&HostRead>,
        automatic: bool,
    ) -> (String, Vec<decide::records::WaitDisposition>) {
        let said = Said {
            tool: &self.tool,
            bounds: &self.bounds,
            now,
            project,
            host,
            automatic,
            shared: OnceCell::new(),
        };
        let ParsedViews { names, views } = match parsed {
            Ok(parsed) => parsed,
            Err(error) => return (said.text("unreadable", &[("error", error)]), Vec::new()),
        };
        let most = views.len();
        let past_count = (names.len() > most).then(|| {
            let views = names[most..].join(", ");
            said.text(
                "past_count",
                &[("most", &self.bounds.views.to_string()), ("views", &views)],
            )
        });
        let total = self.bounds.total.to_string();
        let past_total = |views: &[String]| said.text("past_total", &[("bytes", &total), ("views", &views.join(", "))]);
        let mut out = said.text("worked_out", &[("at", &engine_log::utc(now.0))]);
        let intro = out.len();
        let mut not_run: Vec<String> = Vec::new();
        let mut waits = Vec::new();
        for (at, view) in views.iter().enumerate() {
            let heading = said.text("view", &[("view", &names[at])]);
            // What the result would still need were this view and every one after it not run: the line that names them,
            // and the line of those past the most views of a request.
            // default: where no view is past the most a request holds, no line says so.
            let counted = past_count.as_ref().map_or(0, |line| line.len() + 2);
            let tail = past_total(&names[at..most]).len() + 2 + counted;
            let room = |prefix, tail| self.bounds.total.saturating_sub(prefix + 2 + heading.len() + 1 + tail);
            let left = room(out.len(), tail);
            if !not_run.is_empty() || left < LEAST_ROOM {
                not_run.push(names[at].clone());
                continue;
            }
            let alone = || room(intro, past_total(&names[at..=at]).len() + 2);
            // A view that met a work whose records cannot be read says that, and not what it made of the others.
            let given = match driver.reading(|| self.view(driver, &said, view, (left, alone), (work, halt), &mut waits))
            {
                Ok(given) => given,
                Err(failed) => said.text("refused", &[("why", &service::failed_words(&failed))]),
            };
            out.push_str("\n\n");
            out.push_str(&heading);
            out.push('\n');
            out.push_str(given.trim_end());
        }
        if !not_run.is_empty() {
            out.push_str("\n\n");
            out.push_str(&past_total(&not_run));
        }
        if let Some(line) = past_count {
            out.push_str("\n\n");
            out.push_str(&line);
        }
        (out, waits)
    }

    /// What the view gives, in at most `left` bytes and at most its own bound: or why it is not given.
    fn view(
        &self,
        driver: &Driver,
        said: &Said<'_>,
        view: &Result<View, String>,
        (left, alone): (usize, impl FnOnce() -> usize),
        (work, halt): (WorkNumber, Option<decide::HaltId>),
        waits: &mut Vec<decide::records::WaitDisposition>,
    ) -> String {
        let (standing, account_programs) = (self.standing.get(), self.account_programs.get());
        let levels = &standing.levels;
        match view.clone() {
            Err(why) => said.text("refused", &[("why", &why)]),
            Ok(View::Item { item, part }) => item::view(driver, levels, said, (item, part), left.min(self.bounds.item)),
            Ok(View::Recipients(item)) => {
                let room = left.min(self.bounds.item);
                let result = item::recipients(driver, said, item, (room, || alone().min(self.bounds.item)));
                said.bounded(result, room)
            }
            Ok(View::Items { under }) => items::view(driver, levels, said, under, left.min(self.bounds.items)),
            Ok(View::Text {
                item,
                block,
                version,
                from,
                numbered,
            }) => {
                let room = left.min(self.bounds.text);
                let view = text::view(driver, said, (item, &block, version, from, numbered), room);
                if numbered { said.bounded(view, room) } else { view }
            }
            Ok(View::Messages { start, filter }) => {
                // default: older tool files have only the item bound for a talk view.
                let room = left.min(self.bounds.messages.unwrap_or(self.bounds.item));
                said.bounded(messages::view(driver, said, start, &filter, room), room)
            }
            Ok(View::Recent { days, to }) => recent::view(driver, said, (days, to), left.min(self.bounds.recent)),
            Ok(View::Order) => order::view(driver, levels, said, left.min(self.bounds.order)),
            Ok(View::Layer { parent }) => layer::view(driver, levels, said, parent, left.min(self.bounds.layer)),
            Ok(View::Search { text, ended, project }) => search::view(
                driver,
                said,
                (&text, ended, project.as_deref()),
                left.min(self.bounds.search),
            ),
            Ok(View::Observations { tag, order, count }) => observations::list(
                driver,
                said,
                (tag.as_deref(), order, count),
                left.min(self.bounds.observations),
            ),
            Ok(View::Observation { number, from }) => observations::one(
                driver,
                said,
                (number, from),
                (left.min(self.bounds.observations), || {
                    alone().min(self.bounds.observations)
                }),
            ),
            Ok(View::Reserved { after }) => owner::reserved(
                driver,
                said,
                after,
                (left.min(self.bounds.owner), || alone().min(self.bounds.owner)),
            ),
            Ok(View::Owner { wait: None }) => owner::view(driver, levels, said, left.min(self.bounds.owner)),
            Ok(View::Owner { wait: Some(reference) }) => {
                let checked = driver.check_owner_wait(work, halt, &reference, &said.shared);
                let held_at_fault = matches!(
                    checked.status,
                    OwnerWaitStatus::Undetermined(UncheckedWait::HeldAtFault)
                );
                let current = checked.current.and_then(|(number, decision, holder)| {
                    let kept = driver.work(number)?;
                    let at_once = said.at_once(driver);
                    let outages = Outages::of(at_once);
                    let standings = driver.standings();
                    Some((
                        kept,
                        Now::from_decision(kept, &decision, holder, driver, (at_once, &standings), &outages),
                    ))
                });
                let (mut line, proof) = match checked.status {
                    OwnerWaitStatus::Waiting(why) => (
                        said.text("exact_wait_open", &[("wait", &reference), ("why", &why)]),
                        None,
                    ),
                    OwnerWaitStatus::Gone(proof) => (
                        said.text("exact_wait_gone", &[("wait", &reference)]),
                        checked.delivered.then_some(proof),
                    ),
                    OwnerWaitStatus::Unrecognized => (said.text("exact_wait_unrecognized", &[]), None),
                    OwnerWaitStatus::Undetermined(reason) => (
                        said.unchecked_wait(&reference, reason, current.as_ref().map(|(_, now)| now)),
                        None,
                    ),
                };
                if !held_at_fault && let Some((kept, now)) = current {
                    let paused_by = pause_actor(kept.work);
                    let state = said.doing_now(&Shown::Whole(kept), &now, paused_by.as_ref(), true);
                    line.push('\n');
                    line.push_str(&said.text("now", &[("now", &state)]));
                }
                if line.len() > left.min(self.bounds.owner) {
                    return said.text("exact_wait_cut", &[]);
                }
                waits.extend(proof);
                line
            }
            Ok(View::Pulls(from)) => pulls::view(driver, said, &from, (left.min(self.bounds.pulls), self.bounds.pulls)),
            Ok(View::Queue) => match self.bounds.queue {
                Some(bound) => queue_view(said, left.min(bound)),
                None => said.text("queue_unavailable", &[]),
            },
            Ok(View::Main) => main::view(driver, said, (left.min(self.bounds.main), self.bounds.main)),
            Ok(View::Accounts) => accounts::view(driver, &account_programs, said, left.min(self.bounds.accounts)),
        }
    }
}

fn queue_view(said: &Said<'_>, room: usize) -> String {
    let Some(result) = said.host.and_then(|host| host.queue.as_ref()) else {
        return said.text("queue_unavailable", &[]);
    };
    let reading = match result {
        Ok(reading) => reading,
        Err(issue) => return said.text("queue_failed", &[("why", &queue_issue(said, *issue))]),
    };
    let mut lines = vec![said.text(
        "queue_interval",
        &[
            ("began", &engine_log::utc(reading.began.0)),
            ("ended", &engine_log::utc(reading.ended.0)),
        ],
    )];
    let mut total = service::QueueCounts::default();
    let mut incomplete = false;
    for (repository, counts) in &reading.repositories {
        lines.push(said.text("queue_repository", &[("repository", repository)]));
        if counts.observed {
            total.observed = true;
            let line = queue_counts(said, counts);
            if !counts.gaps.is_empty() {
                lines.push(said.text("queue_partial", &[]));
            }
            lines.push(line);
            total.self_hosted += counts.self_hosted;
            total.other += counts.other;
            total.no_labels += counts.no_labels;
        }
        for gap in &counts.gaps {
            incomplete = true;
            let reason = queue_issue(said, gap.issue);
            let why = match gap.list {
                Some(service::QueueList::Runs(status)) => {
                    said.text("queue_run_list", &[("status", status), ("why", &reason)])
                }
                Some(service::QueueList::Jobs) => said.text("queue_job_list", &[("why", &reason)]),
                None => reason,
            };
            lines.push(said.text("queue_gap", &[("why", &why)]));
        }
        if lines.iter().map(|line| line.len() + 1).sum::<usize>() > room {
            return said.text("queue_cut", &[]);
        }
    }
    if total.observed {
        lines.push(said.text(if incomplete { "queue_partial" } else { "queue_total" }, &[]));
        lines.push(queue_counts(said, &total));
    }
    let output = lines.join("\n");
    if output.len() > room {
        return said.text("queue_cut", &[]);
    }
    output
}

fn queue_issue(said: &Said<'_>, issue: service::QueueIssue) -> String {
    use service::QueueIssue::*;
    let key = match issue {
        ReaderUnavailable => "queue_no_reader",
        NoGitHub => "queue_no_github",
        Clock => "queue_no_time",
        TaskFailed => "queue_task_failed",
        HostUnavailable => "queue_no_host",
        RequestLimit => "queue_request_limit",
        PageLimit => "queue_page_limit",
        Access => "queue_access",
        Http(status) => return said.text("queue_http", &[("status", &status.to_string())]),
        Unreadable => "queue_unreadable",
        MissingList => "queue_missing_list",
        MissingTotal => "queue_missing_total",
        ChangedTotal => "queue_changed_total",
        OversizedPage => "queue_oversized_page",
        UnreadableEntry => "queue_unreadable_entry",
        ConflictingEntry => "queue_conflicting_entry",
        DistinctTotal => "queue_distinct_total",
    };
    said.text(key, &[])
}

fn queue_counts(said: &Said<'_>, counts: &service::QueueCounts) -> String {
    said.text(
        "queue_counts",
        &[
            (
                "total",
                &(counts.self_hosted + counts.other + counts.no_labels).to_string(),
            ),
            ("self_hosted", &counts.self_hosted.to_string()),
            ("other", &counts.other.to_string()),
            ("no_labels", &counts.no_labels.to_string()),
        ],
    )
}

/// The view a request names, or why it cannot be read, in the words of the tool's file.
fn read(said: &Said<'_>, view: &Value) -> Result<View, String> {
    let views = VIEWS
        .into_iter()
        .filter(|&name| !matches!(name, "messages" | "queue") || said.tool.look_property(name));
    let no_view = || said.text("no_view", &[("views", &ticked(&views.clone().collect::<Vec<_>>()))]);
    let Some(object) = view.as_object() else {
        return Err(no_view());
    };
    let named: Vec<&str> = views.clone().filter(|name| object.contains_key(*name)).collect();
    let name = match named.as_slice() {
        [] => return Err(no_view()),
        [one] => *one,
        more => return Err(said.text("two_views", &[("views", &ticked(more))])),
    };
    let takes: &[&str] = match name {
        "item" => &["part", "from", "before"],
        "text" => &["block", "version", "from", "numbered"],
        "messages" => &["sender", "recipient", "since", "before", "after_item", "after_message"],
        "recent" => &["to"],
        "search" => &["ended", "project"],
        "owner" => &["wait", "reserved", "after_reservation"],
        "observations" => &["tag", "to", "from", "oldest", "after", "count"],
        "pulls" => &["after", "after_branch"],
        _ => &[],
    };
    let more: Vec<&str> = (object.keys().map(String::as_str))
        .filter(|key| *key != name && (!takes.contains(key) || *key == "numbered" && !said.tool.look_property(key)))
        .collect();
    if !more.is_empty() {
        return Err(said.text("not_taken", &[("view", name), ("keys", &ticked(&more))]));
    }
    let whole = |key: &str| number(said, object, key);
    let named_by = |key: &str| -> Result<Option<String>, String> {
        match object.get(key) {
            None => Ok(None),
            Some(Value::String(text)) => Ok(Some(text.clone())),
            Some(other) => Err(not_a_value(said, key, other)),
        }
    };
    // A byte a part or a text is read from: past what a machine's memory can hold is past the end of any.
    let from = |key: &str| -> Result<usize, String> {
        // default: with no `from` a part or a text is read from its start; a byte no text reaches is read as the
        // largest, which is past the end of any.
        Ok(whole(key)?.map_or(0, |from| usize::try_from(from).unwrap_or(usize::MAX)))
    };
    // A key the view takes only with another value of its own key than the one it holds.
    let not_with = |key: &str| {
        let value = shortened(&object[name].to_string(), 200);
        said.text("not_with", &[("key", key), ("view", name), ("value", &value)])
    };
    // The number the view's own key holds: only `search` holds a text, and reads it below.
    let own = match name {
        "search" => 0,
        // default: the view's own key is there, as `named` found it, so its number is read from it.
        _ => whole(name)?.unwrap_or_default(),
    };
    match name {
        "item" => match (named_by("part")?, object.contains_key("from"), whole("before")?) {
            (None, true, _) => {
                let keys = said.text("from_without_part", &[]);
                Err(said.text("not_taken", &[("view", name), ("keys", &keys)]))
            }
            (None, false, None) => Ok(View::Item { item: own, part: None }),
            (Some(part), has_from, before) if part == "recipients" && said.tool.look_part(&part) => {
                if has_from || before.is_some() {
                    return Err(said.text("recipients_no_position", &[]));
                }
                Ok(View::Recipients(ItemNumber(own)))
            }
            (Some(part), ..) if !item::PARTS.contains(&part.as_str()) => {
                Err(said.text("no_part", &[("part", &part), ("parts", &ticked(&item::PARTS))]))
            }
            // Only the course is read a page at a time before a time.
            (None, _, Some(_)) => {
                let keys = said.text("before_not_course", &[]);
                Err(said.text("not_taken", &[("view", name), ("keys", &keys)]))
            }
            (Some(part), _, Some(_)) if part != "course" => {
                let keys = said.text("before_not_course", &[]);
                Err(said.text("not_taken", &[("view", name), ("keys", &keys)]))
            }
            (Some(part), _, before) => Ok(View::Item {
                item: own,
                part: Some(item::Asked {
                    name: part,
                    from: from("from")?,
                    before,
                }),
            }),
        },
        "items" => Ok(View::Items {
            under: (own != 0).then_some(own),
        }),
        "messages" => {
            if own != 0 {
                return Err(not_a_value(said, name, &object[name]));
            }
            let start = match (whole("after_item")?, whole("after_message")?) {
                (None, None) => store::MessageCursor {
                    item: ItemNumber(1),
                    after: 0,
                },
                (Some(item), Some(after)) if item > 0 && item <= i64::MAX as u64 && after <= i64::MAX as u64 => {
                    store::MessageCursor {
                        item: ItemNumber(item),
                        after,
                    }
                }
                _ => return Err(said.text("messages_cursor", &[])),
            };
            let role = |key| {
                named_by(key)?
                    .map(|name| {
                        work::talk::Who::named(&name)
                            .filter(|_| !name.chars().any(char::is_control))
                            .ok_or_else(|| not_a_value(said, key, &object[key]))
                    })
                    .transpose()
            };
            let (since, before) = (whole("since")?, whole("before")?);
            if since.zip(before).is_some_and(|(since, before)| since > before) {
                return Err(said.text("messages_time", &[]));
            }
            Ok(View::Messages {
                start,
                filter: store::MessageFilter {
                    sender: role("sender")?,
                    recipient: role("recipient")?,
                    since,
                    before,
                },
            })
        }
        "recent" => Ok(View::Recent {
            days: own,
            to: whole("to")?,
        }),
        // A view of the asking work's own project, or of the installation's accounts, takes no number but 0, which
        // names none.
        "order" | "owner" | "pulls" | "main" | "accounts" | "queue" if own != 0 => {
            Err(not_a_value(said, name, &object[name]))
        }
        "order" => Ok(View::Order),
        "layer" => Ok(View::Layer { parent: own }),
        "owner" => match object.get("reserved") {
            Some(Value::Bool(true)) if !object.contains_key("wait") => {
                let after = named_by("after_reservation")?
                    .map(|cursor| {
                        owner::reservation_cursor(&cursor)
                            .ok_or_else(|| not_a_value(said, "after_reservation", &object["after_reservation"]))
                    })
                    .transpose()?;
                Ok(View::Reserved { after })
            }
            Some(_) => Err(not_a_value(said, "reserved", &object["reserved"])),
            None if object.contains_key("after_reservation") => Err(not_with("after_reservation")),
            None => Ok(View::Owner {
                wait: named_by("wait")?,
            }),
        },
        "pulls" => {
            let from = pulls::From {
                after: whole("after")?,
                after_branch: named_by("after_branch")?,
            };
            match (&from.after, &from.after_branch) {
                (Some(_), Some(_)) => {
                    let keys = said.text("after_with_after_branch", &[]);
                    Err(said.text("not_taken", &[("view", name), ("keys", &keys)]))
                }
                _ => Ok(View::Pulls(from)),
            }
        }
        "queue" => Ok(View::Queue),
        "main" => Ok(View::Main),
        "accounts" => Ok(View::Accounts),
        "search" => {
            // default: the view's own key is there, as `named` found it.
            let text = named_by(name)?.unwrap_or_default();
            if text.trim().is_empty() {
                return Err(said.text("no_words", &[]));
            }
            let ended = match object.get("ended") {
                None => false,
                Some(Value::Bool(ended)) => *ended,
                Some(other) => return Err(not_a_value(said, "ended", other)),
            };
            Ok(View::Search {
                text,
                ended,
                project: named_by("project")?,
            })
        }
        "observations" => match own {
            0 if object.contains_key("from") => Err(not_with("from")),
            0 => {
                let oldest = match object.get("oldest") {
                    None => false,
                    Some(Value::Bool(oldest)) => *oldest,
                    Some(other) => return Err(not_a_value(said, "oldest", other)),
                };
                let (to, after) = (whole("to")?, whole("after")?);
                let order = match (oldest, to, after) {
                    (true, Some(_), _) => {
                        let keys = said.text("to_with_oldest", &[]);
                        return Err(said.text("not_taken", &[("view", name), ("keys", &keys)]));
                    }
                    (true, None, after) => observations::Order::Oldest { after },
                    (false, _, Some(_)) => {
                        let keys = said.text("after_without_oldest", &[]);
                        return Err(said.text("not_taken", &[("view", name), ("keys", &keys)]));
                    }
                    (false, to, None) => observations::Order::Newest { to },
                };
                let count = match whole("count")? {
                    Some(0) => return Err(not_a_value(said, "count", &object["count"])),
                    // default: a count past what memory holds is past every list.
                    count => count.map(|count| usize::try_from(count).unwrap_or(usize::MAX)),
                };
                Ok(View::Observations {
                    tag: named_by("tag")?,
                    order,
                    count,
                })
            }
            _ => match ["tag", "to", "oldest", "after", "count"]
                .into_iter()
                .find(|key| object.contains_key(*key))
            {
                Some(key) => Err(not_with(key)),
                None => Ok(View::Observation {
                    number: own,
                    from: from("from")?,
                }),
            },
        },
        _ => match named_by("block")? {
            None => Err(said.text("no_block", &[])),
            Some(block) => {
                let numbered = match object.get("numbered") {
                    None => false,
                    Some(Value::Bool(numbered)) => *numbered,
                    Some(other) => return Err(not_a_value(said, "numbered", other)),
                };
                let version = whole("version")?;
                let from = from("from")?;
                if numbered && from > 0 && version.is_none() {
                    return Err(said.text("numbered_needs_version", &[]));
                }
                Ok(View::Text {
                    item: own,
                    block,
                    version,
                    from,
                    numbered,
                })
            }
        },
    }
}

/// The whole number a key of the view holds, none where it holds none, or why what it holds is not one.
fn number(said: &Said<'_>, object: &Map<String, Value>, key: &str) -> Result<Option<u64>, String> {
    match object.get(key) {
        None => Ok(None),
        Some(value) => value.as_u64().map(Some).ok_or_else(|| not_a_value(said, key, value)),
    }
}

/// Why the key holds a value of a kind it does not take.
fn not_a_value(said: &Said<'_>, key: &str, value: &Value) -> String {
    said.text(
        "not_a_value",
        &[("key", key), ("value", &shortened(&value.to_string(), 200))],
    )
}

/// Names, each between backticks, joined by commas.
fn ticked(names: &[&str]) -> String {
    let ticked: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
    ticked.join(", ")
}

/// At most `most` characters of a text, as a line of the tree gives a text someone wrote, ended by `…` where it was
/// cut; and on one line.
fn shortened(text: &str, most: usize) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match line.char_indices().nth(most) {
        Some((at, _)) => format!("{}…", &line[..at]),
        None => line,
    }
}

/// A duration in its two largest units, as the owner's page writes one: 2d 03h, 2h 05m, 3m 07s, 41s.
fn ago(ms: u64) -> String {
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

/// A head and as many of the lines after it as fit in `room` bytes, each ending in a line's end. Where some do not fit,
/// those given end before the first that does not, and the note `left` makes of that line's place follows them: room
/// for the note is kept after each line given that has lines after it, so the note always fits where the head and the
/// first note do.
fn fit(head: &str, lines: &[String], room: usize, left: impl Fn(usize) -> String) -> String {
    let mut out = format!("{head}\n");
    for (at, line) in lines.iter().enumerate() {
        let after = match at + 1 < lines.len() {
            true => left(at + 1).len() + 1,
            false => 0,
        };
        if out.len() + line.len() + 1 + after > room {
            out.push_str(&left(at));
            out.push('\n');
            return out;
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// Lines given whole where they fit in `room` bytes, and else as many as fit before a line that says how many are left:
/// of a view that has no part to ask for, whose rest is given by asking it alone in a request where the request's
/// other views left it less than its `bound`, and by no view where they did not.
fn fitted(said: &Said<'_>, lines: &[String], (room, bound): (usize, usize)) -> String {
    let whole = lines.join("\n");
    if whole.len() <= room {
        return whole;
    }
    let name = match room < bound {
        true => "left_alone",
        false => "left_bound",
    };
    let mut out = String::new();
    for (at, line) in lines.iter().enumerate() {
        let (count, bytes) = ((lines.len() - at).to_string(), room.to_string());
        let left = said.text(name, &[("count", &count), ("bytes", &bytes)]);
        if out.len() + line.len() + 1 + left.len() > room {
            out.push_str(&left);
            return out;
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// At most the first twelve characters of a commit's whole name, which name it among a repository's commits.
fn short(commit: &str) -> &str {
    // default: a name of twelve characters or fewer is given whole.
    commit.char_indices().nth(12).map_or(commit, |(at, _)| &commit[..at])
}

/// The byte of `text` a read from `from` begins at: the start of the character it falls in.
fn char_start(text: &str, from: usize) -> usize {
    let mut at = from.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}

/// What the views say, in the words of the tool's file, as they stand at the moment they are worked out, for a work of
/// this project.
pub(crate) struct Said<'a> {
    tool: &'a Tool,
    bounds: &'a ViewBounds,
    now: Time,
    /// The project of the asking work's item; none where it is of none.
    project: Option<&'a str>,
    /// What the host of that project said, where the loop read it for the request.
    host: Option<&'a HostRead>,
    /// The service supplies only the addressed messages with an automatic view.
    automatic: bool,
    shared: OnceCell<AtOnce>,
}

impl Said<'_> {
    fn at_once(&self, driver: &Driver) -> &AtOnce {
        self.shared.get_or_init(|| driver.at_once())
    }

    /// A text of the tool's file, its places filled.
    fn text(&self, name: &str, places: &[(&str, &str)]) -> String {
        // default: the texts the file must hold are required by `TOOL_TEXTS` as it is read, so a missing one is a file
        // the engine refused.
        let text = self.tool.texts.get(name).map(String::as_str).unwrap_or_default();
        fill(text, places)
    }

    fn bounded(&self, result: String, room: usize) -> String {
        if result.len() <= room {
            return result;
        }
        let mut incomplete = self.text("view_too_small", &[]);
        incomplete.truncate(incomplete.floor_char_boundary(room.min(incomplete.len())));
        incomplete
    }

    fn unchecked_wait(&self, reference: &str, reason: UncheckedWait, now: Option<&Now>) -> String {
        let text = |name| self.text(name, &[]);
        let why = match (reason, now) {
            (UncheckedWait::HeldAtFault, Some(Now::Fault { words })) => {
                let clause = self.text("now_fault", &[("words", &self.free(words, true))]);
                self.text("now", &[("now", &clause)])
            }
            (UncheckedWait::HeldAtFault | UncheckedWait::NoState, _) => text("exact_wait_no_state"),
            (UncheckedWait::NoHistory, _) => text("exact_wait_no_history"),
            (UncheckedWait::EarlierFlow, _) => text("exact_wait_earlier_flow"),
            (UncheckedWait::WriteOrigin, _) => text("exact_wait_write_origin"),
            (UncheckedWait::WriteCheckLimit, _) => text("exact_wait_write_check_limit"),
            (UncheckedWait::NoEvidence, Some(Now::Round { .. } | Now::Next { .. })) => text("exact_wait_during_round"),
            (UncheckedWait::NoEvidence, _) => text("exact_wait_no_evidence"),
        };
        self.text("exact_wait_unknown", &[("wait", reference), ("why", &why)])
    }

    /// A time, in milliseconds since 1970, as a moment with how long ago it was, or how long until it where it is
    /// still to come.
    fn moment(&self, ms: u64) -> String {
        let at = engine_log::utc(ms);
        if ms > self.now.0 {
            let ahead = ago(ms - self.now.0);
            return self.text("moment_ahead", &[("at", &at), ("ahead", &ahead)]);
        }
        let ago = ago(self.now.0 - ms);
        self.text("moment", &[("at", &at), ("ago", &ago)])
    }

    /// A time as [`Said::moment`] writes it, or not known.
    fn moment_of(&self, ms: Option<u64>) -> String {
        // default: a time not known is said as not known.
        ms.map_or_else(|| self.text("unknown", &[]), |ms| self.moment(ms))
    }

    /// Who did a thing a person does, as the record keeps it.
    fn actor(&self, actor: Option<&Actor>) -> String {
        match actor {
            Some(Actor::Line { line, .. }) => line.clone(),
            Some(Actor::Owner) => self.text("owner", &[]),
            Some(Actor::Session(name)) => self.text("session", &[("name", name)]),
            Some(Actor::Architect { project, .. }) => self.text("architect", &[("project", project)]),
            None => self.text("actor_unknown", &[]),
        }
    }

    /// Whether an item of this project is of the asking work's own.
    fn own(&self, project: Option<&str>) -> bool {
        project == self.project
    }

    /// An item as a view writes it: its number and title, with its project where it is not the asking work's.
    fn named(&self, item: u64, title: &str, project: Option<&str>) -> String {
        let named = self.text(
            "named",
            &[("item", &store::ItemNumber(item).to_string()), ("title", title)],
        );
        if self.own(project) {
            return named;
        }
        // default: an item added before items had projects is said to be of none.
        let project = project.map_or_else(|| self.text("no_project", &[]), str::to_string);
        self.text("other", &[("named", &named), ("project", &project)])
    }

    /// The item of this number as [`Said::named`] writes it, as the driver holds it; its title not known where the
    /// driver holds no such item.
    fn item_named(&self, driver: &Driver, item: u64) -> String {
        let work = driver.work_of_item(store::ItemNumber(item));
        match work.and_then(|work| driver.work_listed(work)) {
            Some(kept) => self.named(item, &kept.item.title, kept.item.project.as_deref()),
            None => {
                let unknown = self.text("unknown", &[]);
                self.text(
                    "named",
                    &[("item", &store::ItemNumber(item).to_string()), ("title", &unknown)],
                )
            }
        }
    }

    /// Items by their numbers, as items' numbers are written.
    fn items(&self, items: &[u64]) -> String {
        match items {
            [] => self.text("none", &[]),
            _ => (items
                .iter()
                .map(|item| store::ItemNumber(*item).to_string())
                .collect::<Vec<_>>())
            .join(", "),
        }
    }

    /// The note that says a part or a text is cut: how much is left, and the view that gives the rest.
    fn cut(&self, left: usize, ask: &Value) -> String {
        self.text("cut", &[("left", &left.to_string()), ("ask", &ask.to_string())])
    }

    /// A text someone wrote, whole, or shortened where `short` says, as a line of the tree gives it.
    fn free(&self, text: &str, short: bool) -> String {
        match short {
            true => shortened(text, self.bounds.reason),
            false => text.to_string(),
        }
    }

    /// A reason given, after its colon, cut at the characters a line of a list gives where it is longer; nothing where
    /// none was given.
    fn reason(&self, why: Option<&str>) -> String {
        match why {
            Some(why) if !why.trim().is_empty() => {
                self.text("why", &[("why", &shortened(why, self.bounds.line_chars))])
            }
            _ => String::new(),
        }
    }

    /// An observation as a view writes it: its number, with its title where it has one.
    fn observation(&self, number: u64, title: Option<&str>) -> String {
        let observation = self.text("observation", &[("number", &number.to_string())]);
        match title {
            Some(title) => self.text("observation_named", &[("observation", &observation), ("title", title)]),
            None => observation,
        }
    }

    /// Tags, joined by commas, or none.
    fn tags(&self, tags: &[String]) -> String {
        match tags.is_empty() {
            true => self.text("none", &[]),
            false => tags.join(", "),
        }
    }

    /// The asking work's project as a view names it: by its name, or as no project.
    fn project_name(&self) -> String {
        match self.project {
            Some(project) => project.to_string(),
            // A work of an item of no project reads the items of none, as the tree does.
            None => self.text("no_project", &[]),
        }
    }

    /// A reason given, after its colon, where it says something; nothing where none was given.
    fn why(&self, why: Option<&str>, short: bool) -> String {
        match why {
            Some(why) if !why.trim().is_empty() => self.text("why", &[("why", &self.free(why, short))]),
            _ => String::new(),
        }
    }

    /// What the work does now, as a clause; texts someone wrote in it shortened where `short` says, as in a line of the
    /// tree.
    fn doing(&self, of: &Shown<'_>, summary: &Summary, short: bool) -> String {
        self.doing_now(of, &summary.now, summary.paused_by.as_ref(), short)
    }

    fn doing_now(&self, of: &Shown<'_>, now: &Now, paused_by: Option<&Actor>, short: bool) -> String {
        match now {
            Now::Fault { words } => self.text("now_fault", &[("words", &self.free(words, short))]),
            Now::Broken { words } => self.text("now_broken", &[("words", &self.free(words, short))]),
            Now::Merged { time } => match of.people().outside.last() {
                Some(merge) => self.text(
                    "now_merged_outside",
                    &[
                        ("by", &self.actor(merge.by.as_ref())),
                        ("at", &self.moment_of(*time)),
                        ("why", &self.why(merge.why.as_deref(), short)),
                    ],
                ),
                None => self.text("now_merged", &[("at", &self.moment_of(*time))]),
            },
            Now::Completed { time } => self.text("now_completed", &[("at", &self.moment_of(*time))]),
            Now::Cancelled { time } => {
                let people = of.people();
                let cancel = people.cancels.last();
                let why = cancel.and_then(|cancel| cancel.why.as_deref());
                let by = cancel.and_then(|cancel| cancel.by.as_ref());
                self.text(
                    "now_cancelled",
                    &[
                        ("by", &self.actor(by)),
                        ("at", &self.moment_of(*time)),
                        ("why", &self.why(why, short)),
                    ],
                )
            }
            Now::Round { cell, since, .. } => {
                self.text("now_round", &[("cell", cell), ("since", &self.moment(*since))])
            }
            Now::Paused { at, by, ran, why, .. } => {
                let by = match by {
                    Pauser::Engine => self.text("engine", &[]),
                    Pauser::Owner => self.actor(paused_by),
                };
                let since = match of {
                    Shown::Whole(kept) => (kept.work.records.paused_since()).and_then(|at| kept.work.time_of(at)),
                    // A work that ended is not paused.
                    Shown::Ended(..) => None,
                };
                let since = since.map(|time| time.0);
                let name = if *ran { "now_paused" } else { "now_not_begun" };
                self.text(
                    name,
                    &[
                        ("cell", at),
                        ("by", &by),
                        ("since", &self.moment_of(since)),
                        ("why", &self.why(why.as_deref(), short)),
                    ],
                )
            }
            // The words agents are given of a work on hold are kept as they were: one waiting for more besides is said
            // as a wait, and one waiting for nothing else as on hold.
            Now::OnHold { at, on, .. } if !on.is_empty() => {
                let what: Vec<String> = on.iter().map(|waited| self.waited(waited, short)).collect();
                self.text(
                    "now_waits",
                    &[("cell", at), ("what", &what.join(&self.text("also", &[])))],
                )
            }
            Now::OnHold { at, .. } => self.text("now_on_hold", &[("cell", at)]),
            Now::OutOfScope { at, .. } => self.text("now_out_of_scope", &[("cell", at)]),
            Now::Waits { at, on } => {
                let what: Vec<String> = on.iter().map(|waited| self.waited(waited, short)).collect();
                self.text(
                    "now_waits",
                    &[("cell", at), ("what", &what.join(&self.text("also", &[])))],
                )
            }
            Now::Next { cell } => self.text("now_next", &[("cell", cell)]),
            Now::Stalled { at, why, .. } => self.text("now_stalled", &[("cell", at), ("why", &self.free(why, short))]),
        }
    }

    /// What a work waits for, as a clause.
    fn waited(&self, waited: &Waited, short: bool) -> String {
        match waited {
            Waited::Halt {
                halt,
                what,
                made,
                at,
                machine,
                held,
                ..
            } => match what {
                Halt::Tool { name, .. } => {
                    let how = match (held, machine, at) {
                        (Some(held), _, _) => self.text(
                            "call_held",
                            &[
                                ("until", &self.moment(held.until)),
                                ("obstacle", &self.obstacle(held.obstacle)),
                            ],
                        ),
                        (None, Some(machine), _) => self.text(
                            "call_machine",
                            &[("since", &self.moment(machine.since)), ("machine", &machine.machine)],
                        ),
                        (None, None, Some(link)) => self.text("call_at", &[("link", link)]),
                        (None, None, None) => String::new(),
                    };
                    self.text(
                        "waited_call",
                        &[
                            ("halt", &halt.to_string()),
                            ("tool", name),
                            ("at", &self.moment(*made)),
                            ("how", &how),
                        ],
                    )
                }
                Halt::Question { question, .. } => self.text("waited_question", &[("question", question)]),
                Halt::AtLimit { .. } => self.text("waited_at_limit", &[]),
                Halt::Wait { until, .. } => self.text("waited_wait", &[("until", &self.moment(*until))]),
            },
            Waited::Precondition { words, by, .. } => self.text(
                "waited_precondition",
                &[("by", &self.makers(by)), ("words", &self.free(words, short))],
            ),
            Waited::Exchange {
                sender,
                recipient,
                version,
                runs,
            } => self.text(
                "waited_exchange",
                &[
                    ("sender", sender),
                    ("recipient", recipient),
                    ("version", &version.to_string()),
                    ("runs", &runs.to_string()),
                ],
            ),
            Waited::Limit { runs, by } => self.text("waited_limit", &[("cell", by), ("runs", &runs.to_string())]),
            Waited::Calls { runs } => self.text("waited_calls", &[("runs", &runs.to_string())]),
            Waited::Left { runs, blocks } => self.text(
                "waited_left",
                &[("runs", &runs.to_string()), ("blocks", &blocks.join(", "))],
            ),
            Waited::Slot {} => self.text("waited_slot", &[]),
            Waited::Agents { outage } => {
                let (failure, why) = outage.down();
                let said = self.free(why, short);
                // default: a cause that is no account's, or one that names no account, is said as it was found.
                let why = match (outage.down_account(), failure) {
                    (Some(account), Failure::UsageLimit) => {
                        let windows = if outage.windows.is_empty() {
                            String::new()
                        } else {
                            format!(" ({})", outage.windows.join(", "))
                        };
                        let resets = match outage.resets {
                            // A time to come: said as the time alone, as a moment says how long ago it was.
                            Some(at) => format!(", resetting at {}", engine_log::utc(at)),
                            None => String::new(),
                        };
                        let own = if outage.own {
                            "; only the works pinned to it wait"
                        } else {
                            ""
                        };
                        format!("the usage limit of account {account}{windows} was reached{resets}{own}: {said}")
                    }
                    (Some(account), Failure::CannotRun) => format!("met under account {account}: {said}"),
                    _ => said,
                };
                self.text("waited_agents", &[("since", &self.moment(outage.since)), ("why", &why)])
            }
            Waited::UsageCeiling {
                account,
                ceiling,
                since,
                until,
            } => self.text(
                "waited_agents",
                &[
                    ("since", &self.moment(*since)),
                    (
                        "why",
                        &format!(
                            "{account} reached its {}% ceiling for {}; it is held until {}",
                            ceiling.percent,
                            ceiling.window,
                            engine_log::utc(*until)
                        ),
                    ),
                ],
            ),
            Waited::ProviderLimit {
                account,
                since,
                until,
                windows,
            } => {
                // default: windows the engine has not read leave the sentence without them.
                let windows = if windows.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", windows.join(", "))
                };
                let why = match until {
                    Some(at) => format!(
                        "the provider reported a usage limit for {account}{windows} until {}",
                        engine_log::utc(*at)
                    ),
                    None => format!("the provider reported a usage limit for {account}{windows}"),
                };
                self.text("waited_agents", &[("since", &self.moment(*since)), ("why", &why)])
            }
            Waited::Stopping { since } => self.text("waited_stopping", &[("since", &self.moment(*since))]),
            Waited::Answer { question } => self.text("waited_question", &[("question", question)]),
            Waited::Outside { source, cell, why } => self.text(
                "waited_outside",
                &[("source", source), ("cell", cell), ("why", &self.free(why, short))],
            ),
            Waited::Turn { holder, .. } => self.text("waited_turn", &[("work", &WorkNumber(*holder).to_string())]),
            Waited::Items { items } => self.text("waited_items", &[("items", &self.items(items))]),
            Waited::New { block, by } => self.text("waited_new", &[("by", &self.makers(by)), ("block", block)]),
            Waited::First { block, by } => self.text("waited_first", &[("by", &self.makers(by)), ("block", block)]),
            Waited::Gathering {
                until,
                gathered,
                versions,
                data,
            } => self.text(
                "waited_gathering",
                &[
                    // A time to come: said as the time alone, as a moment says how long ago it was.
                    ("until", &engine_log::utc(*until)),
                    ("versions", &versions.to_string()),
                    ("data", &data.join(", ")),
                    ("gathered", &gathered.to_string()),
                ],
            ),
        }
    }

    /// Who can make a precondition hold, or write a new version, each joined by `or`; not known where the flow names
    /// none.
    fn makers(&self, by: &[Maker]) -> String {
        if by.is_empty() {
            return self.text("makers_none", &[]);
        }
        let each: Vec<String> = (by.iter())
            .map(|maker| match maker {
                Maker::Owner => self.text("owner", &[]),
                Maker::Outside { source } => self.text("maker_source", &[("source", source)]),
                Maker::Cell { cell } => self.text("maker_cell", &[("cell", cell)]),
            })
            .collect();
        each.join(&self.text("or", &[]))
    }

    /// What kept the host from carrying a call out.
    fn obstacle(&self, obstacle: Obstacle) -> String {
        let name = match obstacle {
            Obstacle::Limit => "obstacle_limit",
            Obstacle::Fault => "obstacle_fault",
            Obstacle::NoRunner => "obstacle_no_runner",
            Obstacle::Network => "obstacle_network",
        };
        self.text(name, &[])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::works::{Checked, Found, Outage, Service, Until};

    #[test]
    fn a_look_says_when_the_write_check_reached_its_limit_even_during_a_round() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow");
        let mut beside = flow::agents::read(&root).expect("the files beside the flows read");
        let tool = beside.tools.remove("look").expect("the tool `look` has a file");
        let said = Said {
            tool: &tool,
            bounds: tool.bounds.as_ref().expect("the file gives bounds"),
            now: Time(0),
            project: None,
            host: None,
            automatic: false,
            shared: Default::default(),
        };
        let reference = "#2/write/approval";
        let next = Now::Next {
            cell: "plan".to_string(),
        };
        let round = Now::Round {
            cell: "plan".to_string(),
            run: 1,
            round: 1,
            since: 0,
            at: None,
            queued_for: None,
        };
        for now in [None, Some(&next), Some(&round)] {
            assert_eq!(
                said.unchecked_wait(reference, UncheckedWait::WriteCheckLimit, now),
                "#2/write/approval cannot be checked yet. The check reached its limit before the engine could examine all candidate writes."
            );
        }
        assert!(
            said.unchecked_wait(reference, UncheckedWait::NoEvidence, Some(&round))
                .contains("can hide a wait")
        );
        let fault = Now::Fault {
            words: "the store refused the pause".to_string(),
        };
        assert_eq!(
            said.unchecked_wait(reference, UncheckedWait::HeldAtFault, Some(&fault)),
            "#2/write/approval cannot be checked yet. Now: it cannot go on: the store refused the pause."
        );
    }

    #[test]
    fn a_look_names_each_actor_and_says_where_the_actor_was_not_kept() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow");
        let mut beside = flow::agents::read(&root).expect("the files beside the flows read");
        let tool = beside.tools.remove("look").expect("the tool `look` has a file");
        let said = Said {
            tool: &tool,
            bounds: tool.bounds.as_ref().expect("the file gives bounds"),
            now: Time(0),
            project: None,
            host: None,
            automatic: false,
            shared: Default::default(),
        };
        for (actor, words) in [
            (Some(Actor::Owner), "the owner"),
            (Some(Actor::Session("reviewer".to_string())), "the session reviewer"),
            (
                Some(serde_json::from_str(r#"{"Architect":{"project":"trial","work":1,"run":1,"call":1}}"#).unwrap()),
                "the architect of trial",
            ),
            (None, "someone who was not kept"),
        ] {
            assert_eq!(said.actor(actor.as_ref()), words);
        }
        assert_eq!(said.makers(&[]), "someone the flow does not name");
    }

    // A cut keeps whole lines where the last line's end leaves at least half the room, and whole characters always.
    // Fails where a cut splits a character, which would make the result no text.
    #[test]
    fn a_cut_ends_at_a_line_where_it_keeps_half_the_room_and_never_inside_a_character() {
        assert_eq!(cut_at("abc", 10), 3);
        assert_eq!(cut_at("ab\ncdef\ngh", 9), 8);
        assert_eq!(
            cut_at("a\nbcdefghij", 9),
            9,
            "a line's end before half the room is not cut at"
        );
        let text = "aé";
        assert_eq!(cut_at(text, 2), 1, "é takes two bytes, and is not split");
        assert_eq!(char_start(text, 2), 1);
        assert_eq!(char_start(text, 9), 3);
    }

    // A text someone wrote is given on one line and cut at its number of characters, ending in `…` where it was cut.
    #[test]
    fn a_text_shortened_is_on_one_line_and_cut_at_its_characters() {
        assert_eq!(shortened("a  b\nc", 10), "a b c");
        assert_eq!(shortened("abcdef", 3), "abc…");
        assert_eq!(ago(3_723_000), "1h 02m");
        assert_eq!(ago(90_061_000), "1d 01h");
    }

    // A cell that gathers is said, in the words of the tool's file, as waiting for the engine, with the time it runs,
    // which is to come and so said as a time alone, and the count of new versions that runs it at once, with how many
    // are new now. Fails where the time is said as gone, or a part is left out.
    #[test]
    fn a_gathering_cell_is_said_with_when_and_at_how_many_it_runs() {
        let mut beside = repo_flows::beside();
        let tool = beside.tools.remove("look").expect("the tool `look` has a file");
        let bounds = tool.bounds.clone().expect("the file gives bounds");
        let said = Said {
            tool: &tool,
            bounds: &bounds,
            now: Time(1_800_000_000_000),
            project: None,
            host: None,
            automatic: false,
            shared: Default::default(),
        };
        let gathering = Waited::Gathering {
            until: 1_800_000_600_000,
            gathered: 3,
            versions: 20,
            data: vec!["happened".to_string(), "architects".to_string()],
        };
        assert_eq!(
            said.waited(&gathering, false),
            "the engine to run it at 2027-01-15T08:10:00Z, or once 20 versions of happened, architects are new (3 now)"
        );
    }

    // A cell held for returns that each left the same versions is said, in the words of the tool's file, as waiting for
    // the owner, with how many returns and which blocks. Fails where the count or the blocks are left out.
    #[test]
    fn a_cell_whose_returns_left_the_same_versions_is_said_with_how_many_and_which() {
        let mut beside = repo_flows::beside();
        let tool = beside.tools.remove("look").expect("the tool `look` has a file");
        let bounds = tool.bounds.clone().expect("the file gives bounds");
        let said = Said {
            tool: &tool,
            bounds: &bounds,
            now: Time(1_800_000_000_000),
            project: None,
            host: None,
            automatic: false,
            shared: Default::default(),
        };
        let left = Waited::Left {
            runs: 3,
            blocks: vec!["owner_waits".to_string(), "happened".to_string()],
        };
        assert_eq!(
            said.waited(&left, false),
            "the owner to let it go on, as its last 3 returns each asked for no call and left owner_waits, happened undealt with at the same version"
        );
    }

    // A wait of the agents' rounds at a usage limit is said with the account, the windows refused, and the reset, as a
    // time alone since it is to come; an account's own wait says that only the works pinned to it wait. A cause that is
    // no usage limit, or that a later check found down in place of the round's usage limit, is said as it was found.
    // Fails where the account, a window, the reset or the pinned works are left out, the reset is given as how long ago
    // it was, or a usage limit is said where the check found another cause down.
    #[test]
    fn a_usage_limit_wait_is_said_with_its_account_its_windows_and_its_reset() {
        let mut beside = repo_flows::beside();
        let tool = beside.tools.remove("look").expect("the tool `look` has a file");
        let bounds = tool.bounds.clone().expect("the file gives bounds");
        let said = Said {
            tool: &tool,
            bounds: &bounds,
            now: Time(1_800_000_000_000),
            project: None,
            host: None,
            automatic: false,
            shared: Default::default(),
        };
        let outage = Outage {
            service: Service::Agents,
            failure: Failure::UsageLimit,
            why: "You've hit your usage limit".to_string(),
            work: 7,
            run: 1,
            round: 2,
            since: 1_799_989_200_000,
            checked: None,
            until: Until::Checked { at: 1_800_086_400_000 },
            holds: true,
            first: None,
            may_move: false,
            unchecked: false,
            account: Some("codex".to_string()),
            own: true,
            resets: Some(1_800_086_400_000),
            windows: vec!["seven_day".to_string()],
        };
        assert_eq!(
            said.waited(&Waited::Agents { outage: outage.clone() }, false),
            "the agents' service, down since 2027-01-15T05:00:00Z (3h 00m ago): the usage limit of account codex \
             (seven_day) was reached, resetting at 2027-01-16T08:00:00Z; only the works pinned to it wait: You've hit \
             your usage limit"
        );
        let shared = Outage {
            own: false,
            resets: None,
            windows: Vec::new(),
            ..outage.clone()
        };
        assert_eq!(
            said.waited(&Waited::Agents { outage: shared }, false),
            "the agents' service, down since 2027-01-15T05:00:00Z (3h 00m ago): the usage limit of account codex was \
             reached: You've hit your usage limit"
        );
        let passing = Outage {
            failure: Failure::Passing,
            why: "connection reset".to_string(),
            ..outage.clone()
        };
        assert_eq!(
            said.waited(&Waited::Agents { outage: passing }, false),
            "the agents' service, down since 2027-01-15T05:00:00Z (3h 00m ago): connection reset"
        );
        // A check that found another cause down after the round met the usage limit says that cause, and its reason.
        let overtaken = Outage {
            checked: Some(Checked {
                at: 1_799_990_000_000,
                account: None,
                taken: 2,
                found: Found::Down {
                    failure: Failure::Offline,
                    why: "no network".to_string(),
                },
            }),
            ..outage.clone()
        };
        assert_eq!(
            said.waited(&Waited::Agents { outage: overtaken }, false),
            "the agents' service, down since 2027-01-15T05:00:00Z (3h 00m ago): no network"
        );
        // A command line that cannot run is said with the account it was found under: the check's where the check
        // found it, the round's where the round did.
        let cannot_run = Outage {
            failure: Failure::CannotRun,
            why: "not logged in".to_string(),
            ..outage.clone()
        };
        assert_eq!(
            said.waited(
                &Waited::Agents {
                    outage: cannot_run.clone()
                },
                false
            ),
            "the agents' service, down since 2027-01-15T05:00:00Z (3h 00m ago): met under account codex: not logged in"
        );
        let checked_elsewhere = Outage {
            checked: Some(Checked {
                at: 1_799_990_000_000,
                account: Some("other".to_string()),
                taken: 1,
                found: Found::Down {
                    failure: Failure::CannotRun,
                    why: "no key".to_string(),
                },
            }),
            ..cannot_run
        };
        assert_eq!(
            said.waited(
                &Waited::Agents {
                    outage: checked_elsewhere
                },
                false
            ),
            "the agents' service, down since 2027-01-15T05:00:00Z (3h 00m ago): met under account other: no key"
        );
        let offline = Outage {
            failure: Failure::Offline,
            why: "connection refused".to_string(),
            ..outage.clone()
        };
        assert_eq!(
            said.waited(&Waited::Agents { outage: offline }, false),
            "the agents' service, down since 2027-01-15T05:00:00Z (3h 00m ago): connection refused"
        );
        let reported = Waited::ProviderLimit {
            account: "codex".to_string(),
            since: 1_799_989_200_000,
            until: Some(1_800_086_400_000),
            windows: vec!["five_hour".to_string(), "seven_day".to_string()],
        };
        assert_eq!(
            said.waited(&reported, false),
            "the agents' service, down since 2027-01-15T05:00:00Z (3h 00m ago): the provider reported a usage limit \
             for codex (five_hour, seven_day) until 2027-01-16T08:00:00Z"
        );
    }
}
