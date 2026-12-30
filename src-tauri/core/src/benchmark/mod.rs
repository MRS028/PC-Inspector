//! Local benchmarks with fixed limits. The method is documented in docs/BENCHMARK_METHODOLOGY.md.
//!
//! Change `SUITE_VERSION` whenever a workload changes: results of different versions are never compared.

mod cpu;
mod memory;
mod storage;

use crate::error::{CoreError, Result};
use crate::model::{BenchmarkKind, BenchmarkRun, Metric, kinds, model};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
#[cfg(test)]
use ts_rs::TS;

pub const SUITE_VERSION: u32 = 1;
pub const GIB: u64 = 1 << 30;
pub const MIB: u64 = 1 << 20;

kinds! {
    pub enum BenchmarkStep {
        CpuSingle, CpuMulti, MemoryWrite, MemoryRead, MemoryCopy, MemoryLatency,
        StorageWrite, StorageRead, StorageRandomWrite, StorageRandomRead,
    }
}

model! {
    #[serde(default)]
    pub struct BenchmarkConfig {
        /// Length of each measurement.
        pub seconds: u32,
        /// Threads of the multi-thread test; 0 uses every logical processor.
        pub threads: u32,
        pub memory_mib: u32,
        pub storage_mib: u32,
        /// Folder for the temporary test file; the user's temporary folder when absent.
        pub storage_dir: Option<PathBuf>,
    }

    pub struct BenchmarkProgress {
        pub step: BenchmarkStep,
        /// 0 to 1 over all steps of this benchmark.
        pub fraction: f64,
        pub elapsed_ms: u64,
    }
}

impl Default for BenchmarkConfig {
    fn default() -> Self {
        Self { seconds: 5, threads: 0, memory_mib: 256, storage_mib: 1024, storage_dir: None }
    }
}

impl BenchmarkConfig {
    /// Out-of-range input is an error instead of being adjusted, so a result always matches what was asked for.
    fn check(&self) -> Result<()> {
        let invalid = |what: &str| Err(CoreError::InvalidInput(what.into()));
        if !(1..=60).contains(&self.seconds) {
            return invalid("The test length must be 1 to 60 seconds.");
        }
        if self.threads as usize > logical_processors() {
            return invalid("There are fewer logical processors than the number of threads entered.");
        }
        if !(64..=4096).contains(&self.memory_mib) {
            return invalid("The memory limit must be 64 to 4096 MiB.");
        }
        if !(64..=16384).contains(&self.storage_mib) {
            return invalid("The test file must be 64 to 16384 MiB.");
        }
        Ok(())
    }
    fn threads(&self) -> usize {
        if self.threads == 0 { logical_processors() } else { self.threads as usize }
    }
    fn length(&self) -> Duration {
        Duration::from_secs(self.seconds.into())
    }
}

fn logical_processors() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get())
}

/// Cancellation and progress of one run.
pub struct Context<'a> {
    cancel: &'a AtomicBool,
    report: &'a (dyn Fn(BenchmarkProgress) + Sync),
    started: Instant,
    steps: usize,
    finished: usize,
}

impl Context<'_> {
    fn check(&self) -> Result<()> {
        if self.cancel.load(Ordering::Relaxed) { Err(CoreError::Cancelled) } else { Ok(()) }
    }
    fn progress(&self, step: BenchmarkStep, part: f64) {
        (self.report)(BenchmarkProgress {
            step,
            fraction: (self.finished as f64 + part.clamp(0.0, 1.0)) / self.steps as f64,
            elapsed_ms: self.started.elapsed().as_millis() as u64,
        });
    }
    /// Calls `work` until `length` has passed and returns the amount of work per second.
    fn measure(&self, step: BenchmarkStep, length: Duration, mut work: impl FnMut() -> Result<f64>) -> Result<f64> {
        let start = Instant::now();
        let mut reported = start;
        let mut amount = 0.0;
        self.progress(step, 0.0);
        loop {
            self.check()?;
            amount += work()?;
            let elapsed = start.elapsed();
            if elapsed >= length {
                return Ok(amount / elapsed.as_secs_f64());
            }
            if reported.elapsed() >= Duration::from_millis(150) {
                reported = Instant::now();
                self.progress(step, elapsed.as_secs_f64() / length.as_secs_f64());
            }
        }
    }
}

fn metric(id: &str, label: &str, value: f64, unit: &str, higher_is_better: bool) -> Metric {
    Metric { id: id.into(), label: label.into(), value, unit: unit.into(), higher_is_better }
}

