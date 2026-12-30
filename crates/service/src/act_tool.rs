//! The tool `act`: a project's architect changes the project's items by a batch of acts, which the engine makes all of
//! them or none ([`driver::Driver::act_batch`]). The request is read here into the driver's acts, and the result is
//! worded here, from the texts of `agents/tools/act.toml`: what the batch made, the number each add's name (`as`) got
//! and the items it left with more open children than the warning; or every refusal, each with the act it refuses.
//!
//! An item is named as the owner's page writes it, `#721`, or by the name an earlier add of the same batch gave its
//! item (`"as": "a"`), and an observation as `O12`. A level and a title are checked against the installation's levels
//! here, as a request of the page is before it reaches the loop; what the driver refuses it says in its own refusals.
//! The words said on a pull request as it is closed are made here, of the tool's text and the act's `comment`, or else
//! the batch's reason, and the result of a batch that closes pull requests ends with what the host said of each
//! ([`closed`]). No key of an act is named `why`, which is the batch's reason alone: why an item is on hold is its
//! `reason`, and what is said on a pull request is its `comment`.

use std::collections::{BTreeMap, BTreeSet};

use decide::BlockId;
use driver::batch::{
    Adding, BatchAct, BatchRefused, Batched, Changing, Hearer, Named, Observing, OutOfReach, Spot, Twice,
};
use driver::{Crowded, Failed, FirstWrite};
use flow::agents::{Tool, fill};
use serde::Deserialize;
use serde_json::{Map, Value};
use store::{Continues, ItemNumber, PullClosing};
use work::remark::Awaits;

use crate::{Levels, PullClosed, PullClosedSaid};

/// The number an observation is named by: digits, with at most one `O` before them.
pub fn observation_number(text: &str) -> Option<u64> {
    // default: a number may be given with or without its `O`.
    let digits = text.strip_prefix('O').unwrap_or(text);
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    // default: digits past the largest number name no observation.
    digits.parse().ok()
}

/// The acts a request may name, each by its key, with the other keys it takes: what the owner's page reads an act by.
pub const ACTS: [(&str, &[&str]); 23] = [
    ("add", &["as", "level", "flow", "under", "write", "tags", "continues"]),
    (
        "change",
        &[
            "title",
            "level",
            "write",
            "insert",
            "tags",
            "untags",
            "depends_on",
            "no_longer_depends_on",
            "main",
            "continues",
            "repairs_main",
            "merged_outside",
            "hold_before_merge",
        ],
    ),
    ("new_session", &["line"]),
    ("hold", &["reason"]),
    ("unhold", &[]),
    ("order", &["parent", "before", "first", "last"]),
    ("order_layer", &["items"]),
    ("resume", &[]),
    ("go_on", &[]),
    ("cancel", &[]),
    ("reopen", &[]),
    ("follow", &[]),
    (
        "remark",
        &["question", "version", "text", "reserved_for_owner", "awaits"],
    ),
    ("answer", &["question", "version", "option"]),
    ("talk", &["to", "after", "text", "wait", "fyi"]),
    ("ask_item", &["choice"]),
    ("withdraw_question", &["message", "reason"]),
    ("publish_notice", &[]),
    ("withdraw_notice", &[]),
    ("tell", &["text"]),
    ("observe", &["text", "tags", "engine"]),
    ("observations", &["take_into", "delete"]),
    ("close_pull", &["comment"]),
];

/// The tool `act`'s words, and the levels a level and a title asked for are checked against: what the loop answers a
/// call of the tool with.
#[derive(Clone)]
pub struct Acting {
    pub tool: Tool,
    pub levels: Levels,
}

/// A request as it is written: the batch's reason, and its acts, each an object that names one act.
#[derive(Deserialize)]
struct Request {
    why: String,
    acts: Vec<Map<String, Value>>,
}

/// The choice of an `ask_item` act as it is written. Each key it holds that no field takes is kept in `unknown`, so that
/// all of them are named, not the first only.
#[derive(Deserialize)]
struct ItemChoice {
    ask: String,
    options: Vec<work::talk::ItemOption>,
    recommends: u64,
    why: String,
    #[serde(flatten)]
    unknown: Map<String, Value>,
}

#[derive(Deserialize)]
struct Insertion {
    block: String,
    version: u64,
    after_line: u64,
    text: String,
    #[serde(flatten)]
    unknown: Map<String, Value>,
}

/// A request read into the driver's acts, with what its result is worded by.
pub struct Read {
    /// The batch's reason.
    pub why: String,
    /// The acts of the batch, as the driver makes them.
    pub acts: Vec<BatchAct>,
    /// Of each act of the batch, the act of the request it was read from, counted from 0: a change of several things is
    /// one act of the request and several of the batch.
    origin: Vec<usize>,
    /// The name of each act of the request, in order.
    names: Vec<&'static str>,
    /// Of each add, in order, the name it gives its item, where it gives one, and the act of the request it is.
    adds: Vec<(Option<String>, usize)>,
}

impl Read {
    /// The zero-based request position of an act the driver judged.
    fn request_position(&self, at: usize) -> usize {
        // default: each act of the batch was read from an act of the request, so its place is found.
        self.origin.get(at).copied().unwrap_or(at)
    }
}

/// A text of the tool's file, its places filled.
fn said(tool: &Tool, name: &str, places: &[(&str, &str)]) -> String {
    // default: the texts a tool's file must hold are required by `TOOL_TEXTS`, so a missing one is a file the engine
    // refused as it read it.
    fill(tool.texts.get(name).map(String::as_str).unwrap_or_default(), places)
}

/// What a call is answered with where its return asked for a batch before it: nothing of it is done.
pub fn second(acting: &Acting) -> String {
    said(&acting.tool, "second", &[])
}

