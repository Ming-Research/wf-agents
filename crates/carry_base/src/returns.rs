//! What an agent returns at the end of a round, read against the cell it was entered for. Every return of a line is in
//! one form, made of the flow and of what is written beside it ([`flow::form`]), which the agents' program is given
//! with every call: one of two kinds, a return that asks the engine for tools or one that does the cell's work, each of
//! which may say why the work changes a protected file or a file of the expected values. A
//! return is put into the form's shape where it is not in it but means it, and then read:
//! what it dealt with, by the names of what the cell is given, each datum by its name and a group by the group's; each
//! block it writes in `outputs`, a choice with its value and its line of why kept as its content, and the cell's own
//! questions, the block the engine's source of answers writes ([`flow::ANSWER`]), read as the questions it asks, which
//! are kept with it and, once its run finishes, become data of their own and versions of the cell's questions; the
//! tools it asks for, each request of a tool one call; what it says beside its work, its observations, which are kept
//! with it; and why it says the work changes each file the project protects, and each file of its expected values,
//! which the engine's look at the work's branch takes as the round ends, to ask the owner with and to give the test
//! review, and which are kept with the return (`carry::protected`, `carry::expected`). What only its reading can
//! see wrong with it against the cell is found as it is read and kept with it: a return of both kinds, a name in
//! `dealt_with` that is none of what the cell is given, a tool the cell may not ask for, a name in `meaning_unchanged`
//! that is none of the cell's blocks, a block it writes in `outputs` that is not among the cell's outputs or in a shape
//! it does not take, and a question that recommends none of its options or has the name of a question the engine itself
//! asks. What a return names as dealt with that the cell is given and that did not run the round, or names twice, and a
//! block of the cell's that it names as written with its meaning unchanged and does not write, change nothing, and are
//! no fault; the run's check leaves them out, and finds the cell's own words named and not answered in them (crate
//! `decide`, module `run`). The run's check names these with everything else wrong with the return, in one send-back
//! (crate `decide`, module `run`). Why what came back cannot be read at all is said in the words of
//! `agents/return/sent_back.toml`.

use std::collections::BTreeMap;

use decide::BlockId;
use decide::run::Unmet;
use engine::Came;
use flow::agents::{Agents, ReturnKind, fill};
use flow::{CellSpec, Compiled};
use serde::Deserialize;
use serde_json::{Map, Value};
use work::{Ask, Handed, Question, Said, Way};

/// The fields of the kind that does the cell's work that are lists, as the engine reads them.
const LISTS: [&str; 3] = ["dealt_with", "meaning_unchanged", "observations"];

/// The field that names the questions the cell waits for, which only a flow that says `named_waits` has. Left out, it
/// is not the empty list, so it is none of [`LISTS`].
const WAITS_FOR_QUESTIONS: &str = "waits_for_questions";

/// The field that holds the blocks a cell writes, as the engine reads it.
const OUTPUTS: &str = flow::agents::OUTPUTS;

/// The field that says why the work changes each file the project protects, as the engine reads it.
const PROTECTED_CHANGES: &str = "protected_changes";

/// The field that says why the work changes each file of the project's expected values, as the engine reads it. A session
/// begun before the form had it keeps the form it began with, so its returns have none, which is none to say.
const EXPECTED_CHANGES: &str = "expected_changes";

/// The fields a return of either kind may hold: why the work changes files the engine asks the reason of.
const REASONS: [&str; 2] = [PROTECTED_CHANGES, EXPECTED_CHANGES];

/// The fields of a question, of either shape, as the engine reads them, the mark `tree` of a form made while questions
/// had it among them.
const QUESTION_FIELDS: [&str; 9] = [
    "name",
    "waits",
    "tree",
    "recommends",
    "ask",
    "options",
    "withdraw",
    "why",
    "withdrawn",
];

/// A return as the agent writes it: one of the two kinds, or, where it mixes them, both, which the run's check sends
/// back.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Return {
    tools: Option<Map<String, Value>>,
    outcome: Option<Outcome>,
}

