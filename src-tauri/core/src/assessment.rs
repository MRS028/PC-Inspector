//! Buying assessment from fixed rules. The method is documented in docs/ASSESSMENT_METHODOLOGY.md.
//!
//! The score is a weighted mean of areas. Each area starts at 100 and loses points only for listed reasons.
//! What could not be checked reduces the coverage and never the score.

use crate::model::*;
use crate::upgrade;

pub const METHODOLOGY_VERSION: u32 = 1;
const CRITICAL: u32 = 70;
const WARNING: u32 = 25;
const FAILED: u32 = 30;
const CONCERN: u32 = 12;
const BELOW_MINIMUM: u32 = 30;
const BELOW_RECOMMENDED: u32 = 10;
/// Below this share of evidence no score is given.
const ENOUGH: u32 = 50;
/// Lowest share of its speed that a processor should hold under constant load.
const HELD: f64 = 85.0;

pub const DISCLAIMER: &str = "This assessment covers what software can read and what you entered. It cannot replace a \
complete physical inspection or professional hardware testing, and it is never a guarantee.";

/// All checks of the physical inspection. The user interface shows the same list.
pub const PHYSICAL_ITEMS: [(&str, &str); 17] = [
    ("dead_pixels", "Dead pixels"),
    ("colors", "Screen colours"),
    ("uniformity", "Screen uniformity"),
    ("keyboard", "Keyboard"),
    ("touchpad", "Touchpad"),
    ("speakers", "Speakers"),
    ("microphone", "Microphone"),
    ("webcam", "Webcam"),
    ("audio_jack", "Audio jack"),
    ("usb_ports", "USB ports"),
    ("video_ports", "HDMI and DisplayPort"),
    ("charging_port", "Charging port"),
    ("wifi", "Wi-Fi"),
    ("bluetooth", "Bluetooth"),
    ("body", "Body"),
    ("hinges", "Hinges"),
    ("fan_noise", "Fan noise"),
];

/// A failure of one of these is a serious finding, because the computer cannot be used normally.
const ESSENTIAL: [&str; 5] = ["keyboard", "touchpad", "usb_ports", "charging_port", "hinges"];

pub fn physical_title(id: &str) -> &str {
    PHYSICAL_ITEMS.iter().find(|(i, _)| *i == id).map_or(id, |(_, title)| title)
}

/// What a kind of use needs. These are conventions of this project, not manufacturer requirements.
struct Needs {
    cores: (u32, u32),
    memory_gb: (u64, u64),
    ssd_gb: (u64, u64),
    /// Dedicated graphics memory; 0 when integrated graphics are enough.
    graphics_gb: (u64, u64),
}

fn needs(usage: Usage) -> Needs {
    let n = |cores, memory_gb, ssd_gb, graphics_gb| Needs { cores, memory_gb, ssd_gb, graphics_gb };
    match usage {
        Usage::Everyday | Usage::Education => n((2, 4), (8, 8), (120, 240), (0, 0)),
        Usage::Office => n((2, 4), (8, 16), (120, 240), (0, 0)),
        Usage::WebDevelopment => n((4, 6), (8, 16), (240, 480), (0, 0)),
        Usage::Programming => n((4, 8), (16, 32), (240, 480), (0, 0)),
        Usage::Gaming => n((4, 6), (16, 32), (480, 960), (6, 8)),
        Usage::VideoEditing => n((6, 8), (16, 32), (480, 960), (4, 8)),
        Usage::AiMl => n((6, 8), (32, 64), (480, 960), (8, 16)),
    }
}