/// The request read into the driver's acts, the levels and the titles it asks for checked; or the call's result where
/// it cannot be: the request is no batch, or each act that cannot be read is named with why, and nothing is done. An
/// observation of a fault of the flow or the engine is of `engine`, the engine's project.
pub fn read(acting: &Acting, input: &str, engine: &str) -> Result<Read, String> {
    let tool = &acting.tool;
    let request: Request = match serde_json::from_str(input) {
        Ok(request) => request,
        Err(e) => return Err(said(tool, "unreadable", &[("error", &e.to_string())])),
    };
    // A key the request does not take is named, every one of them, rather than passed over.
    // default: the request was read as an object just above, so it reads as one here too; nothing is passed over.
    if let Ok(keys) = serde_json::from_str::<Map<String, Value>>(input) {
        let unknown: Vec<&str> = (keys.keys().map(String::as_str))
            .filter(|key| !["why", "acts"].contains(key))
            .collect();
        if !unknown.is_empty() {
            let error = format!("it holds keys it does not take: {}", unknown.join(", "));
            return Err(said(tool, "unreadable", &[("error", &error)]));
        }
    }
    let mut read = Read {
        why: request.why.clone(),
        acts: Vec::new(),
        origin: Vec::new(),
        names: Vec::new(),
        adds: Vec::new(),
    };
    // The name each add gave its item, and the place of that add among the batch's adds.
    let mut labels: BTreeMap<String, usize> = BTreeMap::new();
    let mut refused: Vec<String> = Vec::new();
    for (at, act) in request.acts.iter().enumerate() {
        let reader = Reader {
            acting,
            act,
            labels: &labels,
            why: &request.why,
            engine,
        };
        let (name, made) = reader.act();
        read.names.push(name);
        if name == "add" {
            // An add's name stands for its item from the act after it, whatever becomes of the rest of the add.
            let label = act.get("as").and_then(Value::as_str).map(str::to_string);
            if let Some(label) = &label
                && !labels.contains_key(label)
                && !bad_label(label)
            {
                labels.insert(label.clone(), read.adds.len());
            }
            read.adds.push((label, at));
        }
        match made {
            Ok(acts) => {
                read.origin.extend(acts.iter().map(|_| at));
                read.acts.extend(acts);
            }
            Err(whys) => {
                let n = (at + 1).to_string();
                for why in whys {
                    refused.push(said(tool, "at", &[("n", &n), ("act", name), ("why", &why)]));
                }
            }
        }
    }
    if refused.is_empty() {
        return Ok(read);
    }
    Err(refusals(tool, &refused))
}

/// The result of a batch that was refused: that nothing was done, then each refusal.
fn refusals(tool: &Tool, each: &[String]) -> String {
    let mut out = said(tool, "refused", &[]);
    for line in each {
        out.push('\n');
        out.push_str(line);
    }
    out
}

/// Whether a name an add gives its item cannot name it: it begins with `#`, as an item's number is written, is no more
/// than digits, or is empty or holds a space.
fn bad_label(label: &str) -> bool {
    label.is_empty()
        || label.starts_with('#')
        || label.chars().all(|c| c.is_ascii_digit())
        || label.chars().any(char::is_whitespace)
}

/// One act of a request as it is read.
struct Reader<'a> {
    acting: &'a Acting,
    act: &'a Map<String, Value>,
    /// The names the adds before it gave their items.
    labels: &'a BTreeMap<String, usize>,
    /// The batch's reason, which is said on a pull request closed with no comment of its own.
    why: &'a str,
    /// The engine's project, which an observation of a fault of the flow or the engine is of.
    engine: &'a str,
}

