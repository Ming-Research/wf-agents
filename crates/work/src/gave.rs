//! What a call of the tool `version` is held as: the version of a datum it gave, by the datum and the place of the
//! entry that wrote it, never its content, which the work keeps already (principle `stored-content-is-kept-small`); or
//! what the tool said in place of one. Its tool's file says its results are not kept, so the records keep none of it,
//! and the work holds it in memory for the rounds given it (module [`crate::made_again`]). Whoever reads what a call
//! came to reads it through [`Work::result_text`], so that nothing reads what is held in place of a version's content
//! as if it were the result.

use std::borrow::Cow;

use decide::{BlockId, HaltId, Seq};
use serde::{Deserialize, Serialize};

use crate::{Ask, Halt, Work};

/// The name of the tool that gives a version of a datum the asking cell is given.
pub const VERSION: &str = "version";

/// What a call of the tool `version` gave.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Gave {
    /// The version of this block written at this place.
    Version { block: BlockId, at: Seq },
    /// What the tool said in place of a version, as where the request names a datum the cell is not given.
    Said(String),
}

impl Gave {
    /// It as the records keep it, the result of its call: JSON.
    pub fn kept(&self) -> String {
        serde_json::to_string(self).expect("a block's name, a place and a text are written as JSON")
    }

    /// What a result kept as [`Gave::kept`] keeps it says; none where the result is not one.
    pub fn read(kept: &str) -> Option<Gave> {
        // default: a result that is not one of these is none of them, as the doc says, and is read as it is kept.
        serde_json::from_str(kept).ok()
    }
}

impl Work {
    /// What a call came to, as a reader is given it: of the tool `version`, the content of the version it gave, as the
    /// work keeps it, or what it said in place of one; of any other, its result as kept. None where the call has no
    /// result, where the work does not hold its result, as of a tool whose results are not kept once the work was read
    /// from the store again (module [`crate::made_again`]), or where the version it gave is one the work keeps no
    /// content of.
    pub fn result_text(&self, call: HaltId) -> Option<Cow<'_, str>> {
        let result = self.results.get(&call)?;
        let of_version = matches!(self.halts.get(&call), Some(Halt::Asked(Ask::Tool { name, .. })) if name == VERSION);
        match of_version.then(|| Gave::read(result)).flatten() {
            Some(Gave::Version { block, at }) => (self.contents.get(&(block, at))).map(|c| Cow::Borrowed(c.as_str())),
            Some(Gave::Said(said)) => Some(Cow::Owned(said)),
            None => Some(Cow::Borrowed(result.as_str())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A work with the call 1 of this tool, which came to this result, and the content `plan` at 4.
    fn work(tool: &str, result: &str) -> Work {
        let mut work = Work::default();
        let ask = Ask::Tool {
            name: tool.to_string(),
            input: String::new(),
        };
        work.halts.insert(HaltId(1), Halt::Asked(ask));
        work.results.insert(HaltId(1), result.to_string());
        work.contents
            .insert((BlockId::from("plan"), Seq(4)), "The plan.".to_string());
        work
    }

    // A call of `version` that gave a version is read as that version's content, and one that said something in its
    // place as what it said; the result of another tool, though it reads as one of these, as it is kept; and a version
    // the work keeps no content of as no result. Fails where a reader is given what is kept in place of the content.
    #[test]
    fn a_result_of_version_is_read_as_the_content_of_the_version_it_gave_and_any_other_as_kept() {
        let gave = Gave::Version {
            block: BlockId::from("plan"),
            at: Seq(4),
        };
        let kept = gave.kept();
        assert_eq!(Gave::read(&kept), Some(gave));
        assert_eq!(
            work(VERSION, &kept).result_text(HaltId(1)).as_deref(),
            Some("The plan.")
        );
        let said = Gave::Said("No such datum.".to_string()).kept();
        assert_eq!(
            work(VERSION, &said).result_text(HaltId(1)).as_deref(),
            Some("No such datum.")
        );
        assert_eq!(
            work("query", &kept).result_text(HaltId(1)).as_deref(),
            Some(kept.as_str())
        );
        let missing = Gave::Version {
            block: BlockId::from("plan"),
            at: Seq(5),
        };
        assert_eq!(work(VERSION, &missing.kept()).result_text(HaltId(1)), None);
        assert_eq!(work(VERSION, &kept).result_text(HaltId(2)), None);
    }
}