/// Runs one benchmark. The caller adds temperatures and the processor name, which come from the collectors.
pub fn run(
    kind: BenchmarkKind,
    config: &BenchmarkConfig,
    cancel: &AtomicBool,
    report: &(dyn Fn(BenchmarkProgress) + Sync),
) -> Result<BenchmarkRun> {
    config.check()?;
    let steps = match kind {
        BenchmarkKind::CpuSingle | BenchmarkKind::CpuMulti => 1,
        BenchmarkKind::Memory => 4,
        BenchmarkKind::StorageSequential => 2,
        // Preparing the file is a step of its own.
        BenchmarkKind::StorageRandom => 3,
    };
    let mut context = Context { cancel, report, started: Instant::now(), steps, finished: 0 };
    let (config, metrics) = match kind {
        BenchmarkKind::CpuSingle => cpu::run(&context, BenchmarkStep::CpuSingle, 1, config.length())?,
        BenchmarkKind::CpuMulti => cpu::run(&context, BenchmarkStep::CpuMulti, config.threads(), config.length())?,
        BenchmarkKind::Memory => memory::run(&mut context, config)?,
        BenchmarkKind::StorageSequential => storage::sequential(&mut context, config)?,
        BenchmarkKind::StorageRandom => storage::random(&mut context, config)?,
    };
    Ok(BenchmarkRun {
        id: uuid::Uuid::new_v4().to_string(),
        at: crate::now(),
        suite_version: SUITE_VERSION,
        kind,
        config,
        metrics,
        elapsed_ms: context.started.elapsed().as_millis() as u64,
        temperature_start_c: None,
        temperature_end_c: None,
        cpu_model: None,
    })
}

/// Small, fast generator with a fixed seed: every run gets the same work.
struct Xorshift(u64);

impl Xorshift {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    fn quick(dir: Option<PathBuf>) -> BenchmarkConfig {
        BenchmarkConfig { seconds: 1, threads: 0, memory_mib: 64, storage_mib: 64, storage_dir: dir }
    }
    fn go(kind: BenchmarkKind, config: &BenchmarkConfig) -> Result<BenchmarkRun> {
        run(kind, config, &AtomicBool::new(false), &|_| {})
    }
    fn positive(run: &BenchmarkRun, ids: &[&str]) {
        for id in ids {
            let found = run.metrics.iter().find(|m| m.id == *id).unwrap_or_else(|| panic!("no metric {id}"));
            assert!(found.value.is_finite() && found.value > 0.0, "{id} = {}", found.value);
        }
    }

    #[test]
    fn processor_runs_report_progress() {
        let seen = Mutex::new(Vec::new());
        let report = |p: BenchmarkProgress| seen.lock().unwrap().push(p.fraction);
        let run = run(BenchmarkKind::CpuSingle, &quick(None), &AtomicBool::new(false), &report).unwrap();
        positive(&run, &["cpu_single"]);
        assert_eq!(run.suite_version, SUITE_VERSION);
        assert!(run.elapsed_ms >= 1000);
        let seen = seen.into_inner().unwrap();
        assert!(seen.len() > 2 && seen.is_sorted() && seen.iter().all(|f| (0.0..=1.0).contains(f)));
        positive(&go(BenchmarkKind::CpuMulti, &quick(None)).unwrap(), &["cpu_multi"]);
    }

    #[test]
    fn memory_run() {
        let run = go(BenchmarkKind::Memory, &quick(None)).unwrap();
        positive(&run, &["memory_write", "memory_read", "memory_copy", "memory_latency"]);
        assert!(!run.metrics.last().unwrap().higher_is_better);
    }

    #[test]
    fn storage_runs_leave_other_files_alone_and_clean_up() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("mine.txt"), "keep").unwrap();
        let config = quick(Some(dir.path().into()));
        let sequential = go(BenchmarkKind::StorageSequential, &config).unwrap();
        positive(&sequential, &["storage_write", "storage_read"]);
        let random = go(BenchmarkKind::StorageRandom, &config).unwrap();
        positive(&random, &["storage_random_write", "storage_random_read"]);
        // The folder can hold a user name and must not end up in a report.
        assert!(!random.config.contains(&*dir.path().file_name().unwrap().to_string_lossy()));
        let left: Vec<_> = std::fs::read_dir(dir.path()).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(left, ["mine.txt"]);
        assert_eq!(std::fs::read_to_string(dir.path().join("mine.txt")).unwrap(), "keep");
    }

    #[test]
    fn cancelling_stops_early_and_cleans_up() {
        let dir = tempfile::tempdir().unwrap();
        let config = BenchmarkConfig { seconds: 60, ..quick(Some(dir.path().into())) };
        for kind in [BenchmarkKind::CpuMulti, BenchmarkKind::Memory, BenchmarkKind::StorageRandom] {
            let cancel = AtomicBool::new(false);
            let start = Instant::now();
            let result = run(kind, &config, &cancel, &|_| cancel.store(true, Ordering::Relaxed));
            assert!(matches!(result, Err(CoreError::Cancelled)), "{kind:?}");
            assert!(start.elapsed() < Duration::from_secs(10));
        }
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn limits_are_enforced() {
        for config in [
            BenchmarkConfig { seconds: 0, ..quick(None) },
            BenchmarkConfig { seconds: 61, ..quick(None) },
            BenchmarkConfig { threads: 100_000, ..quick(None) },
            BenchmarkConfig { memory_mib: 1, ..quick(None) },
            BenchmarkConfig { storage_mib: 1_000_000, ..quick(None) },
        ] {
            assert!(matches!(go(BenchmarkKind::CpuSingle, &config), Err(CoreError::InvalidInput(_))));
        }
        let missing = quick(Some("/this/folder/does/not/exist".into()));
        assert!(go(BenchmarkKind::StorageSequential, &missing).is_err());
    }
}
