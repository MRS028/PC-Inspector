use crate::state::{AppState, blocking};
use inspect_core::update::{self, UpdateInfo};
use inspect_core::{CoreError, Result};
use tauri::ipc::Channel;
use tauri::{AppHandle, State};

/// Asks GitHub for a newer version. The answer is kept, so the window never names the file to download.
#[tauri::command]
pub async fn check_update(state: State<'_, AppState>) -> Result<Option<UpdateInfo>> {
    let state = state.inner().clone();
    blocking(move || {
        let release = update::check()?;
        let info = release.as_ref().map(|r| r.info.clone());
        state.set_release(release);
        Ok(info)
    })
    .await
}

/// Downloads, checks and installs the version found by `check_update`, then starts the program again.
#[tauri::command]
pub async fn install_update(app: AppHandle, state: State<'_, AppState>, on_progress: Channel<u8>) -> Result<()> {
    let state = state.inner().clone();
    blocking(move || {
        let (release, cancel) = state.start_update()?;
        let last = std::cell::Cell::new(None);
        let package = update::download(&release, &cancel, &|percent| {
            if last.replace(Some(percent)) != Some(percent) {
                let _ = on_progress.send(percent);
            }
        })?;
        update::install(&package, &std::env::current_exe().map_err(CoreError::Io)?)?;
        tracing::info!(version = release.info.version, "update installed, restarting");
        app.request_restart();
        Ok(())
    })
    .await
}

#[tauri::command]
pub fn cancel_update(state: State<'_, AppState>) {
    state.cancel_update();
}