/// The scored area of a diagnostic. Momentary load, free space and settings are not signs of wear.
fn scored(id: &str) -> Option<Area> {
    if id.starts_with("storage.") && id.ends_with(".health") || id == "storage.events" || id == "storage.health" {
        Some(Area::Storage)
    } else if id.starts_with("battery.") && id.ends_with("capacity") {
        Some(Area::Battery)
    } else if matches!(
        id,
        "cpu.throttling"
            | "cpu.temperature"
            | "memory.test"
            | "system.hardware_errors"
            | "system.shutdowns"
            | "system.devices"
    ) || id.starts_with("gpu.") && id.ends_with(".temperature")
    {
        Some(Area::Stability)
    } else {
        None
    }
}

pub fn assess(
    inventory: &Inventory,
    diagnostics: &[DiagnosticResult],
    benchmarks: &[BenchmarkRun],
    input: &InspectionInput,
) -> Assessment {
    let mut risks = risks(inventory, diagnostics, benchmarks, input);
    let fit = input.deal.as_ref().map(|d| fit(inventory, d.usage)).unwrap_or_default();
    let areas = areas(inventory, diagnostics, benchmarks, input, &fit);
    let (score, coverage_percent) = total(&areas);
    for item in fit.iter().filter(|f| f.level == FitLevel::Below) {
        risks.push(Risk {
            status: Status::Warning,
            title: format!("{} is below the minimum", item.component),
            text: format!("Found: {}. The chosen use needs at least {}.", item.found, item.minimum),
        });
    }
    risks.sort_by_key(|r| if r.status == Status::Critical { 0 } else { 1 });
    let critical = risks.iter().filter(|r| r.status == Status::Critical).count();
    let warnings = risks.len() - critical;
    let (verdict, headline) = if critical > 0 {
        let text = format!("{critical} serious finding(s). Have them explained or repaired before you decide.");
        (Verdict::SeriousConcerns, text)
    } else if score.is_none() {
        let text = format!("Only {coverage_percent}% could be judged so far. Complete the missing checks first.");
        (Verdict::NotEnoughInformation, text)
    } else if warnings > 0 {
        (Verdict::CheckConcerns, format!("{warnings} point(s) to check or to use when you agree on a price."))
    } else {
        (Verdict::NoConcernsFound, format!("No concern in the {coverage_percent}% that could be judged."))
    };
    Assessment {
        methodology_version: METHODOLOGY_VERSION,
        verdict,
        headline,
        score,
        coverage_percent,
        areas,
        fit,
        missing: missing(inventory, diagnostics, benchmarks, input),
        price: price(input.deal.as_ref(), critical),
        performance: performance(benchmarks),
        upgrades: upgrade::advise(inventory),
        checklist: checklist(inventory, input),
        risks,
        disclaimer: DISCLAIMER.into(),
    }
}

fn total(areas: &[AreaScore]) -> (Option<u32>, u32) {
    let possible: f64 = areas.iter().map(|a| f64::from(a.weight)).sum();
    let (mut known, mut points) = (0.0, 0.0);
    for a in areas {
        if let Some(score) = a.score {
            let weight = f64::from(a.weight) * a.evidence;
            known += weight;
            points += weight * f64::from(score);
        }
    }
    let coverage = if possible > 0.0 { (known / possible * 100.0).round() as u32 } else { 0 };
    ((coverage >= ENOUGH).then(|| (points / known).round() as u32), coverage)
}

fn area(area: Area, weight: u32, evidence: f64, deductions: Vec<Deduction>, basis: String) -> AreaScore {
    let lost: u32 = deductions.iter().map(|d| d.points).sum();
    AreaScore {
        area,
        weight,
        evidence,
        score: (evidence > 0.0).then(|| 100u32.saturating_sub(lost)),
        deductions,
        basis,
    }
}

fn has_battery(inv: &Inventory) -> bool {
    let portable = inv
        .system
        .get()
        .and_then(|s| s.form_factor.val())
        .is_some_and(|f| matches!(f, FormFactor::Laptop | FormFactor::Tablet));
    portable || inv.batteries.get().is_some_and(|b| !b.is_empty())
}