impl Reader<'_> {
    fn said(&self, name: &str, places: &[(&str, &str)]) -> String {
        said(&self.acting.tool, name, places)
    }

    /// The act's name, and the driver's acts it is read into, or every reason it cannot be read.
    fn act(&self) -> (&'static str, Result<Vec<BatchAct>, Vec<String>>) {
        let named: Vec<&'static str> = (ACTS.iter())
            .filter(|(name, _)| self.act.contains_key(*name))
            .filter(|(name, _)| {
                !matches!(
                    *name,
                    "new_session" | "ask_item" | "withdraw_question" | "publish_notice" | "withdraw_notice"
                ) || self.acting.tool.act_property(name)
            })
            .map(|(name, _)| *name)
            .collect();
        let name = match named.as_slice() {
            [one] => *one,
            [] => return ("?", Err(vec![self.said("no_act", &[])])),
            more => {
                let acts: Vec<String> = more.iter().map(|act| format!("`{act}`")).collect();
                return ("?", Err(vec![self.said("two_acts", &[("acts", &acts.join(", "))])]));
            }
        };
        let takes = (ACTS.iter().find(|(act, _)| *act == name)).map(|(_, keys)| *keys);
        // default: every name in `named` is one of `ACTS`, so its keys are found.
        let takes: &[&str] = takes.unwrap_or_default();
        let mut extra: Vec<String> = (self.act.keys())
            .filter(|key| {
                let key = key.as_str();
                key != name
                    && (!takes.contains(&key)
                        || matches!(key, "hold_before_merge" | "insert") && !self.acting.tool.act_property(key))
            })
            .map(|key| format!("`{key}`"))
            .collect();
        if !extra.is_empty() {
            // Which account an item's work runs under is the owner's: no act of the architect names one, so the key is
            // refused with the words that say whose it is, not as one more key the act does not take.
            let mut said = Vec::new();
            if let Some(at) = extra.iter().position(|key| key == "`account`") {
                extra.remove(at);
                said.push(self.said("account_is_the_owners", &[]));
            }
            if !extra.is_empty() {
                let keys = extra.join(", ");
                said.push(self.said("not_taken", &[("act", name), ("keys", &keys)]));
            }
            return (name, Err(said));
        }
        let mut faults = Vec::new();
        let acts = self.acts_of(name, &mut faults);
        match faults.is_empty() {
            true => (name, Ok(acts)),
            false => (name, Err(faults)),
        }
    }

    /// The driver's acts the act is read into, each fault met said into `faults`.
    fn acts_of(&self, name: &str, faults: &mut Vec<String>) -> Vec<BatchAct> {
        let mut acts = Vec::new();
        match name {
            "add" => {
                let title = self.text(name, faults);
                if let Some(title) = &title
                    && let Err(why) = self.acting.levels.title_fits(title)
                {
                    faults.push(self.said("title", &[("why", &why)]));
                }
                let level = match self
                    .acting
                    .levels
                    .of_item(self.optional_text("level", faults).as_deref())
                {
                    Ok(level) => Some(level),
                    Err(why) => {
                        faults.push(self.said("level", &[("why", &why)]));
                        None
                    }
                };
                let flow = self.required_text(name, "flow", faults);
                // An item is added under at least one item of the project.
                let listed =
                    (self.act.get("under")).is_some_and(|under| under.as_array().is_none_or(|u| !u.is_empty()));
                if !listed {
                    faults.push(self.said("missing", &[("act", name), ("key", "under")]));
                }
                let under = self.items("under", faults);
                if let Some(label) = self.optional_text("as", faults) {
                    if bad_label(&label) {
                        faults.push(self.said("bad_label", &[("label", &label)]));
                    } else if self.labels.contains_key(&label) {
                        faults.push(self.said("label_twice", &[("label", &label)]));
                    }
                }
                let writes = (self.writes(faults).into_iter())
                    .map(|(block, content)| FirstWrite {
                        block,
                        content,
                        value: None,
                    })
                    .collect();
                let adding = Adding {
                    // default: a title that is missing is said as a fault, and no act is made of it.
                    title: title.unwrap_or_default(),
                    // default: a level that is refused is said as a fault, and no act is made of it.
                    level: level.unwrap_or_default(),
                    // default: a flow that is missing is said as a fault, and no act is made of it.
                    flow: flow.unwrap_or_default(),
                    under,
                    tags: self.texts("tags", faults),
                    continues: self.continues(faults).flatten(),
                    writes,
                    // The items the architect adds are followed for the owner, as the architect's rules say.
                    follow: true,
                };
                acts.push(BatchAct::Add(adding));
            }
            "change" => {
                let Some(item) = self.item(name, faults) else {
                    return acts;
                };
                let mut change = |change: Changing| acts.push(BatchAct::Change { item, change });
                if let Some(title) = self.optional_text("title", faults) {
                    if let Err(why) = self.acting.levels.title_fits(&title) {
                        faults.push(self.said("title", &[("why", &why)]));
                    }
                    change(Changing::Title(title));
                }
                if let Some(level) = self.optional_text("level", faults) {
                    match self.acting.levels.of_item(Some(&level)) {
                        Ok(level) => change(Changing::Level(level)),
                        Err(why) => faults.push(self.said("level", &[("why", &why)])),
                    }
                }
                for tag in self.texts("tags", faults) {
                    change(Changing::Tagged(tag));
                }
                for tag in self.texts("untags", faults) {
                    change(Changing::Untagged(tag));
                }
                for on in self.items("depends_on", faults) {
                    change(Changing::DependsOn(on));
                }
                for on in self.items("no_longer_depends_on", faults) {
                    change(Changing::NoLongerDependsOn(on));
                }
                if let Some(on) = self.item("main", faults) {
                    change(Changing::Main(on));
                }
                if let Some(continues) = self.continues(faults) {
                    change(Changing::Continues(continues));
                }
                if let Some(holds) = self.flag("hold_before_merge", faults) {
                    change(Changing::HoldsBeforeMerge(holds));
                }
                if let Some(failure) = self.optional_text("repairs_main", faults) {
                    change(Changing::RepairsMain((!failure.is_empty()).then_some(failure)));
                }
                let writes = self.writes(faults);
                if let Some(value) = self.act.get("insert") {
                    match Insertion::deserialize(value) {
                        Ok(insert)
                            if insert.unknown.is_empty()
                                && !insert.block.trim().is_empty()
                                && insert.version > 0
                                && insert.after_line > 0
                                && !insert.text.trim().is_empty() =>
                        {
                            let block = BlockId(insert.block);
                            if writes.iter().any(|(written, _)| written == &block) {
                                faults.push(self.said("insert_with_write", &[("block", block.as_str())]));
                            } else {
                                acts.push(BatchAct::Insert {
                                    item,
                                    block,
                                    version: insert.version,
                                    after_line: insert.after_line,
                                    text: insert.text,
                                });
                            }
                        }
                        // default: both malformed objects and invalid values get the request's required shape.
                        _ => faults.push(self.said("invalid_insert", &[])),
                    }
                }
                let merged = self.number(name, "merged_outside", false, faults);
                // The texts are written before the item ends outside the engine, which takes no text after it.
                acts.extend(
                    writes
                        .into_iter()
                        .map(|(block, content)| BatchAct::Write { item, block, content }),
                );
                if let Some(pull) = merged {
                    acts.push(BatchAct::Change {
                        item,
                        change: Changing::MergedOutside(pull),
                    });
                }
            }
            "new_session" => {
                if let (Some(item), Some(line)) = (self.item(name, faults), self.required_text(name, "line", faults)) {
                    acts.push(BatchAct::NewSession { item, line });
                }
            }
            "hold" => {
                // What the hold waits for is its own reason, which the items on hold from it show: the batch's reason
                // says why the batch is made.
                let (item, reason) = (self.item(name, faults), self.required_text(name, "reason", faults));
                if let (Some(item), Some(reason)) = (item, reason) {
                    acts.push(BatchAct::Change {
                        item,
                        change: Changing::Hold(Some(reason)),
                    });
                }
            }
            "unhold" => {
                if let Some(item) = self.item(name, faults) {
                    acts.push(BatchAct::Change {
                        item,
                        change: Changing::Hold(None),
                    });
                }
            }
            "order" => {
                let moved = self.item(name, faults);
                let parent = self.item("parent", faults);
                if !self.act.contains_key("parent") {
                    faults.push(self.said("missing", &[("act", name), ("key", "parent")]));
                }
                let before = self.item("before", faults);
                let first = self.flag("first", faults) == Some(true);
                let last = self.flag("last", faults) == Some(true);
                let to = match (self.act.contains_key("before"), first, last) {
                    (true, false, false) => before.map(Spot::Before),
                    (false, true, false) => Some(Spot::First),
                    (false, false, true) => Some(Spot::Last),
                    _ => {
                        faults.push(self.said("order_place", &[]));
                        None
                    }
                };
                if let (Some(moved), Some(parent), Some(to)) = (moved, parent, to) {
                    acts.push(BatchAct::Change {
                        item: parent,
                        change: Changing::Order { moved, to },
                    });
                }
            }
            "order_layer" => {
                let parent = self.item(name, faults);
                // A layer is put in an order of at least one item.
                let listed =
                    (self.act.get("items")).is_some_and(|items| items.as_array().is_none_or(|items| !items.is_empty()));
                if !listed {
                    faults.push(self.said("missing", &[("act", name), ("key", "items")]));
                }
                let layer = self.items("items", faults);
                if let (Some(parent), true) = (parent, listed) {
                    acts.push(BatchAct::Change {
                        item: parent,
                        change: Changing::OrderLayer(layer),
                    });
                }
            }
            "resume" | "go_on" | "cancel" | "reopen" | "follow" => {
                let Some(item) = self.item(name, faults) else {
                    return acts;
                };
                acts.push(match name {
                    "resume" => BatchAct::Resume { item },
                    "go_on" => BatchAct::GoOn { item },
                    "cancel" => BatchAct::Change {
                        item,
                        change: Changing::Cancel,
                    },
                    "reopen" => BatchAct::Change {
                        item,
                        change: Changing::Reopen,
                    },
                    _ => BatchAct::Follow { item },
                });
            }
            "remark" => {
                let item = self.item(name, faults);
                let question = self.required_text(name, "question", faults);
                let version = self.number(name, "version", true, faults);
                let text = self.required_text(name, "text", faults);
                let reservation =
                    self.act
                        .get("reserved_for_owner")
                        .and_then(|value| match serde_json::from_value(value.clone()) {
                            Ok(reservation) => Some(reservation),
                            // default: the fault refuses the batch, so no reservation reaches the driver.
                            Err(_) => {
                                faults.push(self.not_a_value("reserved_for_owner", value));
                                None
                            }
                        });
                let awaits = self.act.get("awaits").and_then(|value| {
                    let read = value.as_str().and_then(Awaits::read);
                    if read.is_none() {
                        faults.push(self.not_a_value("awaits", value));
                    }
                    read
                });
                if let (Some(item), Some(question), Some(version), Some(text)) = (item, question, version, text) {
                    acts.push(BatchAct::Remark {
                        item,
                        question,
                        version,
                        text,
                        reservation,
                        awaits,
                    });
                }
            }
            "answer" => {
                let item = self.item(name, faults);
                let question = self.required_text(name, "question", faults);
                let version = self.number(name, "version", true, faults);
                let option = self.number(name, "option", true, faults);
                if let (Some(item), Some(question), Some(version), Some(option)) = (item, question, version, option) {
                    acts.push(BatchAct::Answer {
                        item,
                        question,
                        version,
                        option,
                    });
                }
            }
            "ask_item" => {
                let item = self.item(name, faults);
                let Some(raw) = self.act.get("choice") else {
                    faults.push(self.said("missing", &[("act", name), ("key", "choice")]));
                    return acts;
                };
                let Some(most) = self.acting.tool.question_bytes else {
                    faults.push(self.said("no_question_bound", &[]));
                    return acts;
                };
                if raw.to_string().len() > most {
                    faults.push(self.said("question_too_long", &[("most", &most.to_string())]));
                    return acts;
                }
                match serde_json::from_value::<ItemChoice>(raw.clone()) {
                    Ok(choice) if !choice.unknown.is_empty() => {
                        let keys: Vec<&str> = choice.unknown.keys().map(String::as_str).collect();
                        let why = format!("it holds keys it does not take: {}", keys.join(", "));
                        faults.push(self.said("bad_item_choice", &[("why", &why)]));
                    }
                    Ok(choice) => {
                        if let Some(item) = item {
                            acts.push(BatchAct::AskItem {
                                item,
                                question: work::talk::ItemQuestion {
                                    version: 1,
                                    ask: choice.ask,
                                    options: choice.options,
                                    recommends: choice.recommends,
                                    why: choice.why,
                                    pause: None,
                                },
                            });
                        }
                    }
                    Err(error) => faults.push(self.said("bad_item_choice", &[("why", &error.to_string())])),
                }
            }
            "withdraw_question" => {
                let item = self.item(name, faults);
                let message = self.number(name, "message", true, faults);
                let reason = self.required_words(name, "reason", faults);
                if let (Some(item), Some(message), Some(reason)) = (item, message, reason) {
                    acts.push(BatchAct::WithdrawItemQuestion { item, message, reason });
                }
            }
            "publish_notice" => {
                if let Some(text) = self.required_words(name, name, faults) {
                    let most = self.acting.tool.tell_bytes.expect("act bounds its texts");
                    if text.len() > most {
                        faults.push(self.said("long_notice", &[("most", &most.to_string())]));
                    } else {
                        acts.push(BatchAct::PublishNotice(text));
                    }
                }
            }
            "withdraw_notice" => {
                if let Some(revision) = self.number(name, name, true, faults) {
                    if revision == 0 {
                        faults.push(self.said("notice_revision", &[]));
                    } else {
                        acts.push(BatchAct::WithdrawNotice(revision));
                    }
                }
            }
            "tell" => {
                // Whom it tells: a project's architect by the project's name, or the overseer by its own.
                let to = self.required_words(name, name, faults);
                let words = self.required_words(name, "text", faults);
                // What one architect says to another is given to the other's rounds, as many entries at once as its
                // bound lets, and a request of the overseer is read by a session whose look brings back little: words
                // past the tool's bound are refused. The files beside the flows are refused where the file of `act`
                // gives none (`flow::agents::read`).
                let most = self.acting.tool.tell_bytes;
                if let (Some(words), Some(most)) = (&words, most)
                    && words.len() > most
                {
                    let (bytes, most) = (words.len().to_string(), most.to_string());
                    faults.push(self.said("long_tell", &[("bytes", &bytes), ("most", &most)]));
                }
                if let (Some(to), Some(words)) = (to, words) {
                    acts.push(BatchAct::Tell {
                        to: Hearer::named(to),
                        words,
                    });
                }
            }
            "observe" => {
                let title = self.required_words(name, name, faults);
                if let Some(title) = &title
                    && let Err(why) = self.acting.levels.title_fits(title)
                {
                    faults.push(self.said("title", &[("why", &why)]));
                }
                let text = self.required_words(name, "text", faults);
                let tags = self.texts("tags", faults);
                let of = (self.flag("engine", faults) == Some(true)).then(|| self.engine.to_string());
                if let (Some(title), Some(text)) = (title, text) {
                    acts.push(BatchAct::Observe(Observing { title, tags, text, of }));
                }
            }
            "observations" => {
                let observations = self.observations(faults);
                let into = self.item("take_into", faults);
                let delete = self.flag("delete", faults) == Some(true);
                // An item that cannot be read is said as its own fault, and the act asks to take in all the same.
                match (self.act.contains_key("take_into"), delete) {
                    (true, false) => {
                        if let Some(item) = into {
                            let taken = observations
                                .into_iter()
                                .map(|observation| BatchAct::TakeIn { observation, item });
                            acts.extend(taken);
                        }
                    }
                    (false, true) => acts.extend(
                        observations
                            .into_iter()
                            .map(|observation| BatchAct::Delete { observation }),
                    ),
                    _ => faults.push(self.said("take_or_delete", &[])),
                }
            }
            "close_pull" => {
                let pull = self.number(name, name, true, faults);
                let comment = self
                    .optional_text("comment", faults)
                    // default: a pull request closed with no comment of its own is closed for the batch's reason.
                    .unwrap_or_else(|| self.why.to_string());
                if let Some(pull) = pull {
                    let said = self.said("comment", &[("comment", &comment)]);
                    acts.push(BatchAct::ClosePull { pull, said });
                }
            }
            _ => {
                let item = self.item(name, faults);
                let after = self.number(name, "after", true, faults);
                let text = self.required_text(name, "text", faults);
                let to = self.required_words(name, "to", faults);
                let wait = self.optional_text("wait", faults);
                // default: a message not marked asks for something.
                let fyi = self.flag("fyi", faults).unwrap_or(false);
                if let (Some(item), Some(to), Some(after), Some(text)) = (item, to, after, text) {
                    match work::talk::Who::named(&to) {
                        None | Some(work::talk::Who::Architect) => faults.push(self.said("talk_to", &[])),
                        Some(work::talk::Who::Line(_)) if wait.is_some() => {
                            faults.push(self.said("wait_not_for_owner", &[]))
                        }
                        Some(to) => acts.push(match fyi {
                            true => BatchAct::Fyi { item, to, after, text },
                            false => BatchAct::Talk {
                                item,
                                to,
                                after,
                                text,
                                wait,
                            },
                        }),
                    }
                }
            }
        }
        acts
    }

    /// The text the key holds, which the act needs and which has words.
    fn required_words(&self, act: &str, key: &str, faults: &mut Vec<String>) -> Option<String> {
        let text = self.required_text(act, key, faults)?;
        if text.trim().is_empty() {
            faults.push(self.said("missing", &[("act", act), ("key", key)]));
            return None;
        }
        Some(text)
    }

    /// Whether the key says yes, where the act gives it.
    fn flag(&self, key: &str, faults: &mut Vec<String>) -> Option<bool> {
        match self.act.get(key)? {
            Value::Bool(yes) => Some(*yes),
            other => {
                faults.push(self.not_a_value(key, other));
                None
            }
        }
    }

    /// The observations the act names, each written `O12`; none where it names none it can read.
    fn observations(&self, faults: &mut Vec<String>) -> Vec<u64> {
        let key = "observations";
        let texts = self.texts(key, faults);
        if texts.is_empty()
            && let Some(value) = self.act.get(key)
            && value.is_array()
        {
            faults.push(self.not_a_value(key, value));
        }
        let mut numbers = Vec::with_capacity(texts.len());
        for text in texts {
            match observation_number(&text) {
                Some(number) => numbers.push(number),
                None => faults.push(self.said("no_observation", &[("name", &text)])),
            }
        }
        numbers
    }

    /// The text of the act's own key, its name: an add's title.
    fn text(&self, name: &str, faults: &mut Vec<String>) -> Option<String> {
        self.required_text(name, name, faults)
    }

    /// The text the key holds, which the act needs.
    fn required_text(&self, act: &str, key: &str, faults: &mut Vec<String>) -> Option<String> {
        if !self.act.contains_key(key) {
            faults.push(self.said("missing", &[("act", act), ("key", key)]));
            return None;
        }
        self.optional_text(key, faults)
    }

    /// The text the key holds, where the act gives it.
    fn optional_text(&self, key: &str, faults: &mut Vec<String>) -> Option<String> {
        match self.act.get(key)? {
            Value::String(text) => Some(text.clone()),
            other => {
                faults.push(self.not_a_value(key, other));
                None
            }
        }
    }

    /// The texts the key holds, a list of them; none where the act does not give it.
    fn texts(&self, key: &str, faults: &mut Vec<String>) -> Vec<String> {
        let Some(value) = self.act.get(key) else {
            return Vec::new();
        };
        let texts: Option<Vec<String>> = match value {
            Value::Array(values) => values.iter().map(|v| v.as_str().map(str::to_string)).collect(),
            _ => None,
        };
        // default: a value of another kind is said as a fault, and no act is made of the act that gives it.
        texts.unwrap_or_else(|| {
            faults.push(self.not_a_value(key, value));
            Vec::new()
        })
    }

    /// The number the key holds, which the act `act` needs where `required`.
    fn number(&self, act: &str, key: &str, required: bool, faults: &mut Vec<String>) -> Option<u64> {
        let Some(value) = self.act.get(key) else {
            if required {
                faults.push(self.said("missing", &[("act", act), ("key", key)]));
            }
            return None;
        };
        match value.as_u64() {
            Some(number) => Some(number),
            None => {
                faults.push(self.not_a_value(key, value));
                None
            }
        }
    }

    /// The item the key names.
    fn item(&self, key: &str, faults: &mut Vec<String>) -> Option<Named> {
        let text = self.optional_text(key, faults)?;
        match self.named(&text) {
            Some(named) => Some(named),
            None => {
                faults.push(self.said("no_item", &[("name", &text)]));
                None
            }
        }
    }

    /// The items the key names, a list of them; none where the act does not give it.
    fn items(&self, key: &str, faults: &mut Vec<String>) -> Vec<Named> {
        let mut items = Vec::new();
        for text in self.texts(key, faults) {
            match self.named(&text) {
                Some(named) => items.push(named),
                None => faults.push(self.said("no_item", &[("name", &text)])),
            }
        }
        items
    }

    /// The item a text names: `#721`, or the name an earlier add of the batch gave its item.
    fn named(&self, text: &str) -> Option<Named> {
        match text.strip_prefix('#') {
            // default: what follows `#` that is no number names no item, which the caller says as a fault.
            Some(number) => number.parse().ok().map(|n| Named::Item(ItemNumber(n))),
            None => self.labels.get(text).map(|k| Named::Added(*k)),
        }
    }

    /// The texts the act writes, each by the block it is written in.
    fn writes(&self, faults: &mut Vec<String>) -> Vec<(BlockId, String)> {
        let Some(value) = self.act.get("write") else {
            return Vec::new();
        };
        let written: Option<Vec<(BlockId, String)>> = match value {
            Value::Object(blocks) => (blocks.iter())
                .map(|(block, text)| text.as_str().map(|text| (BlockId(block.clone()), text.to_string())))
                .collect(),
            _ => None,
        };
        // default: a value of another kind is said as a fault, and no act is made of the act that gives it.
        written.unwrap_or_else(|| {
            faults.push(self.not_a_value("write", value));
            Vec::new()
        })
    }

    /// What the act asks the item to continue: none where it does not say; nothing where it says `{}`.
    fn continues(&self, faults: &mut Vec<String>) -> Option<Option<Continues>> {
        let value = self.act.get("continues")?;
        let Value::Object(asked) = value else {
            faults.push(self.not_a_value("continues", value));
            return None;
        };
        let branch = asked.get("branch").map(|v| v.as_str().map(str::to_string));
        let pull = asked.get("pull").map(Value::as_u64);
        let others = asked.keys().any(|key| key != "branch" && key != "pull");
        match (branch, pull, others) {
            (None, None, false) => Some(None),
            (Some(Some(name)), None, false) => Some(Some(Continues::Branch(name))),
            (None, Some(Some(number)), false) => Some(Some(Continues::Pull(number))),
            _ => {
                faults.push(self.said("continues", &[]));
                None
            }
        }
    }

    /// Why the key's value is of a kind the key does not take.
    fn not_a_value(&self, key: &str, value: &Value) -> String {
        let mut value = value.to_string();
        if value.len() > 80 {
            let mut end = 80;
            while !value.is_char_boundary(end) {
                end -= 1;
            }
            value.truncate(end);
            value.push('…');
        }
        self.said("not_a_value", &[("key", key), ("value", &value)])
    }
}

