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

    // The reading counts the time the process computes and none that it spends waiting, which a clock of the wall would:
    // a sleep of 40 ms moves it by almost nothing, and work moves it on until it has grown by 10 ms, which a clock that
    // did not count the process's work would never do. The work ends by the reading, with the wall's seconds as its
    // bound, so that a busy machine only makes it longer.
    #[test]
    fn the_reading_grows_with_work_and_not_with_waiting() {
        let mut cpu = ProcessCpu;
        let before = cpu.used_ms().expect("the processor time is read");
        std::thread::sleep(std::time::Duration::from_millis(40));
        let slept = cpu.used_ms().expect("the processor time is read");
        assert!(
            slept - before < 20,
            "a sleep of 40 ms used {} ms of processor",
            slept - before
        );
        let started = std::time::Instant::now();
        let mut sum = 0_u64;
        let mut worked = slept;
        while worked - slept < 10 && started.elapsed() < std::time::Duration::from_secs(5) {
            sum = std::hint::black_box(sum.wrapping_add(1));
            worked = cpu.used_ms().expect("the processor time is read");
        }
        assert!(
            worked - slept >= 10,
            "{} ms of work used {} ms of processor",
            started.elapsed().as_millis(),
            worked - slept
        );
    }
}
