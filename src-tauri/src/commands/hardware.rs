use crate::state::{AppState, blocking};
use inspect_core::Result;
use inspect_core::hardware::actions;
use inspect_core::model::{DiagnosticResult, Inventory, LiveSample};
use inspect_core::settings::Language;
use inspect_core::{diagnostics, locale};
use std::path::PathBuf;
use tauri::{AppHandle, State};

/// Collected once per launch; `refresh` forces a new collection. The reasons for missing values are in `language`.
#[tauri::command]
pub async fn get_inventory(state: State<'_, AppState>, refresh: bool, language: Language) -> Result<Inventory> {
    let state = state.inner().clone();
    blocking(move || Ok(locale::inventory(language, state.inventory(refresh)))).await
}

#[tauri::command]
pub async fn live_sample(state: State<'_, AppState>) -> Result<LiveSample> {
    let state = state.inner().clone();
    blocking(move || Ok(state.monitor().sample())).await
}

/// Diagnostics for the cached inventory and a fresh live sample.
#[tauri::command]
pub async fn run_diagnostics(state: State<'_, AppState>, language: Language) -> Result<Vec<DiagnosticResult>> {
    let state = state.inner().clone();
    blocking(move || {
        let results = diagnostics::evaluate(&state.inventory(false), Some(&state.warm_sample()));
        Ok(locale::diagnostics(language, results))
    })
    .await
}

#[tauri::command]
pub async fn restart_elevated(app: AppHandle) -> Result<()> {
    // Released first, or the new process would hand over to this one and exit.
    tauri_plugin_single_instance::destroy(&app);
    blocking(actions::restart_elevated).await?;
    app.exit(0);
    Ok(())
}

#[tauri::command]
pub async fn open_memory_diagnostic() -> Result<()> {
    blocking(actions::memory_diagnostic).await
}

#[tauri::command]
pub async fn create_battery_report(path: PathBuf) -> Result<()> {
    blocking(move || actions::battery_report(&path)).await
}