/// The result of a batch the driver made or refused, in the tool's words: what it made, the number each add's name got
/// and the items it left with more open children than the warning; or that nothing was done, and each refusal.
pub fn result(acting: &Acting, read: &Read, batched: &Batched) -> String {
    let tool = &acting.tool;
    // The acts of the request a refusal names; the acts the driver judged are every act of the request, as the request
    // was read whole.
    let named: BTreeSet<usize> = (batched.refused.iter())
        .filter_map(|refusal| refusal.at.map(|at| read.request_position(at)))
        .collect();
    let words = Words {
        tool,
        read,
        batched,
        named: &named,
    };
    if batched.made() {
        let mut out = said(tool, "made", &[]);
        for ((label, _), item) in read.adds.iter().zip(&batched.added) {
            if let Some(label) = label {
                out.push('\n');
                out.push_str(&said(tool, "label", &[("label", label), ("item", &item.to_string())]));
            }
        }
        for crowded in &batched.crowded {
            out.push('\n');
            out.push_str(&words.crowded("crowded", crowded));
        }
        return out;
    }
    let each: Vec<String> = (batched.refused.iter())
        .map(|refusal| {
            let why = words.refused(&refusal.why);
            match refusal.at {
                Some(at) => {
                    let of = read.request_position(at);
                    // default: each act of the request has its name, so the name is found.
                    let act = read.names.get(of).copied().unwrap_or("?");
                    let n = (of + 1).to_string();
                    said(tool, "at", &[("n", &n), ("act", act), ("why", &why)])
                }
                None => said(tool, "whole", &[("why", &why)]),
            }
        })
        .collect();
    let mut out = refusals(tool, &each);
    // Each reason was judged on the batch's own copies, so it may speak of a state no act of the batch made real: the
    // result says so, and names the acts no reason names, which were not made either.
    out.push('\n');
    out.push_str(&said(tool, "relative", &[]));
    let unnamed: Vec<String> = (read.names.iter().enumerate())
        .filter(|(of, _)| !named.contains(of))
        .map(|(of, act)| format!("{} `{act}`", of + 1))
        .collect();
    if !unnamed.is_empty() {
        out.push('\n');
        out.push_str(&said(tool, "not_made", &[("acts", &unnamed.join(", "))]));
    }
    out
}

