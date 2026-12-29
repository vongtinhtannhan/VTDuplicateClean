//! Processor and memory load of the whole PC, for the scan screens.

use std::time::{Duration, Instant};

const EVERY: Duration = Duration::from_secs(1);

#[derive(Default)]
pub struct SysMon {
    system: sysinfo::System,
    at: Option<Instant>,
    samples: u32,
    /// Percent. `None` until there are two samples to compare.
    pub cpu: Option<f32>,
    pub used: u64,
    pub total: u64,
}

impl SysMon {
    /// Cheap to call every frame: Windows is asked at most once a second.
    pub fn sample(&mut self) {
        if self.at.is_some_and(|t| t.elapsed() < EVERY) {
            return;
        }
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        self.at = Some(Instant::now());
        self.samples = self.samples.saturating_add(1);
        self.cpu = (self.samples > 1).then(|| self.system.global_cpu_usage().clamp(0.0, 100.0));
        self.used = self.system.used_memory();
        self.total = self.system.total_memory();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_at_once_and_processor_from_the_second_sample() {
        let mut mon = SysMon::default();
        mon.sample();
        assert!(mon.total > 0 && mon.used <= mon.total);
        assert_eq!(mon.cpu, None);
        std::thread::sleep(EVERY + Duration::from_millis(100));
        mon.sample();
        assert!(mon.cpu.is_some_and(|c| (0.0..=100.0).contains(&c)));
    }
}
