//! The store's log is checkpointed beside the engine's loop, every so often, on a thread that may block
//! ([`store::Checkpoints`]).

use std::time::Duration;

use tokio::time::MissedTickBehavior;

/// How long between two checkpoints of the store's log. A full run of the tests adds some 38 MiB to it, far under the
/// size at which the loop's own commit checkpoints it.
pub const EVERY: Duration = Duration::from_secs(10);

/// Checkpoints the store's log every `every`, and says in the engine's log where one fails.
pub async fn run(mut checkpoints: store::Checkpoints, every: Duration) {
    let mut ticks = tokio::time::interval(every);
    ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        ticks.tick().await;
        let ran = tokio::task::spawn_blocking(move || {
            let said = checkpoints.run();
            (checkpoints, said)
        })
        .await;
        checkpoints = match ran {
            Ok((checkpoints, said)) => {
                if let Err(fault) = said {
                    let words = crate::store_fault_words(&fault);
                    engine_log::say!("The store's log was not checkpointed: {words}.");
                }
                checkpoints
            }
            Err(why) => {
                engine_log::say!("The store's log is checkpointed no more: {why}");
                return;
            }
        };
    }
}