/// The result of a batch made that closes pull requests, once the host of its project said what came of each close, in
/// the order the batch asked them: what the batch made, as it was kept, then a line for each close. A close the host
/// said nothing of is said not to be known, never as closed.
pub fn closed(acting: &Acting, closing: &PullClosing, host: &[PullClosedSaid]) -> String {
    let tool = &acting.tool;
    let mut out = closing.made.clone();
    for (k, close) in closing.closes.iter().enumerate() {
        let pull = close.pull.to_string();
        let line = match host.get(k) {
            Some(Ok(PullClosed::Closed)) => said(tool, "pull_closed", &[("pull", &pull)]),
            Some(Ok(PullClosed::Merged)) => said(tool, "pull_merged", &[("pull", &pull)]),
            Some(Ok(PullClosed::NoSuch)) => said(tool, "pull_none", &[("pull", &pull)]),
            Some(Ok(PullClosed::NoPulls)) => said(tool, "no_pulls", &[("pull", &pull)]),
            Some(Err(why)) => said(tool, "pull_failed", &[("pull", &pull), ("why", why)]),
            None => said(tool, "pull_unknown", &[("pull", &pull)]),
        };
        out.push('\n');
        out.push_str(&line);
    }
    out
}

/// What a batch's refusals are said in: the tool's words, the request and what came of it.
struct Words<'a> {
    tool: &'a Tool,
    read: &'a Read,
    batched: &'a Batched,
    /// The request positions of the acts a refusal names.
    named: &'a BTreeSet<usize>,
}

