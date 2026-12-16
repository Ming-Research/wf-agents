//! The observations a run keeps as it finishes: what its agent came across beyond the work, as the `observations` of
//! its returns said it.
//!
//! As a run finishes, it keeps the first occurrence of each full text in the work. The reports in each round's
//! return are kept as handed in, including repeats.

use std::sync::Arc;

use decide::{List, RunId, SharedMap};

use crate::{Back, Work};

/// An observation a run kept as it finished: the `n`th text, counting from one, of the `observations` of what came back
/// at the end of its round of this number, the first being one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Observed {
    pub run: RunId,
    pub round: usize,
    pub n: usize,
}

/// The positions of the observations kept, and an index that shares their texts with their returns.
#[derive(Clone, Debug)]
pub struct Observations {
    positions: List<Observed>,
    texts: Option<SharedMap<Arc<str>, ()>>,
}

impl Observations {
    pub fn positions(&self) -> &List<Observed> {
        &self.positions
    }

    /// The positions read for part of a work, which may lack the returns or positions needed for the index.
    pub fn for_part(positions: List<Observed>) -> Self {
        Self { positions, texts: None }
    }

    /// Restores the index from the positions already numbered by the store, including any old repeated texts.
    /// Reports in a run that has yet to finish are still in its returns alone.
    pub fn restore(positions: List<Observed>, work: &Work) -> Result<Self, Observed> {
        let mut texts = SharedMap::new();
        for position in &positions {
            let text = reported(work, position).ok_or(*position)?;
            texts.insert(Arc::clone(text), ());
        }
        Ok(Self {
            positions,
            texts: Some(texts),
        })
    }
}

impl Default for Observations {
    fn default() -> Self {
        Self {
            positions: List::new(),
            texts: Some(SharedMap::new()),
        }
    }
}

impl PartialEq for Observations {
    fn eq(&self, other: &Self) -> bool {
        self.positions == other.positions
    }
}

impl Eq for Observations {}

/// Registers reports as their run finishes, in round order and in each return's order.
pub fn keep(work: &mut Work, run: RunId) {
    let Observations { positions, texts } = &mut work.observed;
    let texts = texts
        .as_mut()
        .expect("finishing a run needs the work's full observation history");
    for (&(_, round), back) in work.back.range((run, 0)..=(run, usize::MAX)) {
        let Back::Returned { said, .. } = &**back else { continue };
        for (index, text) in said.observations.iter().enumerate() {
            if texts.insert(Arc::clone(text), ()) {
                positions.push(Observed {
                    run,
                    round,
                    n: index + 1,
                });
            }
        }
    }
}

/// The text of an observation a run kept: the `n`th of the `observations` of what came back at the end of its round,
/// none where the work holds no such return or it has fewer.
pub fn text<'a>(work: &'a Work, observed: &Observed) -> Option<&'a str> {
    reported(work, observed).map(Arc::as_ref)
}

fn reported<'a>(work: &'a Work, observed: &Observed) -> Option<&'a Arc<str>> {
    match &**work.back.get(&(observed.run, observed.round))? {
        Back::Returned { said, .. } => said.observations.get(observed.n.checked_sub(1)?),
        _ => None,
    }
}
