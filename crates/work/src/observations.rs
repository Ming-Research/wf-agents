//! The observations a run keeps as it finishes: what its agent came across beyond the work, as the `observations` of
//! its returns said it.
//!
//! A run keeps those of the return it was taken on, and those of each return of it that was sent back: a return after
//! one that was sent back says only what was wrong with it, and what it did not name stands, so no later return says
//! again what an earlier one observed.

use decide::RunId;

use crate::{Back, Work};

/// An observation a run kept as it finished: the `n`th text, counting from one, of the `observations` of what came back
/// at the end of its round of this number, the first being one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Observed {
    pub run: RunId,
    pub round: usize,
    pub n: usize,
}

/// The observations the run keeps as it finishes: of each of its returns, in the order of its rounds, each return's in
/// its order.
pub fn kept(work: &Work, run: RunId) -> Vec<Observed> {
    (work.back.range((run, 0)..=(run, usize::MAX)))
        .filter_map(|(&(_, round), back)| match &**back {
            Back::Returned { said, .. } => Some((round, said.observations.len())),
            _ => None,
        })
        .flat_map(|(round, said)| (1..=said).map(move |n| Observed { run, round, n }))
        .collect()
}

/// The text of an observation a run kept: the `n`th of the `observations` of what came back at the end of its round,
/// none where the work holds no such return or it has fewer.
pub fn text<'a>(work: &'a Work, observed: &Observed) -> Option<&'a str> {
    match &**work.back.get(&(observed.run, observed.round))? {
        Back::Returned { said, .. } => (observed.n.checked_sub(1))
            .and_then(|i| said.observations.get(i))
            .map(String::as_str),
        _ => None,
    }
}
