//! Drain only the works already waiting to check and merge. The driver takes the request and
//! changes the gate in one call. No check or merge runs outside the normal flow and its guards.
use super::*;

impl Held {
    pub(super) fn can_drain(&self) -> bool {
        let records = &self.work.records;
        if self.standing != Standing::Going
            || self.turned.now().is_none()
            || decide::paused(records)
            || decide::stopping(records).is_some()
        {
            return false;
        }
        match decide(&self.flow.flow, records) {
            Decision::Busy { .. } => true,
            Decision::Run { cell, .. } | Decision::GoOn { cell, .. } => self
                .flow
                .cells
                .iter()
                .any(|spec| spec.id == cell && spec.kind == flow::Kind::Engine),
            Decision::Wait { .. } => self.anew,
            _ => false,
        }
    }
}

impl Driver {
    /// A work leaves once, even if its wait is answered or it comes back to the queue later.
    /// Report whether a work left so the driver can give the next work its turn.
    pub(super) fn finish_drains(&mut self, now: Time, todos: &mut Vec<Todo>) -> Result<bool, Fault> {
        if self.stop_queue.is_empty() && self.queued_pauses.is_empty() {
            return Ok(false);
        }
        let blocked = self.gate().holds_acts();
        let before = self.stop_queue.len();
        self.stop_queue
            .retain(|n| !blocked && self.works.get(n).is_some_and(Held::can_drain));
        let done: Vec<_> = self
            .queued_pauses
            .keys()
            .copied()
            .filter(|n| blocked || !self.works.get(n).is_some_and(Held::can_drain))
            .collect();
        let changed = before != self.stop_queue.len() || !done.is_empty();
        for number in done {
            let Some((batch, actor)) = self.queued_pauses.remove(&number) else {
                continue;
            };
            if self.works.get(&number).is_some_and(|held| {
                held.standing == Standing::Going
                    && !decide::paused(&held.work.records)
                    && decide::stopping(&held.work.records).is_none()
            }) {
                self.pause_in_batch(now, number, Pauser::Person, batch, Some(&actor), todos)?;
            }
        }
        Ok(changed)
    }

    pub(super) fn pause_in_batch(
        &mut self,
        now: Time,
        number: WorkNumber,
        by: Pauser,
        batch: u64,
        acted: Option<&Acted>,
        todos: &mut Vec<Todo>,
    ) -> Result<(), Fault> {
        let words = &self.works[&number].flow.waits.paused;
        let words = match by {
            Pauser::Person => &words.batch_owner,
            Pauser::Engine => &words.batch_engine,
        };
        let why = fill(words, &[("batch", &batch.to_string())]);
        let paused = Event::Paused {
            by,
            why: Some(why),
            waits_for: Vec::new(),
            batch: Some(batch),
        };
        self.step_one_by(now, number, (Source::Together, paused), false, acted, todos)
    }
}
