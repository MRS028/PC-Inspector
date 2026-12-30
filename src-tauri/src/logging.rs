use std::path::Path;
use tracing_appender::rolling::{Builder, Rotation};
use tracing_subscriber::EnvFilter;

/// Structured JSON logs in daily files, seven of which are kept. Logging problems never stop the application.
pub fn init(dir: &Path) {
    let _ = std::fs::create_dir_all(dir);
    let appender = Builder::new()
        .rotation(Rotation::DAILY)
        .filename_prefix("pc-inspect")
        .filename_suffix("log")
        .max_log_files(7)
        .build(dir);
    let Ok(appender) = appender else {
        eprintln!("Logging is off: the log folder is not writable.");
        return;
    };
    let filter = EnvFilter::try_from_env("PC_INSPECT_LOG").unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt().json().with_env_filter(filter).with_writer(appender).try_init();
}
