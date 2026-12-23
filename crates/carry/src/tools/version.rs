//! The tool `version`: a version of a datum the asking cell is given, by the datum's name and the version's number among
//! its versions, the number a message tells it by (decision a-version-is-numbered-within-its-datum). It is answered at
//! once from the work as it was kept when the call was handed out, with no host. Its result is what it gave
//! ([`work::Gave`]): the version by the place that wrote it, whose content the records hold already, or what it said in
//! place of one. A round is given it as [`given`] says: the version as a message gives a datum given `latest`, whole as
//! far as a message gives a version whole, and past that cut, with the file that holds it whole.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use decide::{BlockId, HaltId, RunId};
use flow::Compiled;
use flow::agents::{Agents, ResultGiven, fill};
use serde::Deserialize;
use work::{Ask, Gave, Halt, VERSION};

/// The names of the tool's texts, each of which its file must give: where the request cannot be read, where it names a
/// datum the cell is not given, where it names a number the datum has no version of, and after a version given cut.
const TEXTS: [&str; 4] = ["unreadable", "not_given", "no_version", "cut"];

/// What the tool answers by: the files beside the flows, whose `agents/tools/version.toml` gives its texts and whose
/// message says what a cell is given.
#[derive(Clone, Debug)]
pub struct Words {
    beside: Arc<Agents>,
}

impl Words {
    /// The tool as these files beside the flows define it: none where they define no tool `version`; why not, where its
    /// file lacks a text it says.
    pub fn of(beside: &Agents) -> Result<Option<Words>, String> {
        let Some(tool) = beside.tools.get(VERSION) else {
            return Ok(None);
        };
        let file = beside.root.join("agents/tools").join(format!("{VERSION}.toml"));
        for name in TEXTS {
            if tool.texts.get(name).is_none_or(|text| text.trim().is_empty()) {
                return Err(format!(
                    "{}: [texts] {name} must not be missing or empty",
                    file.display()
                ));
            }
        }
        Ok(Some(Words {
            beside: Arc::new(beside.clone()),
        }))
    }

    /// What the call of the run asking for this, of a work of this flow as it is kept, gave, as its result keeps it.
    pub fn answer(&self, flow: &Compiled, kept: &work::Work, run: RunId, input: &str) -> String {
        self.gave(flow, kept, run, input).kept()
    }

    fn gave(&self, flow: &Compiled, kept: &work::Work, run: RunId, input: &str) -> Gave {
        let said = |name: &str, places: &[(&str, &str)]| Gave::Said(fill(text(&self.beside, name), places));
        let request: Request = match serde_json::from_str(input) {
            Ok(request) => request,
            Err(e) => return said("unreadable", &[("error", &e.to_string())]),
        };
        let records = &kept.records;
        let started = records.started.iter().find(|started| started.run == run);
        let cell = started.and_then(|started| flow.cells.iter().find(|cell| cell.id == started.cell));
        // What a round of the cell is given, as its message gives it.
        // default: a run whose cell the flow does not hold is given no datum, and so may ask for none, as `may_change`
        // takes such a run for one that may not change the branch.
        let given: Vec<BlockId> = cell.map_or_else(Vec::new, |cell| {
            (context::message::given(&self.beside, cell).into_iter())
                .map(|given| given.block)
                .collect()
        });
        let block = BlockId::from(request.block.as_str());
        if !given.contains(&block) {
            let names: Vec<String> = given.iter().map(|b| format!("`{}`", b.as_str())).collect();
            return said("not_given", &[("block", &request.block), ("given", &names.join(", "))]);
        }
        match records.place(&block, request.version) {
            Some(at) => Gave::Version { block, at },
            None => {
                let count = (records.next_number(&block) - 1).to_string();
                let number = request.version.to_string();
                said(
                    "no_version",
                    &[("block", &request.block), ("number", &number), ("count", &count)],
                )
            }
        }
    }
}

