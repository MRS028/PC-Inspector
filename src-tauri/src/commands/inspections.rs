use crate::state::{AppState, blocking};
use inspect_core::model::{InspectionDocument, InspectionInput, InspectionSummary, UpgradeAdvice};
use inspect_core::{Result, upgrade};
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

/// This computer as a document, without saving it. Contains the assessment.
#[tauri::command]
pub async fn current_document(state: State<'_, AppState>, input: InspectionInput) -> Result<InspectionDocument> {
    let state = state.inner().clone();
    blocking(move || state.document(input)).await
}

#[tauri::command]
pub async fn save_inspection(state: State<'_, AppState>, input: InspectionInput) -> Result<String> {
    let state = state.inner().clone();
    blocking(move || {
        let document = state.document(input)?;
        state.db().save_inspection(&document, false)?;
        Ok(document.id)
    })
    .await
}

#[tauri::command]
pub async fn upgrade_advice(state: State<'_, AppState>) -> Result<Vec<UpgradeAdvice>> {
    let state = state.inner().clone();
    blocking(move || Ok(upgrade::advise(&state.inventory(false)))).await
}
