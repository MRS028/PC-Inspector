//! Hardware collection, diagnostics, assessment and reporting for PC Inspect.
//!
//! This crate knows nothing about Tauri or the user interface. Everything except `hardware` is
//! platform independent and is tested on any operating system.

pub mod assessment;
pub mod benchmark;
pub mod claims;
pub mod database;
pub mod diagnostics;
pub mod document;
pub mod error;
pub mod explain;
#[cfg(test)]
mod fixtures;
pub mod hardware;
pub mod locale;
pub mod model;
pub mod parse;
pub mod report;
pub mod results;
pub mod settings;
pub mod update;
pub mod upgrade;

pub use error::{CoreError, Result};

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Current local time as RFC 3339, the only timestamp format used in stored data.
pub fn now() -> String {
    chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false)
}
