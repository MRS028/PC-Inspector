use crate::state::{AppState, blocking};
use inspect_core::Result;
use inspect_core::model::{Inventory, LiveSample};
use tauri::State;

/// Collected once per launch; `refresh` forces a new collection.
#[tauri::command]
pub async fn get_inventory(state: State<'_, AppState>, refresh: bool) -> Result<Inventory> {
    let state = state.inner().clone();
    blocking(move || Ok(state.inventory(refresh))).await
}

#[tauri::command]
pub async fn live_sample(state: State<'_, AppState>) -> Result<LiveSample> {
    let state = state.inner().clone();
    blocking(move || Ok(state.monitor().sample())).await
}