/// A return that does the cell's work, as the agent writes it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Outcome {
    dealt_with: Vec<String>,
    #[serde(default)]
    waits_for_questions: Option<Vec<String>>,
    meaning_unchanged: Vec<String>,
    observations: Vec<String>,
    protected_changes: BTreeMap<String, String>,
    expected_changes: BTreeMap<String, String>,
    outputs: Map<String, Value>,
}

/// What came back, as its reading finds it: what the engine takes of it, and, of a return that does the cell's work,
/// why it says the work changes each file the project protects, by the file's path, which the engine's look at the
/// work's branch as the round ends takes (`carry::protected`), and why it says it changes each file of the project's
/// expected values; of a return of both kinds, those of the kind that does the cell's work.
#[derive(Debug)]
pub struct Reading {
    pub came: Came,
    pub protected: BTreeMap<String, String>,
    /// The same of the files of the project's expected values, which the look at the branch as the round ends takes
    /// (`carry::expected`).
    pub expected: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum QuestionIn {
    Asked(AskedIn),
    Withdraw(WithdrawIn),
    // Sessions keep the form they began with. Accept each pair of fields only as a whole.
    EarlierWithdrawal(WithdrawnIn),
}

/// A question asked, as the agent writes it. A session begun while questions said whether the option taken goes into the
/// design tree keeps a form that has that mark, `tree`: it is taken, so that the return is read, and kept nowhere.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AskedIn {
    name: String,
    waits: bool,
    #[serde(default, rename = "tree")]
    _tree: Option<bool>,
    recommends: u64,
    ask: String,
    options: Vec<WayIn>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WayIn {
    does: String,
    follows: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WithdrawIn {
    withdraw: String,
    why: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WithdrawnIn {
    name: String,
    withdrawn: String,
}

/// The object a text holds when nothing but whitespace and closing brackets follows it: the model at times writes a
/// form with a closing bracket too many, or leaves out its last one ([`closed`]). None for any other text, which may be
/// content.
fn object_of(text: &str) -> Option<Value> {
    let text = text.trim();
    let mut values = serde_json::Deserializer::from_str(text).into_iter::<Value>();
    let object = match values.next()? {
        Ok(object @ Value::Object(_)) => object,
        Err(e) if e.is_eof() => return closed(text),
        // default: a text that is no object gives none and is left as written, to fail as it is read.
        _ => return None,
    };
    let rest = &text[values.byte_offset()..];
    rest.chars()
        .all(|c| c.is_whitespace() || c == '}' || c == ']')
        .then_some(object)
}

/// The object a text holds that lacks only the closing brace of the object itself: with that one brace added, the whole
/// text is an object of at least one field. A text that ends within a string, after a comma or with a bracket inside it
/// open is still none with one brace more.
fn closed(text: &str) -> Option<Value> {
    // default: a text one brace does not make an object gives none and is left as written, to fail as it is read.
    let object = serde_json::from_str::<Map<String, Value>>(&format!("{text}}}")).ok()?;
    (!object.is_empty()).then_some(Value::Object(object))
}

/// The array a list of the form comes as: a string holding one is parsed, a list left out or null is empty.
fn list_of(value: Option<Value>) -> Value {
    match value {
        None | Some(Value::Null) => Value::Array(Vec::new()),
        Some(Value::String(text)) => match serde_json::from_str::<Value>(text.trim()) {
            Ok(list @ Value::Array(_)) => list,
            // default: a list left out or null is empty by the form's rule, and a string that is no list is kept as it
            // is to fail as it is read.
            _ => Value::String(text),
        },
        Some(other) => other,
    }
}

/// The object a part of the form that is one comes as: a string holding one is read as it, one left out or null is
/// empty.
fn table_of(value: Option<Value>) -> Value {
    match value {
        None | Some(Value::Null) => Value::Object(Map::new()),
        // default: a part left out or null is empty by the form's rule, and a string that is no object is kept as it is
        // to fail as it is read.
        Some(Value::String(text)) => object_of(&text).unwrap_or(Value::String(text)),
        Some(other) => other,
    }
}

/// Whether the block is a cell's questions: one the engine's source of answers writes ([`flow::ANSWER`]). What a cell
/// writes of them is the questions it asks.
fn of_questions(flow: &Compiled, block: &BlockId) -> bool {
    flow.blocks.get(block).and_then(|b| b.writers.outside.as_deref()) == Some(flow::ANSWER)
}

/// The blocks the cell writes, in the order the flow gives them.
fn outputs_of<'f>(flow: &'f Compiled, cell: &CellSpec) -> &'f [BlockId] {
    let place = flow.flow.place(&cell.id);
    // default: a `CellSpec` is made only from the cells of the flow that is looked in, so its place is found; a cell
    // the flow did not have would write no blocks, which is the answer to what it writes.
    place.map_or(&[][..], |p| &flow.flow.cells()[p].outputs[..])
}

/// The blocks among the cell's outputs that hold the questions it asks, by name.
fn questions_blocks<'f>(flow: &'f Compiled, cell: &CellSpec) -> Vec<&'f str> {
    (outputs_of(flow, cell).iter())
        .filter(|b| of_questions(flow, b))
        .map(|b| b.as_str())
        .collect()
}

