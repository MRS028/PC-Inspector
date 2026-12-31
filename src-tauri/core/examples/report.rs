//! Writes all report formats for a saved inspection document:
//! `cargo run -p inspect-core --example report -- document.json <folder>`.

use inspect_core::report::{ReportDetail, ReportFormat, export, import};
use inspect_core::settings::{Language, PrivacyOptions, ReportPreferences};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let document = import(&std::fs::read(args.next().ok_or("document missing")?)?)?;
    let folder = std::path::PathBuf::from(args.next().ok_or("folder missing")?);
    for (format, name) in [(ReportFormat::Pdf, "pdf"), (ReportFormat::Html, "html"), (ReportFormat::Json, "json")] {
        let (privacy, preferences) = (PrivacyOptions::default(), ReportPreferences::default());
        let file = export(document.clone(), format, &privacy, &preferences, ReportDetail::Full, Language::En)?;
        std::fs::write(folder.join(format!("report.{name}")), file)?;
    }
    Ok(())
}
