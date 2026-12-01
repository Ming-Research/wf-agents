//! The clock the loop reads, the one thing of the process that reads one (principle `outside-behind-interfaces`).

use std::future::Future;
use std::pin::Pin;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use work::Time;

/// A clock: the time now, in milliseconds since the start of 1970.
pub trait Clock: Send + Sync {
    /// The time now, or why it cannot be read.
    fn now(&self) -> Result<Time, String>;

    /// Waits this long by this clock: the runtime's own timer, which a clock a test moves may pass at once, moving what
    /// it reads on by the time it did not wait, so that what the loop waits for, and then reads, agrees.
    fn sleep(&self, after: Duration) -> Pin<Box<dyn Future<Output = ()> + Send>> {
        Box::pin(tokio::time::sleep(after))
    }
}

/// The system's clock.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Result<Time, String> {
        let since = (SystemTime::now().duration_since(UNIX_EPOCH))
            .map_err(|_| "the system's clock is set before the start of 1970".to_string())?;
        u64::try_from(since.as_millis())
            .map(Time)
            .map_err(|_| "the system's clock is set beyond what a time can hold".to_string())
    }
}

/// A clock that counts from a time it is given by the runtime's own clock: with the runtime's time paused, as a test
/// pauses it, it reads the times the test makes pass, and the times a work keeps are known to the test.
#[derive(Clone, Copy, Debug)]
pub struct TokioClock {
    from: Time,
    start: tokio::time::Instant,
}

impl TokioClock {
    /// A clock that reads `from` now.
    pub fn new(from: Time) -> Self {
        TokioClock {
            from,
            start: tokio::time::Instant::now(),
        }
    }
}

impl Clock for TokioClock {
    fn now(&self) -> Result<Time, String> {
        // default: a time too big for a count of milliseconds becomes `None` and then an `Err` saying so, which is
        // told.
        let passed = u64::try_from(self.start.elapsed().as_millis()).ok();
        (passed.and_then(|passed| self.from.0.checked_add(passed)))
            .map(Time)
            .ok_or_else(|| "more time has passed than a time can hold".to_string())
    }
}

/// A clock a test moves: it reads the time it was given and what the test moved it on by, and a wait on it ends only
/// where the test moves it past the end of the wait. What waits on it is then in a known place when the test acts: it is
/// parked on the clock ([`ManualClock::parked`]).
#[derive(Debug)]
pub struct ManualClock {
    state: std::sync::Mutex<Moved>,
    /// Told whenever a wait begins.
    began: tokio::sync::Notify,
}

#[derive(Debug)]
struct Moved {
    now: u64,
    /// The waits that have not ended: the time each ends at, and what ends it.
    waits: Vec<(u64, tokio::sync::oneshot::Sender<()>)>,
}

impl ManualClock {
    /// A clock that reads `from` until it is moved.
    pub fn new(from: Time) -> ManualClock {
        ManualClock {
            state: std::sync::Mutex::new(Moved {
                now: from.0,
                waits: Vec::new(),
            }),
            began: tokio::sync::Notify::new(),
        }
    }

    fn state(&self) -> std::sync::MutexGuard<'_, Moved> {
        // default: a poisoned lock is taken over: the clock's state holds a count and the waits, whatever panicked.
        self.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Moves the clock on by this long, ending each wait that ends by then.
    pub fn advance(&self, by: Duration) {
        let mut state = self.state();
        state.now = state
            .now
            .saturating_add(u64::try_from(by.as_millis()).unwrap_or(u64::MAX));
        Self::end_due(&mut state);
    }

    /// Moves the clock on to the end of the wait that ends first, ending it and each that ends then; false, and no
    /// move, where nothing waits on it.
    pub fn advance_to_next_wait(&self) -> bool {
        let mut state = self.state();
        state.waits.retain(|(_, wake)| !wake.is_closed());
        let Some(next) = state.waits.iter().map(|(end, _)| *end).min() else {
            return false;
        };
        state.now = state.now.max(next);
        Self::end_due(&mut state);
        true
    }