/// A return put into the shape of the form when it is not in it but means it
/// (`as_taken`): the whole form, or the one object that wraps it, written as a string; the form wrapped one level in an
/// object of one key that is no kind of return; a kind, or the blocks a cell writes, written as a string; a kind left
/// out or null; a list left out, null or written as a string, the questions among the blocks included; and, in a
/// question, the null fields of the other shape; and a block the cell writes (`outputs`) written beside `outputs` in
/// the kind that does the work, which is moved into `outputs` unless `outputs` holds one of that name, or `outputs`
/// is not an object. An object written as a string may lack its last closing brace, or have closing brackets too many
/// ([`object_of`]). The questions are those of the blocks of `questions`. A content is never changed and a field the
/// form requires of an item never made up, so what this does not reach fails as it is read. The record of the round
/// keeps the return as the command line printed it (`kept`), before this.
fn normalised(structured: &Value, questions: &[&str], outputs: &[&str]) -> Value {
    let kinds = [ReturnKind::Tools.name(), ReturnKind::Outcome.name()];
    let mut form = match structured {
        // default: a text that is no object stays as it is, a shape that is none of the wrapped ones gives no inner
        // form, and the strict read of the return then fails what was not reached.
        Value::String(text) => object_of(text).unwrap_or_else(|| structured.clone()),
        other => other.clone(),
    };
    let inner = match &form {
        Value::Object(o) if o.len() == 1 && !kinds.iter().any(|k| o.contains_key(*k)) => match o.values().next() {
            Some(Value::String(text)) => object_of(text),
            Some(inner @ Value::Object(_)) => Some(inner.clone()),
            _ => None,
        },
        _ => None,
    };
    if let Some(inner) = inner {
        form = inner;
    }
    let Value::Object(o) = &mut form else { return form };
    for kind in kinds {
        match o.remove(kind) {
            None | Some(Value::Null) => {}
            Some(value) => {
                o.insert(kind.to_string(), table_of(Some(value)));
            }
        }
    }
    if let Some(Value::Object(tools)) = o.get_mut(ReturnKind::Tools.name()) {
        for (name, value) in tools.iter_mut() {
            *value = match REASONS.contains(&name.as_str()) {
                true => table_of(Some(value.take())),
                false => list_of(Some(value.take())),
            };
        }
    }
    if let Some(Value::Object(outcome)) = o.get_mut(ReturnKind::Outcome.name()) {
        for name in LISTS {
            let list = list_of(outcome.remove(name));
            outcome.insert(name.to_string(), list);
        }
        if let Some(names) = outcome.remove(WAITS_FOR_QUESTIONS).filter(|names| !names.is_null()) {
            outcome.insert(WAITS_FOR_QUESTIONS.to_string(), list_of(Some(names)));
        }
        for name in [OUTPUTS, PROTECTED_CHANGES, EXPECTED_CHANGES] {
            let table = table_of(outcome.remove(name));
            outcome.insert(name.to_string(), table);
        }
        // A block of the cell's written one level up, beside `outputs`: which block is meant is plain, so it goes where
        // it is written.
        let to_move: Vec<&str> = match outcome.get(OUTPUTS) {
            Some(Value::Object(written)) => (outputs.iter().copied())
                .filter(|n| {
                    !LISTS.contains(n)
                        && ![WAITS_FOR_QUESTIONS, OUTPUTS, PROTECTED_CHANGES, EXPECTED_CHANGES].contains(n)
                })
                .filter(|n| outcome.contains_key(*n) && !written.contains_key(*n))
                .collect(),
            _ => Vec::new(),
        };
        let moved: Vec<(String, Value)> = (to_move.into_iter())
            .filter_map(|n| outcome.remove(n).map(|block| (n.to_string(), block)))
            .collect();
        if let Some(Value::Object(written)) = outcome.get_mut(OUTPUTS) {
            written.extend(moved);
        }
        if let Some(Value::Object(written)) = outcome.get_mut(OUTPUTS) {
            for name in questions {
                let Some(asked) = written.get_mut(*name) else { continue };
                *asked = list_of(Some(asked.take()));
                let Value::Array(asked) = asked else { continue };
                for question in asked {
                    if let Value::Object(question) = question {
                        // Only the fields of the two shapes; a null of any other name is an unknown field and fails.
                        question.retain(|name, v| !v.is_null() || !QUESTION_FIELDS.contains(&name.as_str()));
                    }
                }
            }
        }
    }
    form
}

