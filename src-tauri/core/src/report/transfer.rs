//! JSON export and import. An imported file is untrusted: size, structure, version and values are checked first.

use crate::document::{FORMAT, SCHEMA_VERSION};
use crate::error::{CoreError, Result};
use crate::model::InspectionDocument;
use serde_json::Value;

pub const MAX_IMPORT_BYTES: u64 = 16 * 1024 * 1024;
const MAX_TEXT: usize = 20_000;
const MAX_ITEMS: usize = 5_000;

pub fn export(document: &InspectionDocument) -> Result<Vec<u8>> {
    Ok(serde_json::to_vec_pretty(document)?)
}

pub fn import(bytes: &[u8]) -> Result<InspectionDocument> {
    let refuse = |text: &str| Err(CoreError::Import(text.into()));
    if bytes.len() as u64 > MAX_IMPORT_BYTES {
        return refuse("The file is larger than 16 MiB, so it is not a PC Inspect report.");
    }
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    // serde_json limits the nesting depth itself.
    let Ok(value) = serde_json::from_slice::<Value>(bytes) else {
        return refuse("The file is not valid JSON.");
    };
    if value.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return refuse("The file is not a PC Inspect report.");
    }
    match value.get("schema_version").and_then(Value::as_u64) {
        Some(v) if v == u64::from(SCHEMA_VERSION) => {}
        Some(v) if v > u64::from(SCHEMA_VERSION) => {
            return refuse("The report was made by a newer version of PC Inspect. Update the program first.");
        }
        _ => return refuse("The version of the report is missing or not supported."),
    }
    check_size(&value)?;
    let mut document: InspectionDocument = serde_json::from_value(value)
        .map_err(|error| CoreError::Import(format!("The report is damaged or incomplete: {error}")))?;
    if chrono::DateTime::parse_from_rfc3339(&document.created_at).is_err() {
        return refuse("The report has no valid date.");
    }
    check_values(&document)?;
    // The file cannot choose an id, or it could replace a stored inspection.
    document.id = uuid::Uuid::new_v4().to_string();
    Ok(document)
}

fn check_size(value: &Value) -> Result<()> {
    match value {
        Value::String(s) if s.len() > MAX_TEXT => {
            Err(CoreError::Import("The report contains a text that is too long.".into()))
        }
        Value::Array(items) if items.len() > MAX_ITEMS => {
            Err(CoreError::Import("The report contains a list that is too long.".into()))
        }
        Value::Array(items) => items.iter().try_for_each(check_size),
        Value::Object(map) => map.values().try_for_each(check_size),
        _ => Ok(()),
    }
}

/// Values that would be impossible in a report made by PC Inspect.
fn check_values(doc: &InspectionDocument) -> Result<()> {
    let assessment = doc.assessment.iter().all(|a| {
        a.score.is_none_or(|s| s <= 100)
            && a.coverage_percent <= 100
            && a.areas.iter().all(|x| (0.0..=1.0).contains(&x.evidence) && x.score.is_none_or(|s| s <= 100))
    });
    let batteries = doc
        .inventory
        .batteries
        .get()
        .into_iter()
        .flatten()
        .all(|b| b.health_percent.val().is_none_or(|h| (0.0..=150.0).contains(&h)));
    let metrics = doc.benchmarks.iter().flat_map(|b| &b.metrics).all(|m| m.value >= 0.0);
    if assessment && batteries && metrics {
        Ok(())
    } else {
        Err(CoreError::Import("The report contains impossible values.".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::sample;
    use super::*;
    use crate::fixtures;
    use serde_json::json;

    fn value() -> Value {
        serde_json::to_value(sample(fixtures::laptop())).unwrap()
    }
    fn error(value: &Value) -> String {
        let error = import(&serde_json::to_vec(value).unwrap()).unwrap_err();
        assert_eq!(error.code(), "import");
        error.to_string()
    }

    #[test]
    fn round_trip_keeps_everything_but_the_id() {
        for inventory in [fixtures::laptop(), fixtures::desktop(), fixtures::minimal()] {
            let doc = sample(inventory);
            let mut back = import(&export(&doc).unwrap()).unwrap();
            assert_ne!(back.id, doc.id);
            back.id.clone_from(&doc.id);
            assert_eq!(back, doc);
        }
    }

    #[test]
    fn foreign_and_damaged_files_are_refused() {
        for bytes in [&b""[..], b"not json", b"[]", b"{\"format\":\"other\"}", b"\xFF\xFE\x00"] {
            assert_eq!(import(bytes).unwrap_err().code(), "import");
        }
        let nested = "[".repeat(100_000);
        assert!(import(nested.as_bytes()).is_err());
        assert!(import(&vec![b' '; MAX_IMPORT_BYTES as usize + 1]).unwrap_err().to_string().contains("16 MiB"));

        let mut v = value();
        v["schema_version"] = json!(99);
        assert!(error(&v).contains("newer version"));
        let mut v = value();
        v.as_object_mut().unwrap().remove("inventory");
        assert!(error(&v).contains("inventory"));
        let mut v = value();
        v["inventory"]["cpu"] = json!({ "state": "available", "value": "text", "source": "x" });
        assert!(error(&v).contains("damaged"));
        let mut v = value();
        v["created_at"] = json!("yesterday");
        assert!(error(&v).contains("date"));
        let mut v = value();
        v["notes"] = json!("x".repeat(MAX_TEXT + 1));
        assert!(error(&v).contains("too long"));
        let mut v = value();
        v["assessment"]["coverage_percent"] = json!(400);
        assert!(error(&v).contains("impossible"));
    }

    /// Written by version 0.1.0 and never regenerated: reports that people keep must stay readable.
    #[test]
    fn stored_reports_stay_readable() {
        for file in [
            &include_bytes!("../../../../tests/fixtures/document.json")[..],
            include_bytes!("../../../../tests/fixtures/document-minimal.json"),
        ] {
            assert!(import(file).unwrap().assessment.is_some());
        }
    }

    #[test]
    fn older_files_without_optional_parts_are_accepted() {
        let mut v = value();
        for key in ["notes", "deal", "assessment"] {
            v.as_object_mut().unwrap().remove(key);
        }
        assert!(import(&serde_json::to_vec(&v).unwrap()).unwrap().assessment.is_none());
    }
}
