//! The engine's measure of its own load: once for each stretch, what the process used of the processor and what the
//! pages asked of each route are gathered and said to the loop, which adds how long it was busy and keeps the sample with
//! the time it reads from its clock ([`Message::Sampled`]). The processor is read through an interface ([`Cpu`]), so that
//! the stretches and what they say are tried with a processor that says what a test gives it.

use std::time::Duration;

use tokio::time::{Instant, MissedTickBehavior};

use crate::Handle;

/// How long a stretch is: the engine is sampled once for each minute.
pub const EVERY: Duration = Duration::from_secs(60);

/// The processor time the engine's own process has used: the programs it runs are not counted.
pub trait Cpu: Send {
    /// How many milliseconds of processor the process has used since it began, or why that cannot be read.
    fn used_ms(&mut self) -> Result<u64, String>;
}

/// What is said to the loop of one stretch: the loop adds how long it was busy and when the stretch ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stretch {
    /// How long the stretch was by a clock that does not jump.
    pub span_ms: u64,
    /// The processor time the process used in it.
    pub cpu_ms: u64,
    /// What each route that was asked of in it had asked of it.
    pub routes: Vec<store::RouteSample>,
}

/// Says a stretch to the loop every `every`, taking what the pages asked of each route from `routes` as it does, which
/// gives what was asked since it was last taken and starts over. The first stretch begins as this does. A stretch whose
/// processor cannot be read is not said: the routes are not taken, and the next stretch covers it, so that nothing is
/// said as zero that is not known. It ends where the loop has.
pub async fn run(
    handle: Handle,
    mut cpu: Box<dyn Cpu>,
    mut routes: Box<dyn FnMut() -> Vec<store::RouteSample> + Send>,
    every: Duration,
) {
    let mut began = Instant::now();
    let mut used = match cpu.used_ms() {
        Ok(used) => used,
        Err(why) => {
            engine_log::say!("The processor the engine uses cannot be read, so its load is not sampled: {why}");
            return;
        }
    };
    let mut ticks = tokio::time::interval_at(began + every, every);
    ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        ticks.tick().await;
        let now = Instant::now();
        let total = match cpu.used_ms() {
            Ok(total) => total,
            Err(why) => {
                engine_log::say!(
                    "The processor the engine uses cannot be read, so a stretch of its load is not sampled: {why}"
                );
                continue;
            }
        };
        // default: a stretch of no time is no stretch, and it is one millisecond for the table, which holds none.
        let span_ms = u64::try_from((now - began).as_millis()).unwrap_or(u64::MAX).max(1);
        let stretch = Stretch {
            span_ms,
            cpu_ms: total.saturating_sub(used),
            routes: routes(),
        };
        (began, used) = (now, total);
        if !handle.sampled(stretch) {
            return;
        }
    }
}