/// What came back, from the structured return, read against the cell it was entered for in the flow, in the words of
/// what is written beside the flows; or why it is not one of the form's, in those words.
pub fn came(structured: &Value, flow: &Compiled, cell: &CellSpec, words: &Agents) -> Result<Reading, String> {
    let unread = &words.sent_back.unreadable_why;
    let not_of_its_form = |e: serde_json::Error| fill(&unread.not_of_its_form, &[("error", &e.to_string())]);
    let asking = questions_blocks(flow, cell);
    let names: Vec<&str> = outputs_of(flow, cell).iter().map(|b| b.as_str()).collect();
    let r: Return = serde_json::from_value(normalised(structured, &asking, &names)).map_err(not_of_its_form)?;
    let mut found = Vec::new();
    let mut came = Came {
        // A return that asks for tools and does no work deals with nothing.
        dealt_with: Some(Vec::new()),
        ..Came::default()
    };
    // A return is of one kind, never both, whatever each holds.
    let both = r.tools.is_some() && r.outcome.is_some();
    // default: a return of neither kind says why of no file.
    let (mut protected, mut expected) = (BTreeMap::new(), BTreeMap::new());
    if let Some(mut outcome) = r.outcome {
        if outcome.waits_for_questions.is_some() && !flow.named_waits {
            let error = format!("unknown field `{WAITS_FOR_QUESTIONS}`");
            return Err(fill(&unread.not_of_its_form, &[("error", &error)]));
        }
        let said = std::mem::take(&mut outcome.protected_changes);
        protected = said;
        expected = std::mem::take(&mut outcome.expected_changes);
        let (dealt_with, none) = cell.dealt_with(&outcome.dealt_with);
        found.extend(none.into_iter().map(|name| Unmet::NotWatched { name }));
        came.dealt_with = Some(dealt_with);
        let (writes, asked) = writes(&outcome, flow, cell, &mut found);
        came.writes = writes;
        // A block named as written with its meaning unchanged that the cell writes and the return does not write changes
        // nothing; a name that is none of the cell's blocks is, most likely, a block's name written wrong.
        let outputs = outputs_of(flow, cell);
        for name in &outcome.meaning_unchanged {
            let block = BlockId(name.clone());
            if !outcome.outputs.contains_key(name) && !outputs.contains(&block) {
                found.push(Unmet::UnchangedNotWritten { block });
            }
        }
        let mut questions = Vec::new();
        for value in asked {
            let asked: Vec<QuestionIn> = serde_json::from_value(value).map_err(not_of_its_form)?;
            questions.extend(asked.into_iter().map(question));
        }
        came.said = Box::new(Said {
            questions,
            observations: outcome.observations.into_iter().map(Into::into).collect(),
            waits_for_questions: (outcome.waits_for_questions).map(|names| names.into_iter().map(Into::into).collect()),
        });
        self::questions(&came.said.questions, flow, words, &mut found);
    }
    if let Some(mut tools) = r.tools {
        // Why the work changes files, which stands beside the requests and is no tool.
        let mut reasons = |name: &str| -> Result<BTreeMap<String, String>, String> {
            match tools.remove(name) {
                Some(said) => serde_json::from_value(said).map_err(not_of_its_form),
                // default: a return that names no file gives no reason, which is none to say.
                None => Ok(BTreeMap::new()),
            }
        };
        let (said, said_expected) = (reasons(PROTECTED_CHANGES)?, reasons(EXPECTED_CHANGES)?);
        came.asks = asks(tools, cell, &mut found, words)?;
        // A return of both kinds is sent back; what its work's kind says stands.
        if !both {
            protected = said;
            expected = said_expected;
        }
    }
    if both {
        found.push(Unmet::AsksAndWorks);
    }
    came.found = found;
    Ok(Reading {
        came,
        protected,
        expected,
    })
}