fn areas(
    inv: &Inventory,
    diagnostics: &[DiagnosticResult],
    benchmarks: &[BenchmarkRun],
    input: &InspectionInput,
    fit: &[FitItem],
) -> Vec<AreaScore> {
    let measured = |which: Area, weight: u32| {
        let all: Vec<_> = diagnostics.iter().filter(|d| scored(&d.id) == Some(which)).collect();
        let judged = |d: &&&DiagnosticResult| matches!(d.status, Status::Passed | Status::Warning | Status::Critical);
        // What this computer cannot provide at all is not missing evidence.
        let possible = all.iter().filter(|d| d.status != Status::Unsupported).count();
        let known = all.iter().filter(judged).count();
        let deductions = all
            .iter()
            .filter_map(|d| {
                let points = match d.status {
                    Status::Critical => CRITICAL,
                    Status::Warning => WARNING,
                    _ => return None,
                };
                Some(Deduction { points, reason: format!("{}: {}", d.title, d.summary) })
            })
            .collect();
        let evidence = if possible == 0 { 0.0 } else { known as f64 / possible as f64 };
        area(which, weight, evidence, deductions, format!("{known} of {possible} checks gave a result"))
    };
    let mut out = vec![measured(Area::Storage, 25)];
    if has_battery(inv) {
        out.push(measured(Area::Battery, 15));
    }
    let mut stability = measured(Area::Stability, 20);
    if let Some(held) = held(benchmarks).filter(|h| *h < HELD) {
        let reason = format!("Under constant load the processor kept {held:.0}% of its speed.");
        stability.deductions.push(Deduction { points: WARNING, reason });
        stability.score = stability.score.map(|s| s.saturating_sub(WARNING));
    }
    out.push(stability);
    out.push(physical(&input.physical));
    if !fit.is_empty() {
        let known = fit.iter().filter(|f| f.level != FitLevel::Unknown).count();
        let deductions = fit
            .iter()
            .filter_map(|f| {
                let points = match f.level {
                    FitLevel::Below => BELOW_MINIMUM,
                    FitLevel::Minimum => BELOW_RECOMMENDED,
                    _ => return None,
                };
                Some(Deduction {
                    points,
                    reason: format!("{}: {}, recommended {}", f.component, f.found, f.recommended),
                })
            })
            .collect();
        let basis = format!("{known} of {} parts compared with the chosen use", fit.len());
        out.push(area(Area::Suitability, 15, known as f64 / fit.len() as f64, deductions, basis));
    }
    out
}

fn physical(checks: &[PhysicalCheck]) -> AreaScore {
    let checks: Vec<_> = checks.iter().filter(|c| PHYSICAL_ITEMS.iter().any(|(id, _)| *id == c.id)).collect();
    let absent = checks.iter().filter(|c| c.status == PhysicalStatus::NotApplicable).count();
    let known = checks
        .iter()
        .filter(|c| !matches!(c.status, PhysicalStatus::NotApplicable | PhysicalStatus::NotTested))
        .count();
    let possible = PHYSICAL_ITEMS.len() - absent;
    let deductions = checks
        .iter()
        .filter_map(|c| {
            let (points, word) = match c.status {
                PhysicalStatus::Failed => (FAILED, "not working"),
                PhysicalStatus::Concern => (CONCERN, "concern"),
                _ => return None,
            };
            Some(Deduction { points, reason: format!("{}: {word}", physical_title(&c.id)) })
        })
        .collect();
    let evidence = if possible == 0 { 0.0 } else { known as f64 / possible as f64 };
    area(Area::Physical, 25, evidence, deductions, format!("{known} of {possible} checks done"))
}

