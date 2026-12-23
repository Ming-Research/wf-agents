//! Which references each push to the place names, and what comes of a step's pushes: batches, a refused batch halved,
//! and a bound on the pushes that keep nothing. It makes no push itself.

use std::collections::{BTreeMap, VecDeque};

use super::why_not;
use crate::git;

/// The most references one push names. GitHub refused every reference of a push of about 950 and took 50
/// (`research/backup-push-refused.md`).
const BATCH: usize = 50;

/// The most pushes of a project in one step that keep nothing: enough to halve a batch down to the one reference the
/// place will not take, twice over, and a bound on what is sent again while the place takes nothing at all.
const EMPTY_PUSHES: usize = 16;

/// A reference to push: the commit, and the name it is kept under.
#[derive(Clone, Debug)]
pub(super) struct Spec {
    pub(super) commit: String,
    pub(super) to: String,
}

/// The name a commit is kept under beside what is kept under `to`, `kept` being the project's part of the names.
pub(super) fn aside_of(kept: &str, to: &str, commit: &str) -> String {
    // default: every name asked of is under the project's kept ones, which it begins with.
    let name = to.strip_prefix(kept).unwrap_or(to);
    format!("{kept}/aside{name}/{commit}")
}

/// The pushes of a project in one step: the batches still to be pushed and what came of those that were.
pub(super) struct Delivery {
    /// The project's part of the names.
    kept: String,
    queue: VecDeque<Vec<Spec>>,
    /// What the place refused and has not taken since, by the name it was to be kept under.
    refused: BTreeMap<String, String>,
    /// What git said of the first push that failed, the one that named the most.
    said: Option<String>,
    /// How many pushes kept nothing.
    empty: usize,
}

impl Delivery {
    /// These references, to be pushed in this order, under the project's part of the names `kept`.
    pub(super) fn new(kept: String, wanted: Vec<Spec>) -> Delivery {
        Delivery {
            kept,
            queue: wanted.chunks(BATCH).map(<[Spec]>::to_vec).collect(),
            refused: BTreeMap::new(),
            said: None,
            empty: 0,
        }
    }

    /// What the next push names; none where all have been tried or the bound of empty pushes is met.
    pub(super) fn next(&mut self) -> Option<Vec<Spec>> {
        match self.empty < EMPTY_PUSHES {
            true => self.queue.pop_front(),
            false => None,
        }
    }

    /// Takes what came of the push of this batch: what git did not push as it diverged is pushed beside what is kept,
    /// and a batch of which nothing was kept is halved and tried again after the others.
    pub(super) fn settle(&mut self, batch: &[Spec], pushed: git::Said) {
        let kept = &self.kept;
        let mut taken = 0;
        let mut diverged = Vec::new();
        for line in pushed.out.lines() {
            let mut parts = line.split('\t');
            let (Some(flag), Some((_, to))) = (parts.next(), parts.next().and_then(|p| p.split_once(':'))) else {
                continue;
            };
            if flag != "!" {
                taken += 1;
                self.refused.remove(to);
            } else if line.contains("\t[rejected]") {
                // git itself did not push it, as it does not hold what is kept of it: it goes beside that.
                diverged.extend(batch.iter().find(|spec| spec.to == to).map(|spec| Spec {
                    commit: spec.commit.clone(),
                    to: aside_of(kept, to, &spec.commit),
                }));
                self.refused.remove(to);
            } else {
                self.refused.insert(to.to_string(), line.to_string());
            }
        }
        let rest: Vec<Spec> = (batch.iter())
            .filter(|spec| {
                let aside = aside_of(kept, &spec.to, &spec.commit);
                !diverged.iter().any(|d: &Spec| d.to == aside)
            })
            .cloned()
            .collect();
        if !diverged.is_empty() {
            // Before the retries, so that what takes nothing else does not keep it from being tried.
            self.queue.push_front(diverged);
        }
        if pushed.ok || rest.is_empty() {
            return;
        }
        self.said.get_or_insert(pushed.err);
        if taken > 0 {
            return;
        }
        self.empty += 1;
        if self.empty == EMPTY_PUSHES {
            return;
        }
        if rest.len() > 1 {
            let (first, second) = rest.split_at(rest.len() / 2);
            self.queue.push_back(first.to_vec());
            self.queue.push_back(second.to_vec());
        } else {
            // A single reference is not halved: it is said.
            for spec in rest {
                (self.refused.entry(spec.to.clone())).or_insert_with(|| format!("not kept: {}", spec.to));
            }
        }
    }

    /// Whether all that was to be kept is, or why not.
    pub(super) fn ended(self) -> Result<(), String> {
        // Every failure was mended where what was refused was all taken by a later push and no bound was met.
        if self.refused.is_empty() && self.empty < EMPTY_PUSHES {
            return Ok(());
        }
        let mut why = why_not(
            self.refused.values().map(String::as_str),
            // default: where no push failed git said nothing of one, and the refused lines alone are why.
            self.said.as_deref().unwrap_or_default(),
        );
        if self.empty == EMPTY_PUSHES {
            why = format!("given up after {EMPTY_PUSHES} pushes that kept nothing\n{why}");
        }
        Err(why)
    }
}

#[cfg(test)]
mod tests;
