//! Reports. PDF and HTML are drawn from the same `View`, so they always say the same.

mod html;
mod pdf;
mod transfer;
mod view;

use crate::error::Result;
use crate::model::*;
use crate::settings::{Language, PrivacyOptions, ReportPreferences};
use serde::{Deserialize, Serialize};
#[cfg(test)]
use ts_rs::TS;

pub use transfer::{MAX_IMPORT_BYTES, import};

const REMOVED: &str = "Removed for privacy.";

kinds! {
    pub enum ReportFormat { Pdf, Html, Json }
}

kinds! {
    /// `Summary` is one page for people who only want the result.
    pub enum ReportDetail { Summary, Full }
}

/// The finished file. Identifiers are removed first, for every format. JSON is for programs: always complete and
/// in English.
pub fn export(
    document: InspectionDocument,
    format: ReportFormat,
    privacy: &PrivacyOptions,
    preferences: &ReportPreferences,
    detail: ReportDetail,
    language: Language,
) -> Result<Vec<u8>> {
    let document = redact(document, privacy);
    let view = |document| view::build(document, preferences, detail, language);
    match format {
        ReportFormat::Json => transfer::export(&document),
        ReportFormat::Html => Ok(html::render(&view(document)).into_bytes()),
        ReportFormat::Pdf => pdf::render(&view(document)),
    }
}

/// Removes identifiers. A removed value keeps its place and says that it was removed.
pub fn redact(mut doc: InspectionDocument, privacy: &PrivacyOptions) -> InspectionDocument {
    fn clear<T>(reading: &mut Reading<T>) {
        if reading.get().is_some() {
            *reading = Reading::missing(REMOVED);
        }
    }
    fn inner<T>(reading: &mut Reading<T>) -> Option<&mut T> {
        match reading {
            Reading::Available { value, .. } => Some(value),
            _ => None,
        }
    }
    let mut removed = doc.redacted.clone();
    let mut note = |name: &str| {
        if !removed.iter().any(|r| r == name) {
            removed.push(name.into());
        }
    };
    let inv = &mut doc.inventory;
    if !privacy.include_serials {
        note("serial numbers");
        if let Some(s) = inner(&mut inv.system) {
            clear(&mut s.serial);
        }
        if let Some(b) = inner(&mut inv.board) {
            clear(&mut b.serial);
        }
        for m in inner(&mut inv.memory).and_then(|m| inner(&mut m.modules)).into_iter().flatten() {
            clear(&mut m.serial);
        }
        for d in inner(&mut inv.storage).into_iter().flat_map(|s| &mut s.drives) {
            clear(&mut d.serial);
        }
        for d in inner(&mut inv.displays).into_iter().flatten() {
            clear(&mut d.serial);
        }
        for b in inner(&mut inv.batteries).into_iter().flatten() {
            clear(&mut b.serial);
        }
    }
    if !privacy.include_hostname {
        note("computer name and drive labels");
        if let Some(s) = inner(&mut inv.system) {
            clear(&mut s.hostname);
        }
        // Labels are typed by people and often contain names.
        for v in inner(&mut inv.storage).into_iter().flat_map(|s| &mut s.volumes) {
            clear(&mut v.label);
        }
    }
    for n in inner(&mut inv.network).into_iter().flatten() {
        if !privacy.include_mac {
            clear(&mut n.mac);
        }
        if !privacy.include_ip {
            clear(&mut n.ipv4);
            clear(&mut n.ipv6);
        }
    }
    if !privacy.include_mac {
        note("MAC addresses");
    }
    if !privacy.include_ip {
        note("IP addresses");
    }
    doc.redacted = removed;
    doc
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{diagnostics, document, fixtures};

    pub fn sample(inventory: Inventory) -> InspectionDocument {
        let results = diagnostics::evaluate(&inventory, None);
        let input = InspectionInput {
            label: "Shop <laptop> & #1".into(),
            notes: "<script>alert(1)</script> #eval(\"1\") বাংলা নোট: ডান পাশে আঁচড় আছে।".into(),
            deal: Some(Deal {
                condition: Condition::Used,
                usage: Usage::Office,
                price: Some(52_000.0),
                reference_price: Some(50_000.0),
                currency: "BDT".into(),
                warranty_months: Some(3),
                claims: Claims::default(),
            }),
            physical: vec![PhysicalCheck {
                id: "hinges".into(),
                status: PhysicalStatus::Concern,
                basis: CheckBasis::UserConfirmed,
                note: "Loose".into(),
                at: crate::now(),
            }],
        };
        let mut doc = document::build(inventory, results, vec![], input).unwrap();
        doc.benchmarks.push(BenchmarkRun {
            id: "b".into(),
            at: crate::now(),
            suite_version: 1,
            kind: BenchmarkKind::Memory,
            config: "256 MiB, up to 8 threads, 5 s per test".into(),
            metrics: vec![Metric {
                id: "memory_read".into(),
                label: "Read".into(),
                value: 40210.4,
                unit: "MB/s".into(),
                higher_is_better: true,
            }],
            elapsed_ms: 20_000,
            temperature_start_c: Some(41.0),
            temperature_end_c: None,
            cpu_model: None,
        });
        doc
    }

    /// Every identifier in the fixtures.
    const SECRETS: [&str; 9] =
        ["SERIAL", "TEST-LAPTOP", "TEST-DESKTOP", "192.168.", "10.0.", "fe80:", "AA:BB", "02:00", "2001:"];

    #[test]
    fn identifiers_are_removed_from_every_format_by_default() {
        for inventory in [fixtures::laptop(), fixtures::desktop()] {
            let doc = sample(inventory);
            let raw = serde_json::to_string(&doc).unwrap();
            assert!(raw.contains("SERIAL") && raw.contains("TEST-"), "the fixture must contain identifiers");
            let preferences = ReportPreferences::default();
            for format in [ReportFormat::Json, ReportFormat::Html] {
                let file = export(
                    doc.clone(),
                    format,
                    &PrivacyOptions::default(),
                    &preferences,
                    ReportDetail::Full,
                    Language::En,
                )
                .unwrap();
                let text = String::from_utf8(file).unwrap();
                for secret in SECRETS {
                    assert!(!text.contains(secret), "{secret} is in the {format:?} report");
                }
            }
        }
    }

    #[test]
    fn identifiers_stay_when_chosen() {
        let privacy =
            PrivacyOptions { include_serials: true, include_mac: true, include_ip: true, include_hostname: true };
        let doc = sample(fixtures::laptop());
        let kept = redact(doc.clone(), &privacy);
        assert_eq!(kept, doc);
        let only_host = redact(doc, &PrivacyOptions { include_hostname: true, ..Default::default() });
        assert!(only_host.inventory.system.get().unwrap().hostname.get().is_some());
        assert!(only_host.inventory.system.get().unwrap().serial.get().is_none());
        assert_eq!(only_host.redacted, ["serial numbers", "MAC addresses", "IP addresses"]);
    }
}
