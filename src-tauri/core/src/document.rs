//! Builds the inspection document, the unit that is saved, exported, imported and compared.

use crate::error::{CoreError, Result};
use crate::model::*;
use crate::{APP_VERSION, assessment};

pub const FORMAT: &str = "pc-inspect/inspection";
pub const SCHEMA_VERSION: u32 = 1;
const MAX_NOTE: usize = 5000;

/// The newest run of each kind, but only those measured on this processor.
pub fn relevant_benchmarks(inventory: &Inventory, all: Vec<BenchmarkRun>) -> Vec<BenchmarkRun> {
    let cpu = inventory.cpu.get().and_then(|c| c.model.get());
    let mut out: Vec<BenchmarkRun> = vec![];
    for run in all {
        if run.cpu_model.as_ref() == cpu && !out.iter().any(|r| r.kind == run.kind) {
            out.push(run);
        }
    }
    out
}

/// Checks and trims what the user entered.
pub fn check_input(mut input: InspectionInput) -> Result<InspectionInput> {
    let trim = |s: &str, max| s.trim().chars().take(max).collect::<String>();
    input.label = trim(&input.label, 120);
    input.notes = trim(&input.notes, MAX_NOTE);
    input.physical.retain(|c| assessment::PHYSICAL_ITEMS.iter().any(|(id, _)| *id == c.id));
    for c in &mut input.physical {
        c.note = trim(&c.note, MAX_NOTE);
    }
    if let Some(deal) = &mut input.deal {
        deal.currency = trim(&deal.currency, 8);
        for text in [&mut deal.claims.processor, &mut deal.claims.graphics] {
            *text = trim(text, 80);
        }
        for price in [deal.price, deal.reference_price].into_iter().flatten() {
            if !price.is_finite() || !(0.0..=1e12).contains(&price) {
                return Err(CoreError::InvalidInput("A price must be a positive number.".into()));
            }
        }
        if deal.warranty_months.is_some_and(|m| m > 240) {
            return Err(CoreError::InvalidInput("The warranty must be 240 months or less.".into()));
        }
    }
    Ok(input)
}

pub fn build(
    inventory: Inventory,
    diagnostics: Vec<DiagnosticResult>,
    benchmarks: Vec<BenchmarkRun>,
    input: InspectionInput,
) -> Result<InspectionDocument> {
    let input = check_input(input)?;
    let benchmarks = relevant_benchmarks(&inventory, benchmarks);
    let assessment = assessment::assess(&inventory, &diagnostics, &benchmarks, &input);
    Ok(InspectionDocument {
        format: FORMAT.into(),
        schema_version: SCHEMA_VERSION,
        app_version: APP_VERSION.into(),
        id: uuid::Uuid::new_v4().to_string(),
        created_at: crate::now(),
        label: input.label,
        redacted: vec![],
        inventory,
        diagnostics,
        benchmarks,
        physical: input.physical,
        notes: input.notes,
        deal: input.deal,
        assessment: Some(assessment),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{diagnostics, fixtures};

    fn run(id: &str, kind: BenchmarkKind, cpu: Option<&str>) -> BenchmarkRun {
        BenchmarkRun {
            id: id.into(),
            at: String::new(),
            suite_version: 1,
            kind,
            config: String::new(),
            metrics: vec![],
            elapsed_ms: 1,
            temperature_start_c: None,
            temperature_end_c: None,
            cpu_model: cpu.map(String::from),
        }
    }

    #[test]
    fn keeps_the_newest_benchmark_of_this_processor() {
        let inv = fixtures::desktop();
        let cpu = inv.cpu.get().unwrap().model.get().unwrap().clone();
        let all = vec![
            run("other", BenchmarkKind::CpuMulti, Some("Another CPU")),
            run("new", BenchmarkKind::CpuMulti, Some(&cpu)),
            run("old", BenchmarkKind::CpuMulti, Some(&cpu)),
            run("mem", BenchmarkKind::Memory, Some(&cpu)),
        ];
        let kept: Vec<_> = relevant_benchmarks(&inv, all).into_iter().map(|r| r.id).collect();
        assert_eq!(kept, ["new", "mem"]);
    }

    #[test]
    fn input_is_checked() {
        let deal = |price| Deal {
            condition: Condition::Used,
            usage: Usage::Office,
            price: Some(price),
            reference_price: None,
            currency: "BDT ".into(),
            warranty_months: None,
            claims: Claims::default(),
        };
        let input =
            |deal| InspectionInput {
                label: " x ".into(), notes: "ক".repeat(6000), deal: Some(deal), physical: vec![]
            };
        assert_eq!(check_input(input(deal(f64::INFINITY))).unwrap_err().code(), "invalid_input");
        assert!(check_input(input(Deal { warranty_months: Some(9999), ..deal(1.0) })).is_err());
        let ok = check_input(input(deal(5.0))).unwrap();
        assert_eq!((ok.label.as_str(), ok.notes.chars().count()), ("x", 5000));
        assert_eq!(ok.deal.unwrap().currency, "BDT");
    }

    #[test]
    fn document_contains_an_assessment() {
        let inv = fixtures::laptop();
        let results = diagnostics::evaluate(&inv, None);
        let doc = build(inv, results, vec![], InspectionInput::default()).unwrap();
        assert_eq!((doc.format.as_str(), doc.schema_version), (FORMAT, SCHEMA_VERSION));
        assert!(doc.assessment.is_some());
    }
}
