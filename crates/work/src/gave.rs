//! A result of a call that points into a version of a datum, so that the text is kept once, in that version (principle
//! `stored-content-is-kept-small`). Of the tool `version` it is the version the call gave, by the datum and the place of
//! the entry that wrote it, or what the tool said in place of one; its tool's file says its results are not kept, so the
//! records keep none of it, and the work holds it in memory for the rounds given it (module [`crate::made_again`]). Of
//! a call of `run_tests` or `fork` that a datum gives, it is where in the datum's version the result stands, and the
//! records keep that; such a result that is no [`Gave`] is the text itself, as of a flow with no such datum. Whoever
//! reads what a call came to reads it through [`Work::result_text`], so that nothing reads what is held in place of a
//! text as if it were the result.

use std::sync::Arc;

use decide::{BlockId, HaltId, Seq};
use serde::{Deserialize, Serialize};

use crate::{Ask, Halt, Unreadable, Work};

/// The name of the tool that gives a version of a datum the asking cell is given.
pub const VERSION: &str = "version";

/// The tool that runs the project's tests and checks, and the source of the datum that gives each call of it with what
/// it asked for and what it gave.
pub const RUN_TESTS: &str = "run_tests";
pub const TEST_RUNS: &str = "test_runs";

/// The tool that asks a fork of a round, and the source of the datum that gives each call of it.
pub const FORK: &str = "fork";
pub const FORK_RUNS: &str = "fork_runs";

/// What the result of a call points at.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Gave {
    /// The version of this block written at this place.
    Version { block: BlockId, at: Seq },
    /// What the tool said in place of a version, as where the request names a datum the cell is not given.
    Said(String),
    /// The `len` bytes from `from` of the version of this block written at this place.
    Within {
        block: BlockId,
        at: Seq,
        from: usize,
        len: usize,
    },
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
    /// work keeps it, or what it said in place of one; of a call of `run_tests` or `fork` whose result a datum holds,
    /// that part of the datum's version, byte for byte as the call gave it; of any other, its result as kept. None
    /// where the call has no result, where the work does not hold its result, as of a tool whose results are not kept
    /// once the work was read from the store again (module [`crate::made_again`]), or where what it points at is not
    /// among the contents the work keeps. Fails where a text it needs cannot be read.
    pub fn result_text(&self, call: HaltId) -> Result<Option<Arc<str>>, Unreadable> {
        let Some(result) = self.results.get(&call) else {
            return Ok(None);
        };
        let result = result.read()?;
        let Some(tool) = self.tool_of(call) else {
            return Ok(Some(result));
        };
        match (tool, Gave::read(&result)) {
            (VERSION, Some(Gave::Version { block, at })) => self.content(&block, at),
            (VERSION, Some(Gave::Said(said))) => Ok(Some(said.into())),
            (RUN_TESTS | FORK, Some(Gave::Within { block, at, from, len })) => {
                let content = self.content(&block, at)?;
                Ok(content.and_then(|content| Some(Arc::from(content.get(from..from.checked_add(len)?)?))))
            }
            _ => Ok(Some(result)),
        }
    }

    /// The bytes of what a call came to, as [`Work::result_text`] gives it, without reading it: a result left in the
    /// store is read by none of what it points at, being longer than a pointer is. None where the call has no result
    /// the work holds or points at.
    pub fn result_len(&self, call: HaltId) -> Option<usize> {
        let result = self.results.get(&call)?;
        let Some(tool) = self.tool_of(call).filter(|_| !result.is_stored()) else {
            return Some(result.len());
        };
        // default: a result that is held is read without fail; were one not, its own length would be all there is.
        let Ok(held) = result.read() else {
            return Some(result.len());
        };
        let content = |block: BlockId, at: Seq| self.contents.get(&(block, at)).map(crate::Text::len);
        match (tool, Gave::read(&held)) {
            (VERSION, Some(Gave::Version { block, at })) => content(block, at),
            (VERSION, Some(Gave::Said(said))) => Some(said.len()),
            (RUN_TESTS | FORK, Some(Gave::Within { block, at, from, len })) => from
                .checked_add(len)
                .filter(|end| Some(*end) <= content(block, at))
                .map(|_| len),
            _ => Some(result.len()),
        }
    }

    /// The name of the tool the halt asked for, where it asked for one.
    fn tool_of(&self, call: HaltId) -> Option<&str> {
        match self.halts.get(&call) {
            Some(Halt::Asked(Ask::Tool { name, .. })) => Some(name),
            _ => None,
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
        work.results.insert(HaltId(1), result.into());
        work.contents
            .insert((BlockId::from("plan"), Seq(4)), "The plan.".into());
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
            work(VERSION, &kept).result_text(HaltId(1)).expect("held").as_deref(),
            Some("The plan.")
        );
        let said = Gave::Said("No such datum.".to_string()).kept();
        assert_eq!(
            work(VERSION, &said).result_text(HaltId(1)).expect("held").as_deref(),
            Some("No such datum.")
        );
        assert_eq!(
            work("query", &kept).result_text(HaltId(1)).expect("held").as_deref(),
            Some(kept.as_str())
        );
        let missing = Gave::Version {
            block: BlockId::from("plan"),
            at: Seq(5),
        };
        assert_eq!(
            work(VERSION, &missing.kept()).result_text(HaltId(1)).expect("held"),
            None
        );
        assert_eq!(work(VERSION, &kept).result_text(HaltId(2)).expect("held"), None);
    }

    // A result of `run_tests` or `fork` that points into a version is read as those bytes of it, and one that does not is
    // read as it is kept; a range the version does not hold is no result. Fails where a reader is given the pointer, or
    // bytes of the version that are not the result's.
    #[test]
    fn a_result_that_points_into_a_version_is_read_as_those_bytes_of_it() {
        let within = |from, len| {
            let block = BlockId::from("plan");
            Gave::Within {
                block,
                at: Seq(4),
                from,
                len,
            }
            .kept()
        };
        for tool in [RUN_TESTS, FORK] {
            assert_eq!(
                work(tool, &within(4, 4))
                    .result_text(HaltId(1))
                    .expect("held")
                    .as_deref(),
                Some("plan")
            );
            assert_eq!(work(tool, &within(4, 40)).result_text(HaltId(1)).expect("held"), None);
            assert_eq!(
                work(tool, "a passed.").result_text(HaltId(1)).expect("held").as_deref(),
                Some("a passed.")
            );
        }
        let kept = within(4, 4);
        assert_eq!(
            work("query", &kept).result_text(HaltId(1)).expect("held").as_deref(),
            Some(kept.as_str())
        );
    }
}
