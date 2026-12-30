use crate::state::{AppState, blocking};
use inspect_core::benchmark::{self, BenchmarkConfig, BenchmarkProgress};
use inspect_core::model::{BenchmarkKind, BenchmarkRun, LiveSample};
use inspect_core::{CoreError, Result};
use tauri::State;
use tauri::ipc::Channel;

#[tauri::command]
pub fn benchmark_defaults() -> BenchmarkConfig {
    BenchmarkConfig::default()
}

/// Runs one benchmark and stores the result. Only one can run at a time, or they would distort each other.
#[tauri::command]
pub async fn run_benchmark(
    state: State<'_, AppState>,
    kind: BenchmarkKind,
    config: BenchmarkConfig,
    on_progress: Channel<BenchmarkProgress>,
) -> Result<BenchmarkRun> {
    let state = state.inner().clone();
    blocking(move || {
        let ticket =
            state.start_benchmark().ok_or_else(|| CoreError::InvalidInput("A benchmark is already running.".into()))?;
        let cpu_model = state.inventory(false).cpu.get().and_then(|cpu| cpu.model.get().cloned());
        let start = hottest(&state.monitor().sample());
        let mut run = benchmark::run(kind, &config, &ticket.cancel, &|progress| {
            // The window may have been closed; the benchmark still ends by itself.
            let _ = on_progress.send(progress);
        })?;
        run.temperature_start_c = start;
        run.temperature_end_c = hottest(&state.monitor().sample());
        run.cpu_model = cpu_model;
        state.db().save_benchmark(&run)?;
        Ok(run)
    })
    .await
}

fn hottest(sample: &LiveSample) -> Option<f64> {
    sample.thermal_zones.get()?.iter().map(|zone| zone.celsius).reduce(f64::max)
}

#[tauri::command]
pub fn cancel_benchmark(state: State<'_, AppState>) {
    state.cancel_benchmark();
}

#[tauri::command]
pub async fn list_benchmarks(state: State<'_, AppState>) -> Result<Vec<BenchmarkRun>> {
    let state = state.inner().clone();
    blocking(move || state.db().benchmarks()).await
}

#[tauri::command]
pub async fn clear_benchmarks(state: State<'_, AppState>) -> Result<usize> {
    let state = state.inner().clone();
    blocking(move || state.db().clear_benchmarks()).await
}