/// What is wrong with the questions the return asks that its reading sees, in the order it wrote them: one that
/// recommends none of its options, or has none; and one with the name of a question the engine itself asks, of a
/// protected change, of a hold before the merge or of a test of an answer of the flow, which is the engine's from before
/// it is first asked.
fn questions(asked: &[Question], flow: &Compiled, words: &Agents, found: &mut Vec<Unmet>) {
    let of_tests =
        |name: &str| (flow.flow.tests().values()).any(|t| t.answer.as_ref().is_some_and(|a| a.question == name));
    for question in asked {
        let name = || question.name().to_string();
        let engine = [&words.asks.protected.name, &words.asks.hold.name];
        if engine.iter().any(|taken| question.name() == taken.as_str()) || of_tests(question.name()) {
            found.push(Unmet::QuestionTaken { name: name() });
            continue;
        }
        let Question::Asked {
            recommends, options, ..
        } = question
        else {
            continue;
        };
        if !recommends.is_some_and(|r| r >= 1 && r <= options.len() as u64) {
            found.push(Unmet::NotAnOption { name: name() });
        }
    }
}

/// Each block the return writes, in the order the cell writes them, then any other in the order of its name: one the
/// cell writes there, as a string or as a choice's value with its line of why, which is kept as its content. A block
/// that is not among the cell's outputs, and one in a shape neither a block nor a choice has, is found. Beside them,
/// what the return writes of the record of the work's questions, which is read as the questions it asks: their entries
/// are the engine's to write.
fn writes(outcome: &Outcome, flow: &Compiled, cell: &CellSpec, found: &mut Vec<Unmet>) -> (Vec<Handed>, Vec<Value>) {
    let outputs = outputs_of(flow, cell);
    let mut names: Vec<&String> = outcome.outputs.keys().collect();
    names.sort_by_key(|name| {
        let at = outputs.iter().position(|b| b.as_str() == name.as_str());
        // default: unknown block names sort last and are found as `NotAnOutput`, and a value of a shape neither a block
        // nor a choice has is found as misshapen.
        (at.unwrap_or(usize::MAX), name.as_str())
    });
    let mut handed = Vec::new();
    let mut asked = Vec::new();
    for name in names {
        let block = BlockId(name.clone());
        if !outputs.contains(&block) {
            found.push(Unmet::NotAnOutput { block });
            continue;
        }
        let declared = flow.blocks.get(&block);
        if of_questions(flow, &block) {
            asked.push(outcome.outputs[name].clone());
            continue;
        }
        let matters = !outcome.meaning_unchanged.contains(name);
        let (content, value) = match &outcome.outputs[name] {
            Value::String(content) => (content.clone(), None),
            Value::Object(choice) => match (choice.len(), choice.get("value"), choice.get("why")) {
                (2, Some(Value::String(value)), Some(Value::String(why))) => (why.clone(), Some(value.clone())),
                _ => {
                    found.push(misshapen(declared.is_some_and(|d| d.values.is_some()), block));
                    continue;
                }
            },
            _ => {
                found.push(misshapen(declared.is_some_and(|d| d.values.is_some()), block));
                continue;
            }
        };
        // A text over the most lines its block's file lets a version hold is found, and not taken.
        if let Some(most) = declared.and_then(|d| d.most_lines).map(|most| most.get()) {
            let lines = flow::lines(&content);
            if lines > most {
                found.push(Unmet::TooManyLines { block, lines, most });
                continue;
            }
        }
        handed.push(Handed {
            block,
            content,
            matters,
            value,
        });
    }
    (handed, asked)
}