fn fit(inv: &Inventory, usage: Usage) -> Vec<FitItem> {
    let needs = needs(usage);
    let item = |component: &str, found: Option<u64>, (min, good): (u64, u64), unit: &str| FitItem {
        component: component.into(),
        level: match found {
            None => FitLevel::Unknown,
            Some(v) if v >= good => FitLevel::Recommended,
            Some(v) if v >= min => FitLevel::Minimum,
            Some(_) => FitLevel::Below,
        },
        found: found.map_or("Unavailable".into(), |v| format!("{v} {unit}")),
        minimum: format!("{min} {unit}"),
        recommended: format!("{good} {unit}"),
    };
    let cores = inv.cpu.get().and_then(|c| c.physical_cores.val()).map(u64::from);
    let memory = inv.memory.get().and_then(|m| m.installed_bytes.val().or(m.usable_bytes.val()));
    let mut out = vec![
        item("Processor cores", cores, (needs.cores.0.into(), needs.cores.1.into()), "cores"),
        item("Memory", memory.map(|b| (b as f64 / (1u64 << 30) as f64).round() as u64), needs.memory_gb, "GB"),
        item("Largest SSD", largest_ssd(inv), needs.ssd_gb, "GB"),
    ];
    if needs.graphics_gb.0 > 0 {
        let memory = inv.gpus.get().and_then(|gpus| {
            let dedicated: Vec<_> = gpus.iter().filter(|g| g.kind.val() == Some(GpuKind::Dedicated)).collect();
            if dedicated.is_empty() {
                // No dedicated graphics is a fact only when every adapter was identified.
                return gpus.iter().all(|g| g.kind.val().is_some()).then_some(0);
            }
            // Drivers report slightly less than the printed size.
            dedicated
                .iter()
                .filter_map(|g| g.dedicated_bytes.val())
                .max()
                .map(|b| (b as f64 / (1u64 << 30) as f64).round() as u64)
        });
        out.push(item("Dedicated graphics memory", memory, needs.graphics_gb, "GB"));
    }
    out
}

/// In decimal gigabytes, as printed on the drive; 0 when all drives are known and none is an SSD.
fn largest_ssd(inv: &Inventory) -> Option<u64> {
    let drives = &inv.storage.get()?.drives;
    let ssd = |d: &&Drive| matches!(d.kind.val(), Some(DriveKind::NvmeSsd | DriveKind::SataSsd | DriveKind::Ssd));
    let largest = drives.iter().filter(ssd).filter_map(|d| d.capacity_bytes.val()).max();
    match largest {
        Some(bytes) => Some(bytes / 1_000_000_000),
        None if !drives.is_empty() && drives.iter().all(|d| d.kind.val().is_some() && !ssd(&d)) => Some(0),
        None => None,
    }
}

fn held(benchmarks: &[BenchmarkRun]) -> Option<f64> {
    let run = benchmarks.iter().find(|b| b.kind == BenchmarkKind::CpuMulti)?;
    Some(run.metrics.iter().find(|m| m.id == "held")?.value)
}

