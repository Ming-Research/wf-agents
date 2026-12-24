//! The architect's remarks on the questions put to the owner, as the loop records them ([`work::remark`]): a remark is
//! written on the latest version of a question that stands unanswered, and is kept as an entry of its own. It is no
//! version of any datum and no answer, so it runs no cell, is put into no round and changes nothing the work goes by.
//! One that could not be of what the owner is asked now is refused, saying why ([`NoRemark`]).

use decide::questions::questions;
use decide::{Decision, decide};
use flow::Compiled;
use work::{
    Remark, Work,
    remark::{self, Awaits, Reservation},
};

use crate::asked::number_of;

/// Why a remark on a question is not taken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoRemark {
    /// The work has ended: no question of it waits for the owner.
    Ended,
    /// The remark says nothing.
    Empty,
    /// The work has no question of this name.
    NoSuchQuestion(String),
    /// The question was withdrawn.
    Withdrawn(String),
    /// The version is not the question's latest. `latest` is the number of that one; none where it has none, as a
    /// question of a cell with no questions of its own.
    NotTheLatest {
        question: String,
        version: u64,
        latest: Option<u64>,
    },
    /// The owner has answered the latest version of the question, with this option.
    Answered { question: String, option: u64 },
    /// The architect tried to end a reservation that is not active on this version.
    NotReserved(String),
}

/// Takes the architect's remark on the version of the question of this number ([`number_of`]), the question's latest;
/// or why it is not taken.
pub(crate) fn write(
    flow: &Compiled,
    work: &mut Work,
    question: String,
    version: u64,
    text: String,
    reservation: Option<Reservation>,
    awaits: Option<Awaits>,
) -> Result<(), NoRemark> {
    let r = &work.records;
    if matches!(decide(&flow.flow, r), Decision::Ended(_)) {
        return Err(NoRemark::Ended);
    }
    if text.trim().is_empty() {
        return Err(NoRemark::Empty);
    }
    let standing = questions(r).get(question.as_str()).copied();
    let Some(standing) = standing else {
        return Err(NoRemark::NoSuchQuestion(question));
    };
    if !standing.stands() {
        return Err(NoRemark::Withdrawn(question));
    }
    let latest = number_of(flow, r, &standing.latest.cell, standing.latest.at);
    if latest != Some(version) {
        return Err(NoRemark::NotTheLatest {
            question,
            version,
            latest,
        });
    }
    if let Some(answer) = standing.answer {
        let option = answer.option;
        return Err(NoRemark::Answered { question, option });
    }
    let on = standing.latest.at;
    if reservation == Some(Reservation::NoLongerReserved) && remark::reservation_on(work, on).is_none() {
        return Err(NoRemark::NotReserved(question));
    }
    let at = work.tick();
    remark::keep(
        work,
        Remark {
            at,
            question,
            version: on,
            text,
            reservation,
            awaits,
        },
    );
    Ok(())
}
