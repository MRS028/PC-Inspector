use inspect_core::database::Database;
use inspect_core::hardware::{self, Monitor};
use inspect_core::model::{InspectionDocument, InspectionInput, Inventory, LiveSample};
use inspect_core::{CoreError, Result, diagnostics, document};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

#[derive(Clone)]
pub struct AppState(Arc<Inner>);

struct Inner {
    db: Mutex<Database>,
    data_dir: PathBuf,
    inventory: Mutex<Option<Inventory>>,
    monitor: Mutex<Monitor>,
    benchmark: Mutex<Option<Arc<AtomicBool>>>,
}

/// Held while a benchmark runs. Dropping it, also after an error, allows the next one.
pub struct BenchmarkTicket {
    pub cancel: Arc<AtomicBool>,
    state: AppState,
}

impl Drop for BenchmarkTicket {
    fn drop(&mut self) {
        *lock(&self.state.0.benchmark) = None;
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl AppState {
    pub fn new(db: Database, data_dir: PathBuf) -> Self {
        Self(Arc::new(Inner {
            db: Mutex::new(db),
            data_dir,
            inventory: Mutex::default(),
            monitor: Mutex::default(),
            benchmark: Mutex::default(),
        }))
    }
    pub fn db(&self) -> MutexGuard<'_, Database> {
        lock(&self.0.db)
    }
    pub fn data_dir(&self) -> &PathBuf {
        &self.0.data_dir
    }
    pub fn sample(&self) -> LiveSample {
        let allowed = self.cpu_temperature_allowed();
        lock(&self.0.monitor).sample(allowed)
    }
    /// Off when the settings cannot be read, because the user's permission is then unknown.
    fn cpu_temperature_allowed(&self) -> bool {
        self.db().settings().is_ok_and(|s| s.cpu_temperature)
    }
    /// The current state of this computer together with what the user entered.
    pub fn document(&self, input: InspectionInput) -> Result<InspectionDocument> {
        let inventory = self.inventory(false);
        let diagnostics = diagnostics::evaluate(&inventory, Some(&self.warm_sample()));
        let benchmarks = self.db().benchmarks()?;
        document::build(inventory, diagnostics, benchmarks, input)
    }
    /// `None` when a benchmark is already running.
    pub fn start_benchmark(&self) -> Option<BenchmarkTicket> {
        let mut running = lock(&self.0.benchmark);
        if running.is_some() {
            return None;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        *running = Some(cancel.clone());
        Some(BenchmarkTicket { cancel, state: self.clone() })
    }
    pub fn cancel_benchmark(&self) {
        if let Some(cancel) = &*lock(&self.0.benchmark) {
            cancel.store(true, Ordering::Relaxed);
        }
    }
    /// A sample that includes rates. The first sample after a start has nothing to compare with.
    pub fn warm_sample(&self) -> LiveSample {
        let allowed = self.cpu_temperature_allowed();
        let mut monitor = lock(&self.0.monitor);
        let sample = monitor.sample(allowed);
        if sample.cpu_percent.get().is_some() {
            return sample;
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
        monitor.sample(allowed)
    }
    /// The lock is held during collection, so concurrent callers wait for one result instead of collecting twice.
    pub fn inventory(&self, refresh: bool) -> Inventory {
        let mut cache = lock(&self.0.inventory);
        match &*cache {
            Some(inventory) if !refresh => inventory.clone(),
            _ => {
                let started = std::time::Instant::now();
                let inventory = hardware::collect();
                tracing::info!(elapsed_ms = started.elapsed().as_millis() as u64, "hardware collected");
                cache.insert(inventory).clone()
            }
        }
    }
}

/// Runs blocking work off the UI thread and turns a panic into an error.
pub async fn blocking<T: Send + 'static>(work: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|error| {
            tracing::error!(%error, "background task failed");
            CoreError::Internal("An internal task failed. Details are in the log file.".into())
        })?
        .inspect_err(|error| tracing::warn!(code = error.code(), "command failed"))
}
