use crate::state::{AppState, blocking};
use inspect_core::Result;
use inspect_core::settings::Settings;
use serde::Serialize;
use std::path::PathBuf;
use tauri::State;

const DRAFT_KEY: &str = "draft";

#[derive(Serialize)]
pub struct AppInfo {
    version: &'static str,
    data_dir: PathBuf,
    platform_supported: bool,
}

#[tauri::command]
pub fn app_info(state: State<'_, AppState>) -> AppInfo {
    AppInfo {
        version: inspect_core::APP_VERSION,
        data_dir: state.data_dir().clone(),
        platform_supported: cfg!(windows),
    }
}

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> Result<Settings> {
    let state = state.inner().clone();
    blocking(move || state.db().settings()).await
}

#[tauri::command]
pub async fn save_settings(state: State<'_, AppState>, settings: Settings) -> Result<Settings> {
    let state = state.inner().clone();
    blocking(move || state.db().save_settings(settings)).await
}

/// The inspection in progress. Its shape belongs to the UI until it is saved as a document.
#[tauri::command]
pub async fn get_draft(state: State<'_, AppState>) -> Result<Option<serde_json::Value>> {
    let state = state.inner().clone();
    blocking(move || state.db().get(DRAFT_KEY)).await
}

#[tauri::command]
pub async fn save_draft(state: State<'_, AppState>, draft: serde_json::Value) -> Result<()> {
    let state = state.inner().clone();
    blocking(move || state.db().put(DRAFT_KEY, &draft)).await
}

#[tauri::command]
pub async fn backup_database(state: State<'_, AppState>, path: PathBuf) -> Result<()> {
    let state = state.inner().clone();
    blocking(move || state.db().backup_to(&path)).await
}

#[tauri::command]
pub async fn restore_database(state: State<'_, AppState>, path: PathBuf) -> Result<()> {
    let state = state.inner().clone();
    blocking(move || state.db().restore_from(&path)).await
}