fn risks(
    inv: &Inventory,
    diagnostics: &[DiagnosticResult],
    benchmarks: &[BenchmarkRun],
    input: &InspectionInput,
) -> Vec<Risk> {
    let risk = |status, title: &str, text: String| Risk { status, title: title.into(), text };
    let momentary = |id: &str| id.starts_with("storage.space") || id.ends_with(".usage");
    let mut out: Vec<Risk> = diagnostics
        .iter()
        .filter(|d| matches!(d.status, Status::Critical | Status::Warning) && !momentary(&d.id))
        .map(|d| risk(d.status, &d.title, d.summary.clone()))
        .collect();
    for c in &input.physical {
        let status = match c.status {
            PhysicalStatus::Failed if ESSENTIAL.contains(&c.id.as_str()) => Status::Critical,
            PhysicalStatus::Failed => Status::Warning,
            PhysicalStatus::Concern => Status::Warning,
            _ => continue,
        };
        let note = c.note.trim();
        let text = if note.is_empty() { "Noted in the physical check.".into() } else { note.to_owned() };
        out.push(risk(status, physical_title(&c.id), text));
    }
    if let Some(held) = held(benchmarks).filter(|h| *h < HELD) {
        let text = format!(
            "The processor kept {held:.0}% of its speed under constant load. Dust or old thermal paste are common reasons."
        );
        out.push(risk(Status::Warning, "Speed drops under load", text));
    }
    let Some(deal) = &input.deal else { return out };
    if deal.condition == Condition::New {
        for d in inv.storage.get().into_iter().flat_map(|s| &s.drives) {
            if let Some(hours) = d.health.get().and_then(|h| h.power_on_hours.val()).filter(|h| *h > 50) {
                let name = d.model.get().map_or("A drive", |m| m.as_str());
                let text =
                    format!("{name} has run for {hours} hours. A new computer has only a few. Ask the seller why.");
                out.push(risk(Status::Warning, "Sold as new, but the drive was used", text));
            }
        }
        for b in inv.batteries.get().into_iter().flatten() {
            if let Some(cycles) = b.cycle_count.val().filter(|c| *c > 20) {
                let text =
                    format!("The battery has {cycles} charge cycles. A new one has only a few. Ask the seller why.");
                out.push(risk(Status::Warning, "Sold as new, but the battery was used", text));
            }
        }
        if deal.warranty_months == Some(0) {
            let text = "New computers normally have a warranty. Ask for the invoice.".into();
            out.push(risk(Status::Warning, "New without warranty", text));
        }
    }
    if let PriceAssessment { level: PriceLevel::UnusuallyLow, text, .. } = price(Some(deal), 0) {
        out.push(risk(Status::Warning, "Unusually low price", text));
    }
    out
}

fn missing(
    inv: &Inventory,
    diagnostics: &[DiagnosticResult],
    benchmarks: &[BenchmarkRun],
    input: &InspectionInput,
) -> Vec<String> {
    let mut out: Vec<String> = diagnostics
        .iter()
        .filter(|d| matches!(d.status, Status::NotTested | Status::Unknown))
        .map(|d| format!("{}: {}", d.title, d.summary))
        .collect();
    let done = |id: &str| input.physical.iter().any(|c| c.id == id && c.status != PhysicalStatus::NotTested);
    let open: Vec<_> = PHYSICAL_ITEMS.iter().filter(|(id, _)| !done(id)).map(|(_, title)| *title).collect();
    if !open.is_empty() {
        out.push(format!("Physical check not done: {}.", open.join(", ")));
    }
    if benchmarks.is_empty() {
        out.push("No benchmark was run on this computer.".into());
    }
    if inv.system.get().is_none_or(|s| s.model.get().is_none()) {
        out.push("The firmware does not name the computer model.".into());
    }
    match &input.deal {
        None => out.push("Price, condition and intended use were not entered.".into()),
        Some(d) => {
            if d.warranty_months.is_none() {
                out.push("Warranty was not entered.".into());
            }
            if d.price.is_none() || d.reference_price.is_none() {
                out.push("The price cannot be judged without the asking price and a local reference price.".into());
            }
        }
    }
    out
}

fn price(deal: Option<&Deal>, critical: usize) -> PriceAssessment {
    let valid = |p: Option<f64>| p.filter(|p| p.is_finite() && *p > 0.0);
    let prices = deal.and_then(|d| Some((valid(d.price)?, valid(d.reference_price)?)));
    let Some((price, reference)) = prices else {
        let text = "Enter the asking price and a usual local price of the same model and condition. PC Inspect has no price list.";
        return PriceAssessment { level: PriceLevel::NotAssessed, difference_percent: None, text: text.into() };
    };
    let difference = (price / reference - 1.0) * 100.0;
    let (level, mut text) = if difference <= -40.0 {
        let text = "Far below your reference price. Ask why, and check the ownership papers.";
        (PriceLevel::UnusuallyLow, text.to_owned())
    } else if difference < -5.0 {
        (PriceLevel::Below, format!("{:.0}% below your reference price.", -difference))
    } else if difference <= 5.0 {
        (PriceLevel::Near, "About the same as your reference price.".to_owned())
    } else {
        (PriceLevel::Above, format!("{difference:.0}% above your reference price."))
    };
    if critical > 0 {
        text.push_str(" The reference is for a working computer, so take the cost of repairs off first.");
    }
    PriceAssessment { level, difference_percent: Some(difference), text }
}