impl Words<'_> {
    fn said(&self, name: &str, places: &[(&str, &str)]) -> String {
        said(self.tool, name, places)
    }

    /// An item as the result names it: `#721`; of a batch refused, an item an add of it would have made by the name the
    /// add gave it, or by the act that adds it, since it was never made.
    fn item(&self, item: ItemNumber) -> String {
        let added = (!self.batched.made())
            .then(|| self.batched.added.iter().position(|added| *added == item))
            .flatten();
        match added.and_then(|k| self.read.adds.get(k)) {
            Some((Some(label), _)) => self.said("new_labelled", &[("label", label)]),
            Some((None, at)) => self.said("new_unlabelled", &[("n", &(at + 1).to_string())]),
            None => item.to_string(),
        }
    }

    /// An item left with more open children than a limit, in the text of this name.
    fn crowded(&self, text: &str, crowded: &Crowded) -> String {
        // default: an item the driver names as none is the one an act adds on its own, which a batch never names so.
        let item = crowded.item.map_or_else(String::new, |item| self.item(item));
        let (children, limit) = (crowded.children.to_string(), crowded.limit.to_string());
        self.said(text, &[("item", &item), ("children", &children), ("limit", &limit)])
    }

    /// Why an act or the whole batch was refused.
    fn refused(&self, why: &BatchRefused) -> String {
        match why {
            BatchRefused::OutOfReach(out) => self.out_of_reach(out),
            BatchRefused::Twice(Twice::Pull(pull)) => self.said("pull_twice", &[("pull", &pull.to_string())]),
            BatchRefused::Twice(Twice::Observation(observation)) => {
                self.said("observation_twice", &[("observation", &observation.to_string())])
            }
            BatchRefused::Failed(failed) => self.failed(failed),
        }
    }

    fn out_of_reach(&self, out: &OutOfReach) -> String {
        let at_item = |text: &str, item: &ItemNumber| self.said(text, &[("item", &self.item(*item))]);
        match out {
            OutOfReach::NotARoot => self.said("not_a_root", &[]),
            OutOfReach::OtherProject(item) => at_item("other_project", item),
            OutOfReach::OnRoot(item) => at_item("on_root", item),
            OutOfReach::RootFlow(flow) => self.said("root_flow", &[("flow", flow)]),
            OutOfReach::MainOfOther(item) => at_item("main_of_other", item),
            OutOfReach::HeldByEngine(item) => at_item("held_by_engine", item),
            OutOfReach::SafetyHold(item) => at_item("safety_hold", item),
            OutOfReach::NotOnHold(item) => at_item("not_on_hold", item),
            OutOfReach::NotAtLimit(item) => at_item("not_at_limit", item),
            OutOfReach::LimitRemovedInBatch { item, cell, acts } => {
                let mut positions: Vec<usize> = acts
                    .iter()
                    .map(|at| self.read.request_position(*at))
                    .filter(|at| !self.named.contains(at))
                    .collect();
                positions.sort_unstable();
                positions.dedup();
                let text = match positions.len() {
                    0 => return at_item("not_at_limit", item),
                    1 => "limit_removed",
                    _ => "limit_removed_many",
                };
                let acts: Vec<String> = positions.iter().map(|at| (at + 1).to_string()).collect();
                self.said(
                    text,
                    &[
                        ("item", &self.item(*item)),
                        ("cell", cell.as_str()),
                        ("acts", &acts.join(", ")),
                    ],
                )
            }
            OutOfReach::ControlsOff(item) => at_item("controls_off", item),
            OutOfReach::MergeCheckStarted(item) => at_item("merge_check_started", item),
            OutOfReach::HoldSetBySomeoneElse(item) => at_item("hold_set_by_someone_else", item),
            OutOfReach::GoOnOff(item) => at_item("go_on_off", item),
            OutOfReach::DrawnUnder { item, under } => {
                let (item, under) = (self.item(*item), self.item(*under));
                self.said("drawn_under", &[("item", &item), ("under", &under)])
            }
            OutOfReach::Unmerged { pull, why } => self.said("not_merged", &[("pull", &pull.to_string()), ("why", why)]),
            OutOfReach::AnsweringOff(question) => self.said("answering_off", &[("question", question)]),
            OutOfReach::OwnersOnly(question) => self.said("owners_only", &[("question", question)]),
            OutOfReach::WaitNotForOwner => self.said("wait_not_for_owner", &[]),
            OutOfReach::ReservationAnswersOff => self.said("reservation_answers_off", &[]),
            OutOfReach::AwaitsAnswersOff => self.said("awaits_answers_off", &[]),
            OutOfReach::AwaitsReserved => self.said("awaits_reserved", &[]),
            OutOfReach::AwaitsEnded(item) => at_item("awaits_ended", item),
            OutOfReach::NoticeNotCurrent => self.said("notice_not_current", &[]),
            OutOfReach::OwnProject => self.said("own_project", &[]),
            OutOfReach::NoArchitect(project) => self.said("no_architect", &[("project", project)]),
            OutOfReach::PullOfWork { pull, item } => {
                let (pull, item) = (pull.to_string(), self.item(*item));
                self.said("pull_of_work", &[("pull", &pull), ("item", &item)])
            }
            OutOfReach::OtherObservation(observation) => {
                self.said("other_observation", &[("observation", &observation.to_string())])
            }
            OutOfReach::TakenIn { observation, item } => {
                let (observation, item) = (observation.to_string(), self.item(*item));
                self.said("taken_in", &[("observation", &observation), ("item", &item)])
            }
            OutOfReach::Cancelled(item) => at_item("cancelled", item),
            OutOfReach::MainFailureNotCurrent => self.said("main_failure_not_current", &[]),
            OutOfReach::NotYours(block) => self.said("not_yours", &[("block", block.as_str())]),
            OutOfReach::InsertMissing(block) => self.said("insert_missing", &[("block", block.as_str())]),
            OutOfReach::InsertUnreadable(block) => self.said("insert_unreadable", &[("block", block.as_str())]),
            OutOfReach::InsertStale { block, version, latest } => self.said(
                "insert_stale",
                &[
                    ("block", block.as_str()),
                    ("version", &version.to_string()),
                    ("latest", &latest.to_string()),
                ],
            ),
            OutOfReach::InsertLine { block, line } => {
                self.said("insert_line", &[("block", block.as_str()), ("line", &line.to_string())])
            }
            OutOfReach::NoSuchAdd(k) | OutOfReach::AddRefused(k) => {
                let text = match out {
                    OutOfReach::NoSuchAdd(_) => "no_such_add",
                    _ => "add_refused",
                };
                let named = match self.read.adds.get(*k) {
                    Some((Some(label), _)) => self.said("new_labelled", &[("label", label)]),
                    Some((None, at)) => self.said("new_unlabelled", &[("n", &(at + 1).to_string())]),
                    None => (k + 1).to_string(),
                };
                self.said(text, &[("item", &named)])
            }
        }
    }

    /// What the driver refused, in the tool's words where it is what the whole batch leaves, which names the items the
    /// batch would have added by its own names for them; else as the driver's refusals are said everywhere.
    fn failed(&self, failed: &Failed) -> String {
        let lines: Vec<String> = match failed {
            Failed::Several(several) => {
                return several
                    .iter()
                    .map(|one| self.failed(one))
                    .collect::<Vec<_>>()
                    .join("; ");
            }
            Failed::Crowded(crowded) => crowded.iter().map(|one| self.crowded("too_many", one)).collect(),
            Failed::Detour(detours) => (detours.iter())
                .map(|detour| {
                    let (of, main, through) = (self.item(detour.of), self.item(detour.main), self.item(detour.through));
                    self.said("detour", &[("of", &of), ("main", &main), ("through", &through)])
                })
                .collect(),
            Failed::NotMain(not_main) => (not_main.iter())
                .map(|not| {
                    let instead = match not.instead {
                        Some(instead) => self.said("main_instead", &[("item", &self.item(instead))]),
                        None => self.said("main_none", &[]),
                    };
                    let (of, asked) = (self.item(not.of), self.item(not.asked));
                    self.said("not_main", &[("of", &of), ("asked", &asked), ("instead", &instead)])
                })
                .collect(),
            Failed::Orphaned(orphans) => (orphans.iter())
                .map(|orphan| {
                    // default: an item the driver names as none is the one an act adds on its own, which a batch
                    // never names so.
                    let item = orphan.item.map_or_else(String::new, |item| self.item(item));
                    self.said("orphaned", &[("item", &item)])
                })
                .collect(),
            other => vec![crate::words::failed_words(other)],
        };
        lines.join("; ")
    }
}

#[cfg(test)]
mod tests;