    fn end_due(state: &mut Moved) {
        let now = state.now;
        let (due, later): (Vec<_>, Vec<_>) = std::mem::take(&mut state.waits)
            .into_iter()
            .partition(|(end, _)| *end <= now);
        state.waits = later;
        for (_, wake) in due {
            // default: a wait that was given up has nothing to be woken, its receiver being gone.
            let _ = wake.send(());
        }
    }

    /// Returns once something waits on the clock, which the caller then finds parked until it moves the clock.
    pub async fn parked(&self) {
        loop {
            let began = self.began.notified();
            tokio::pin!(began);
            // Enrolled before the waits are looked at, so that a wait that begins between is not missed.
            began.as_mut().enable();
            {
                let mut state = self.state();
                state.waits.retain(|(_, wake)| !wake.is_closed());
                if !state.waits.is_empty() {
                    return;
                }
            }
            began.await;
        }
    }
}

impl Clock for ManualClock {
    fn now(&self) -> Result<Time, String> {
        Ok(Time(self.state().now))
    }

    fn sleep(&self, after: Duration) -> Pin<Box<dyn Future<Output = ()> + Send>> {
        let mut state = self.state();
        if after.is_zero() {
            return Box::pin(std::future::ready(()));
        }
        let (wake, ended) = tokio::sync::oneshot::channel();
        let end = state
            .now
            .saturating_add(u64::try_from(after.as_millis()).unwrap_or(u64::MAX));
        state.waits.push((end, wake));
        drop(state);
        self.began.notify_waiters();
        Box::pin(async move {
            // default: a clock that is dropped ends what waits on it, as one that moved past it does.
            let _ = ended.await;
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    // A wait on a clock a test moves ends only where the test moves the clock past its end, the clock then reads what it
    // was moved to, and the test finds what waits parked on it first. Fails where a wait ends early or late, where the
    // clock reads other than what it was moved to, or where `parked` returns before anything waits. Milliseconds.
    #[tokio::test]
    async fn a_wait_on_a_clock_a_test_moves_ends_only_where_it_is_moved_past_its_end() {
        let clock = Arc::new(ManualClock::new(Time(1_000)));
        let waiting = tokio::spawn({
            let clock = clock.clone();
            async move {
                clock.sleep(Duration::from_millis(300)).await;
                clock.now().expect("it reads")
            }
        });
        clock.parked().await;
        clock.advance(Duration::from_millis(299));
        for _ in 0..5 {
            tokio::task::yield_now().await;
        }
        assert!(!waiting.is_finished(), "it ended a millisecond early");
        clock.advance(Duration::from_millis(1));
        assert_eq!(waiting.await.expect("it ended"), Time(1_300));
        assert!(!clock.advance_to_next_wait(), "nothing waits");
    }

    // The clock moves on to the end of the wait that ends first, ending it and none later; a wait given up is no wait
    // to move to or to park on. Fails where it moves past the first end, ends a later wait, or counts a given-up wait.
    // Milliseconds.
    #[tokio::test]
    async fn a_clock_a_test_moves_goes_to_the_end_of_the_first_wait_and_ignores_one_given_up() {
        let clock = ManualClock::new(Time(0));
        let (mut late, early) = (
            clock.sleep(Duration::from_millis(500)),
            clock.sleep(Duration::from_millis(200)),
        );
        let given_up = clock.sleep(Duration::from_millis(50));
        drop(given_up);
        assert!(clock.advance_to_next_wait());
        assert_eq!(clock.now(), Ok(Time(200)), "not to the wait that was given up");
        early.await;
        assert!(
            futures_ready(&mut late).is_none(),
            "the wait that ends at 500 ended at 200"
        );
        assert!(clock.advance_to_next_wait());
        assert_eq!(clock.now(), Ok(Time(500)));
        late.await;
        assert!(!clock.advance_to_next_wait());
    }

    /// The output of the future if it is ready now, else none.
    fn futures_ready(wait: &mut Pin<Box<dyn Future<Output = ()> + Send>>) -> Option<()> {
        let waker = std::task::Waker::noop();
        match wait.as_mut().poll(&mut std::task::Context::from_waker(waker)) {
            std::task::Poll::Ready(()) => Some(()),
            std::task::Poll::Pending => None,
        }
    }
}