/// Measured values only. There is no bundled list of other computers to rank them against.
fn performance(benchmarks: &[BenchmarkRun]) -> Vec<String> {
    benchmarks
        .iter()
        .map(|run| {
            let values: Vec<_> = run
                .metrics
                .iter()
                .map(|m| format!("{} {:.*} {}", m.label, usize::from(m.value < 100.0), m.value, m.unit))
                .collect();
            format!("{} ({})", values.join(", "), run.config)
        })
        .collect()
}

fn checklist(inv: &Inventory, input: &InspectionInput) -> Vec<String> {
    let mut out: Vec<&str> = vec![
        "Compare the serial number on the case with the invoice and with the Hardware page.",
        "Restart the computer once and enter the firmware setup. No unknown password may be asked for.",
        "Let the seller sign out of all accounts and turn off device tracking and disk encryption.",
        "Use the computer for 15 minutes with video or a benchmark, and listen to and feel it.",
        "Agree in writing on the price, the condition, and what happens if a hidden fault appears.",
    ];
    if has_battery(inv) {
        out.push("Unplug the charger and see that the computer keeps running and the battery drops slowly.");
        out.push("Check that the charger is genuine and is part of the sale.");
    } else {
        out.push("Open the case. Look for dust, swollen capacitors and the label of the power supply.");
    }
    if let Some(deal) = &input.deal {
        if deal.warranty_months.is_some_and(|m| m > 0) {
            out.push("Get the warranty in writing, with its end date and who honours it.");
        }
        if deal.condition != Condition::New {
            out.push("Install Windows again before you store your own data on it.");
        }
    }
    out.into_iter().map(String::from).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{diagnostics, fixtures};

    fn deal(usage: Usage) -> Deal {
        Deal {
            condition: Condition::Used,
            usage,
            price: Some(50_000.0),
            reference_price: Some(52_000.0),
            currency: "BDT".into(),
            warranty_months: Some(0),
        }
    }
    fn checks(status: PhysicalStatus) -> Vec<PhysicalCheck> {
        PHYSICAL_ITEMS
            .iter()
            .map(|(id, _)| PhysicalCheck {
                id: (*id).into(),
                status,
                basis: CheckBasis::UserConfirmed,
                note: String::new(),
                at: String::new(),
            })
            .collect()
    }
    fn input(deal: Option<Deal>, physical: Vec<PhysicalCheck>) -> InspectionInput {
        InspectionInput { deal, physical, ..Default::default() }
    }
    fn go(inv: &Inventory, input: &InspectionInput) -> Assessment {
        assess(inv, &diagnostics::evaluate(inv, None), &[], input)
    }

    #[test]
    fn score_can_be_recalculated_from_what_is_shown() {
        let a = go(&fixtures::laptop(), &input(Some(deal(Usage::Office)), checks(PhysicalStatus::Passed)));
        let (mut weight, mut points) = (0.0, 0.0);
        for area in &a.areas {
            let Some(score) = area.score else { continue };
            assert_eq!(score, 100u32.saturating_sub(area.deductions.iter().map(|d| d.points).sum()), "{area:?}");
            weight += f64::from(area.weight) * area.evidence;
            points += f64::from(area.weight) * area.evidence * f64::from(score);
        }
        assert_eq!(a.score, Some((points / weight).round() as u32));
        assert_eq!(a.areas.iter().map(|a| a.weight).sum::<u32>(), 100);
    }

    #[test]
    fn critical_finding_outweighs_a_good_score() {
        let a = go(&fixtures::desktop(), &input(Some(deal(Usage::Everyday)), checks(PhysicalStatus::Passed)));
        assert_eq!(a.verdict, Verdict::SeriousConcerns);
        assert_eq!(a.risks[0].status, Status::Critical);
        assert!(a.areas.iter().all(|x| x.area != Area::Battery), "a desktop is not judged by a battery");
    }

    #[test]
    fn missing_data_lowers_coverage_and_gives_no_score() {
        let a = go(&fixtures::minimal(), &InspectionInput::default());
        assert_eq!((a.score, a.verdict), (None, Verdict::NotEnoughInformation));
        assert!(a.coverage_percent < 50);
        assert!(!a.missing.is_empty());
        // Unknown physical checks do not cost points either.
        let laptop = go(&fixtures::laptop(), &input(None, vec![]));
        let physical = laptop.areas.iter().find(|x| x.area == Area::Physical).unwrap();
        assert_eq!((physical.score, physical.evidence), (None, 0.0));
    }

    #[test]
    fn never_promises_safety() {
        let a = go(&fixtures::laptop(), &input(Some(deal(Usage::Office)), checks(PhysicalStatus::Passed)));
        let text = serde_json::to_string(&a).unwrap().to_lowercase();
        assert!(!text.contains("safe purchase") && !text.contains("guaranteed"));
        assert!(a.disclaimer.contains("cannot replace"));
    }

    #[test]
    fn usage_decides_about_suitability() {
        let laptop = fixtures::laptop();
        let level = |usage, part: &str| fit(&laptop, usage).iter().find(|f| f.component == part).map(|f| f.level);
        assert_eq!(level(Usage::Office, "Memory"), Some(FitLevel::Recommended));
        assert_eq!(level(Usage::AiMl, "Memory"), Some(FitLevel::Below));
        assert_eq!(level(Usage::Office, "Dedicated graphics memory"), None);
        assert!(fit(&fixtures::minimal(), Usage::Gaming).iter().all(|f| f.level == FitLevel::Unknown));
    }

    #[test]
    fn prices() {
        let of = |price, reference| {
            let d = Deal { price, reference_price: reference, ..deal(Usage::Office) };
            super::price(Some(&d), 0).level
        };
        assert_eq!(of(Some(100.0), Some(100.0)), PriceLevel::Near);
        assert_eq!(of(Some(80.0), Some(100.0)), PriceLevel::Below);
        assert_eq!(of(Some(50.0), Some(100.0)), PriceLevel::UnusuallyLow);
        assert_eq!(of(Some(120.0), Some(100.0)), PriceLevel::Above);
        for bad in [None, Some(0.0), Some(-5.0), Some(f64::NAN)] {
            assert_eq!(of(Some(100.0), bad), PriceLevel::NotAssessed);
        }
    }

    #[test]
    fn used_parts_in_a_new_computer_are_noticed() {
        let new = Deal { condition: Condition::New, ..deal(Usage::Office) };
        let a = go(&fixtures::laptop(), &input(Some(new), vec![]));
        assert!(a.risks.iter().any(|r| r.title.contains("battery was used")), "{:?}", a.risks);
        assert!(a.risks.iter().any(|r| r.title == "New without warranty"));
    }

    #[test]
    fn physical_findings_count() {
        let mut physical = checks(PhysicalStatus::Passed);
        physical[3].status = PhysicalStatus::Failed;
        physical[3].note = "Letter E is dead".into();
        physical[15].status = PhysicalStatus::Concern;
        let a = go(&fixtures::laptop(), &input(None, physical));
        let area = a.areas.iter().find(|x| x.area == Area::Physical).unwrap();
        assert_eq!(area.score, Some(100 - FAILED - CONCERN));
        assert!(a.risks.iter().any(|r| r.text == "Letter E is dead" && r.status == Status::Critical));
    }
}
