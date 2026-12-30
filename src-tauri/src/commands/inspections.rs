use crate::state::{AppState, blocking};
use inspect_core::Result;
use inspect_core::model::{InspectionDocument, InspectionSummary};
use tauri::State;

#[tauri::command]
pub async fn list_inspections(state: State<'_, AppState>) -> Result<Vec<InspectionSummary>> {
    let state = state.inner().clone();
    blocking(move || state.db().inspections()).await
}

#[tauri::command]
pub async fn get_inspection(state: State<'_, AppState>, id: String) -> Result<InspectionDocument> {
    let state = state.inner().clone();
    blocking(move || state.db().inspection(&id)).await
}

#[tauri::command]
pub async fn delete_inspection(state: State<'_, AppState>, id: String) -> Result<()> {
    let state = state.inner().clone();
    blocking(move || state.db().delete_inspection(&id)).await
}
