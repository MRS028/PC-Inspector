use crate::state::{AppState, blocking};
use inspect_core::model::{InspectionDocument, InspectionInput, InspectionSummary, UpgradeAdvice};
use inspect_core::report::{self, ReportFormat};
use inspect_core::settings::PrivacyOptions;
use inspect_core::{CoreError, Result, upgrade};
use std::path::PathBuf;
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

/// Writes a report. `privacy` is what the user confirmed for this file.
#[tauri::command]
pub async fn export_report(
    state: State<'_, AppState>,
    id: String,
    format: ReportFormat,
    privacy: PrivacyOptions,
    path: PathBuf,
) -> Result<()> {
    let state = state.inner().clone();
    blocking(move || {
        let (document, settings) = {
            let db = state.db();
            (db.inspection(&id)?, db.settings()?)
        };
        std::fs::write(path, report::export(document, format, &privacy, &settings.report)?)?;
        Ok(())
    })
    .await
}

/// The report as HTML for viewing inside the program, with the default privacy options.
#[tauri::command]
pub async fn preview_report(state: State<'_, AppState>, id: String) -> Result<String> {
    let state = state.inner().clone();
    blocking(move || {
        let (document, settings) = {
            let db = state.db();
            (db.inspection(&id)?, db.settings()?)
        };
        let html = report::export(document, ReportFormat::Html, &settings.privacy, &settings.report)?;
        String::from_utf8(html).map_err(|_| CoreError::Internal("The report is not valid text.".into()))
    })
    .await
}

/// Checks a report from another computer and adds it to the saved inspections.
#[tauri::command]
pub async fn import_report(state: State<'_, AppState>, path: PathBuf) -> Result<String> {
    let state = state.inner().clone();
    blocking(move || {
        use std::io::Read;
        // One byte more than allowed is enough to recognise a file that is too large.
        let mut bytes = Vec::new();
        std::fs::File::open(path)?.take(report::MAX_IMPORT_BYTES + 1).read_to_end(&mut bytes)?;
        let document = report::import(&bytes)?;
        state.db().save_inspection(&document, true)?;
        Ok(document.id)
    })
    .await
}
