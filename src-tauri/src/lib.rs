//! Tauri shell: window, state, logging and IPC commands. All logic lives in `inspect-core`.

mod commands;
mod logging;
mod state;

use inspect_core::database::Database;
use state::AppState;
use tauri::Manager;

pub fn run() {
    let result = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data_dir = app.path().app_local_data_dir()?;
            logging::init(&data_dir.join("logs"));
            tracing::info!(version = inspect_core::APP_VERSION, "starting");
            let db = Database::open(&data_dir.join("pc-inspect.db"))?;
            inspect_core::update::finish(std::env::current_exe()?);
            app.manage(AppState::new(db, data_dir));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app::app_info,
            commands::app::get_settings,
            commands::app::save_settings,
            commands::app::get_draft,
            commands::app::save_draft,
            commands::app::backup_database,
            commands::app::restore_database,
            commands::hardware::get_inventory,
            commands::hardware::live_sample,
            commands::hardware::run_diagnostics,
            commands::hardware::restart_elevated,
            commands::hardware::open_memory_diagnostic,
            commands::hardware::create_battery_report,
            commands::benchmarks::benchmark_defaults,
            commands::benchmarks::run_benchmark,
            commands::benchmarks::cancel_benchmark,
            commands::benchmarks::list_benchmarks,
            commands::benchmarks::clear_benchmarks,
            commands::inspections::list_inspections,
            commands::inspections::get_inspection,
            commands::inspections::delete_inspection,
            commands::inspections::current_document,
            commands::inspections::save_inspection,
            commands::inspections::upgrade_advice,
            commands::inspections::export_report,
            commands::inspections::preview_report,
            commands::inspections::import_report,
            commands::updates::check_update,
            commands::updates::install_update,
            commands::updates::cancel_update,
        ])
        .run(tauri::generate_context!());
    if let Err(error) = result {
        tracing::error!(%error, "application failed to start");
        eprintln!("PC Inspect could not start: {error}");
        std::process::exit(1);
    }
}