/// The text of this name in the tool's file beside the flows, which [`Words::of`] finds there.
fn text<'a>(beside: &'a Agents, name: &str) -> &'a str {
    // default: `Words::of` refuses a file that lacks any of `TEXTS`, the only names asked for, and files that define no
    // such tool answer no call of it with what it gave.
    (beside.tools.get(VERSION)).map_or("", |tool| tool.texts.get(name).map_or("", String::as_str))
}

/// What a round is given of each of the calls named of the tool the work holds a result of, and the whole of each it
/// is given cut, written to the file in `dir` it names: a version as a message gives a datum given `latest`, whole as
/// far as a message gives a version whole and past that cut, with the tool's `cut` words; what the tool said, as it said
/// it; each with the sentence a round is given in its place where the round's results together pass the bytes the
/// words allow, that it may be asked for again, the tool keeping no result ([`super::left_out_of`]). The calls are
/// those the round is given (`context::needs`), and the files are written for that round alone, as the other tools'
/// are ([`super::keep_wholes`]).
pub async fn given(
    flow: &Compiled,
    beside: &Agents,
    work: &work::Work,
    dir: &Path,
    calls: impl IntoIterator<Item = HaltId>,
) -> Result<BTreeMap<HaltId, context::GivenResult>, String> {
    let content_bytes = beside.given.bound.content_bytes;
    let cut_words = text(beside, "cut").to_string();
    let mut out = BTreeMap::new();
    for call in calls {
        let Some((call, asked)) = work.halts.get_key_value(&call) else {
            continue;
        };
        let Halt::Asked(Ask::Tool { name, .. }) = asked else {
            continue;
        };
        let Some(result) = (name == VERSION).then(|| work.results.get(call)).flatten() else {
            continue;
        };
        let result = result.read()?;
        let (whole, content) = match Gave::read(&result) {
            Some(Gave::Version { block, at }) => {
                let given = context::given_version(flow, beside, work, &block, at)?;
                // default: `given_version` refuses a version the work keeps no content of, so none is missing here.
                let content = (work.content(&block, at)?).map_or(0, |c| c.trim_end_matches('\n').len());
                (given, Some(content))
            }
            Some(Gave::Said(said)) => (said, None),
            Some(Gave::Within { .. }) => {
                return Err(format!(
                    "the records keep the result of call {call:?} of `version` as a place in a datum, which it never is"
                ));
            }
            // A call the engine ended itself, as one withdrawn, or answered as no tool it has, has those words.
            None => (result.to_string(), None),
        };
        // A version is measured as a message measures it, by its content alone: one no longer than the bound is given
        // whole, and one longer is cut after the bound's bytes of its content, its heading and its fence's opening line
        // before them, the fence closing on its last line.
        let bound = match content {
            Some(content) if content <= content_bytes => whole.len(),
            Some(content) => {
                // default: a version with content is given in a fence, whose closing line follows a line break.
                let closing = whole.len() - whole.rfind('\n').unwrap_or(whole.len());
                whole.len() - closing - content + content_bytes
            }
            None => content_bytes,
        };
        let bound = ResultGiven {
            bound,
            cut: cut_words.clone(),
            cut_each: String::new(),
        };
        let file = super::file_of(dir, *call);
        if whole.len() > bound.bound {
            tokio::fs::create_dir_all(dir)
                .await
                .map_err(|e| format!("{}: {e}", dir.display()))?;
            tokio::fs::write(&file, &whole)
                .await
                .map_err(|e| format!("{}: {e}", file.display()))?;
        }
        let file = file.display().to_string();
        let full = super::cut(&whole, whole.len(), false, Some(&bound), &file);
        let filed = super::filed(work, *call, beside.tools.get(VERSION));
        let left_out = super::left_out_of(&beside.results, filed, whole.len(), &file);
        out.insert(*call, context::GivenResult { full, left_out });
    }
    Ok(out)
}

/// A request of the tool.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    block: String,
    version: u64,
}

#[cfg(test)]
mod tests;
