//! The conversation tool. The service resolves its scope from the recorded call.
//! A read may be made again. A send and its receipt are one driver step.

use std::borrow::Cow;

use decide::Seq;
use driver::entries::Outgoing;
use driver::{Driver, Failed, Todo, conversation};
use engine::{Effect, Event};
use flow::agents::{Tool, fill};
use serde::Deserialize;
use store::{ItemNumber, WorkNumber};
use work::{Actor, Ask, Halt, Time, talk::Who};

use crate::{Fault, Refusal, Service, Source};

const PAGE: usize = 16;

#[derive(Deserialize)]
struct Request {
    before: Option<u64>,
    item: Option<u64>,
    to: Option<String>,
    text: Option<String>,
    /// The message sent asks for nothing: it starts no round.
    fyi: Option<bool>,
    /// Keys of no request, such as a sender the line names for itself: a request that holds any is refused.
    #[serde(flatten)]
    other: serde_json::Map<String, serde_json::Value>,
}

#[derive(Debug)]
pub(super) enum Action {
    Read(String),
    Send(Outgoing),
}

fn page(
    tool: &Tool,
    kept: driver::Kept<'_>,
    words: &driver::news::Words,
    sender: &Who,
    before: u64,
) -> Result<String, String> {
    let before = (before != 0).then_some(Seq(before));
    let mut entries = conversation::page(kept, words, before, PAGE + 1)?;
    let more = entries.len() > PAGE;
    if more {
        entries.remove(0);
    }
    let mut messages = Vec::new();
    for entry in &entries {
        let (key, number, cell) = match &entry.source {
            conversation::Source::Message { n, .. } => ("message", n.to_string(), ""),
            conversation::Source::Words { cell, .. } => ("earlier", String::new(), cell.as_str()),
        };
        let withdrawn = match &entry.source {
            conversation::Source::Message { n, .. } => work::talk::withdrawn(kept.work, *n),
            conversation::Source::Words { .. } => None,
        };
        let text = match withdrawn {
            Some(reason) => Cow::Owned(fill(
                &tool.texts["withdrawn"],
                &[("text", &entry.text), ("reason", reason)],
            )),
            None => Cow::Borrowed(entry.text.as_ref()),
        };
        messages.push(fill(
            &tool.texts[key],
            &[
                ("number", &number),
                ("cell", cell),
                ("place", &entry.at.0.to_string()),
                ("from", entry.from.name()),
                ("to", entry.to.name()),
                ("text", &text),
            ],
        ));
    }
    if more {
        messages.push(fill(&tool.texts["more"], &[("before", &entries[0].at.0.to_string())]));
    }
    let roles = conversation::recipients(kept, sender);
    let names = roles.iter().map(Who::name).collect::<Vec<_>>().join(", ");
    if sender == &Who::Architect
        && let Some(notice) = conversation::merge_notice(kept).map_err(|why| why.to_string())?
    {
        messages.insert(0, notice);
    }
    Ok(fill(
        &tool.texts["page"],
        &[
            ("roles", &names),
            ("item", &kept.head.item.to_string()),
            ("messages", &messages.join("\n\n")),
        ],
    ))
}

pub(super) fn read(
    tool: &Tool,
    driver: &Driver,
    work: WorkNumber,
    actor: Option<Actor>,
    input: &str,
) -> Result<Action, String> {
    let invalid = || tool.texts["invalid"].clone();
    let unavailable = || tool.texts["unavailable"].clone();
    let req: Request = serde_json::from_str(input).map_err(|_| invalid())?;
    if !req.other.is_empty() {
        return Err(invalid());
    }
    let (sender, target) = match actor {
        Some(Actor::Line { line, .. }) if req.item.is_none() => (Who::Line(line), work),
        Some(Actor::Architect { project, .. }) => {
            let target = match req.item {
                None => work,
                Some(n) => {
                    let item = ItemNumber(n);
                    if driver.project_of_item(item).flatten().as_ref() != Some(&project) {
                        return Err(unavailable());
                    }
                    driver.work_of_item(item).ok_or_else(unavailable)?
                }
            };
            (Who::Architect, target)
        }
        _ => return Err(unavailable()),
    };
    let kept = driver.work_or_why(target).map_err(|failed| match failed {
        Failed::Unreadable { .. } => Refusal::Failed(failed).to_string(),
        _ => unavailable(),
    })?;
    match (req.before, req.to, req.text) {
        (Some(before), None, None) if req.fyi.is_none() => page(
            tool,
            kept,
            driver.words(target).ok_or_else(unavailable)?,
            &sender,
            before,
        )
        .map(Action::Read),
        (None, Some(to), Some(text)) if sender != Who::Architect => {
            let to = Who::named(&to).ok_or_else(invalid)?;
            if !conversation::recipients(kept, &sender).contains(&to) {
                return Err(unavailable());
            }
            // default: a message not marked asks for something.
            let fyi = req.fyi.unwrap_or(false);
            Ok(Action::Send(Outgoing { to, text, fyi }))
        }
        _ => Err(invalid()),
    }
}

impl Service {
    pub(super) fn conversation_call(&mut self, now: Time, todo: &Todo) -> Result<Option<Vec<Todo>>, Fault> {
        let Effect::Halt {
            halt,
            what: Halt::Asked(Ask::Tool { name, input }),
            ..
        } = &todo.effect
        else {
            return Ok(None);
        };
        if name != driver::entries::CONVERSATION {
            return Ok(None);
        }
        let Some(tool) = &self.carriers.conversation_tool else {
            return Ok(None);
        };
        let (work, halt) = (todo.work, *halt);
        let Some(kept) = self.driver.work(work) else {
            return Ok(None);
        };
        if kept.work.results.contains_key(&halt) {
            return Ok(Some(Vec::new()));
        }
        let actor = self.driver.message_sender(work, halt);
        let refused = |why: &str| Event::Brought {
            halt,
            result: fill(&tool.texts["refused"], &[("why", why)]),
        };
        let event = match read(tool, &self.driver, work, actor, input) {
            Err(why) => refused(&why),
            Ok(Action::Read(result)) => Event::Done { halt, result },
            Ok(Action::Send(message)) => {
                let n = work::talk::latest(kept.work) + 1;
                let result = fill(
                    &tool.texts["sent"],
                    &[("message", &n.to_string()), ("to", message.to.name())],
                );
                match self.driver.send_message(now, work, halt, message, result) {
                    Ok(todos) => {
                        self.acted = true;
                        return Ok(Some(todos));
                    }
                    Err(Failed::Refused { said, .. }) => refused(&said),
                    Err(Failed::Unsaved(fault)) => {
                        // Redo the original call after release, never a receipt on its own.
                        let paused = self
                            .driver
                            .pause_unsaved(now, work, &fault, &self.carriers.engine_project)
                            .map_err(Fault::Driver)?;
                        self.observed |= paused.observed;
                        if !paused.observed {
                            self.held_back.entry(work).or_default().push(todo.clone());
                        }
                        return Ok(Some(paused.todos));
                    }
                    Err(failed) => return Err(super::answer(work, failed)),
                }
            }
        };
        let result = self.driver.happened(now, work, event.clone());
        self.carried(now, work, &Source::of_carrier(&event), event, result)
            .map(Some)
    }
}