/// What is wrong with a block written in a shape neither a block nor a choice has: a choice is not written as its value
/// and its line of why, and another block not as a string.
fn misshapen(choice: bool, block: BlockId) -> Unmet {
    if choice {
        Unmet::NoValue { block }
    } else {
        Unmet::NotAChoice { block }
    }
}

/// The calls the return asks for, each request of a tool one call, in the order the cell names its tools, then any
/// other in the order of its name; a tool the cell may not ask for is found, and so is one asked more often than its
/// file lets one return ask it (`requests`). Or why they are not of the form: a tool's requests that are no list.
fn asks(
    tools: Map<String, Value>,
    cell: &CellSpec,
    found: &mut Vec<Unmet>,
    words: &Agents,
) -> Result<Vec<Ask>, String> {
    let mut tools: Vec<(String, Value)> = tools.into_iter().collect();
    tools.sort_by_key(|(name, _)| {
        let at = cell.tools.iter().position(|t| t == name);
        // default: a tool the cell does not name sorts last and is found as `NotATool`, and a request that is no list
        // is refused with why.
        (at.unwrap_or(usize::MAX), name.clone())
    });
    let mut asks = Vec::new();
    for (name, requests) in tools {
        let Value::Array(requests) = requests else {
            return Err(fill(
                &words.sent_back.unreadable_why.requests_not_a_list,
                &[("name", &name)],
            ));
        };
        if !cell.tools.contains(&name) {
            found.push(Unmet::NotATool { name: name.clone() });
        } else if let Some(most) = words.tools.get(&name).map(|tool| tool.requests)
            && requests.len() > most
        {
            let count = requests.len();
            found.push(Unmet::TooManyRequests {
                name: name.clone(),
                count,
                most,
            });
        }
        for request in requests {
            asks.push(Ask::Tool {
                name: name.clone(),
                input: request.to_string(),
            });
        }
    }
    Ok(asks)
}

/// A question as the return writes it, as the engine keeps it.
fn question(q: QuestionIn) -> Question {
    match q {
        QuestionIn::Asked(q) => Question::Asked {
            name: q.name,
            waits: q.waits,
            recommends: Some(q.recommends),
            ask: q.ask,
            options: (q.options.into_iter())
                .map(|o| Way {
                    does: o.does,
                    follows: o.follows,
                })
                .collect(),
            about: None,
            reasons: BTreeMap::new(),
        },
        QuestionIn::Withdraw(q) => Question::Withdrawn {
            name: q.withdraw,
            why: q.why,
        },
        QuestionIn::EarlierWithdrawal(q) => Question::Withdrawn {
            name: q.name,
            why: q.withdrawn,
        },
    }
}

#[cfg(test)]
mod tests;
