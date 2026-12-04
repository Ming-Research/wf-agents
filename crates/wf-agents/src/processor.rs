//! The processor time the engine's own process has used, which the engine's sampling of its load reads
//! ([`service::sampling::Cpu`]).

use rustix::time::{ClockId, clock_gettime};
use service::sampling::Cpu;

/// The processor time of this process, by the system's clock of it: the time all its threads spent running, in user
/// mode and in the kernel. The programs the engine runs are processes of their own and are not in it.
pub struct ProcessCpu;

impl Cpu for ProcessCpu {
    fn used_ms(&mut self) -> Result<u64, String> {
        let used = clock_gettime(ClockId::ProcessCPUTime);
        let seconds =
            u64::try_from(used.tv_sec).map_err(|_| format!("the processor time {used:?} is before it began"))?;
        let nanos =
            u64::try_from(used.tv_nsec).map_err(|_| format!("the processor time {used:?} is before it began"))?;
        Ok(seconds.saturating_mul(1000).saturating_add(nanos / 1_000_000))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The reading grows as the process computes, and counts no time that it spent waiting: a loop of work moves it by
    // about what the work took, and a sleep moves it by almost nothing. Tens of milliseconds.
    #[test]
    fn the_reading_grows_with_work_and_not_with_waiting() {
        let mut cpu = ProcessCpu;
        let before = cpu.used_ms().expect("the processor time is read");
        std::thread::sleep(std::time::Duration::from_millis(60));
        let slept = cpu.used_ms().expect("the processor time is read");
        assert!(
            slept - before < 30,
            "a sleep of 60 ms used {} ms of processor",
            slept - before
        );
        let started = std::time::Instant::now();
        let mut sum = 0_u64;
        while started.elapsed() < std::time::Duration::from_millis(60) {
            sum = std::hint::black_box(sum.wrapping_add(1));
        }
        let worked = cpu.used_ms().expect("the processor time is read");
        assert!(
            worked - slept >= 40,
            "60 ms of work used {} ms of processor",
            worked - slept
        );
    }
}
