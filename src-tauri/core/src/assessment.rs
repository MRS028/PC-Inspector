//! Buying assessment from fixed rules. The method is documented in docs/ASSESSMENT_METHODOLOGY.md.
//!
//! The score is a weighted mean of areas. Each area starts at 100 and loses points only for listed reasons.
//! What could not be checked reduces the coverage and never the score.

use crate::explain::{
    CLAIM, FIT, LOW_PRICE, NEW_BUT_USED, NO_WARRANTY, PHYSICAL, SLOW_DRIVE, SLOW_MEMORY, SPEED_DROP, explain,
};
use crate::model::*;
use crate::results::{self, HELD};
use crate::{claims, upgrade};

pub const METHODOLOGY_VERSION: u32 = 3;
const CRITICAL: u32 = 70;
const WARNING: u32 = 25;
const FAILED: u32 = 30;
const CONCERN: u32 = 12;
const BELOW_MINIMUM: u32 = 30;
const BELOW_RECOMMENDED: u32 = 10;
/// Below this share of evidence no score is given.
const ENOUGH: u32 = 50;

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
    let claims = input.deal.as_ref().map(|d| claims::check(inventory, &d.claims)).unwrap_or_default();
    let mut found = findings(inventory, diagnostics, benchmarks, input);
    let fit = input.deal.as_ref().map(|d| fit(inventory, d.usage)).unwrap_or_default();
    let areas = areas(inventory, diagnostics, benchmarks, input, &fit);
    let (score, coverage_percent) = total(&areas);
    found.extend(claims.iter().filter(|c| c.result == ClaimResult::Differs).map(|c| {
        let text = format!("The seller says {}. The computer reports {}.", c.claimed, c.found);
        Found {
            question: Some(format!("You said {}, but the computer shows {}. Why?", c.claimed, c.found)),
            ..Found::new(CLAIM, Status::Warning, format!("Not as described: {}", part_name(c.part)), text)
        }
    }));
    found.extend(fit.iter().filter(|f| f.level == FitLevel::Below).map(|f| {
        let text = format!("Found: {}. The chosen use needs at least {}.", f.found, f.minimum);
        Found::new(FIT, Status::Warning, format!("{} is below the minimum", f.component), text)
    }));
    let results = results::compare(inventory, benchmarks);
    found.extend(slow(&results));
    found.sort_by_key(|f| if f.risk.status == Status::Critical { 0 } else { 1 });
    let questions = questions(inventory, input.deal.as_ref(), &found);
    let risks: Vec<Risk> = found.into_iter().map(|f| f.risk).collect();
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
        claims,
        results,
        uses: uses(inventory),
        questions,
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

fn area(area: Area, weight: u32, evidence: f64, deductions: Vec<Deduction>, basis: String, worst: Status) -> AreaScore {
    let lost: u32 = deductions.iter().map(|d| d.points).sum();
    let status = if evidence > 0.0 { worst } else { Status::Unknown };
    AreaScore {
        status,
        plain: plain(area, status, evidence).into(),
        area,
        weight,
        evidence,
        score: (evidence > 0.0).then(|| 100u32.saturating_sub(lost)),
        deductions,
        basis,
    }
}

/// The result of an area in one sentence. A clean result never sounds like more than what was checked.
fn plain(area: Area, status: Status, evidence: f64) -> &'static str {
    use Area::*;
    match (area, status) {
        (Storage, Status::Critical) => "A drive is failing or worn out. Files can be lost.",
        (Storage, Status::Warning) => "A drive shows signs of wear or errors.",
        (Storage, Status::Passed) if evidence < 1.0 => {
            "Nothing bad recorded so far, but not every drive could be read."
        }
        (Storage, Status::Passed) => "The drives record no damage and no unusual wear.",
        (Storage, _) => "The condition of the drives is not known.",
        (Battery, Status::Critical) => "The battery is worn out. Count the price of a new one.",
        (Battery, Status::Warning) => "The battery is weaker than when it was new.",
        (Battery, Status::Passed) => "The battery still holds most of its original charge.",
        (Battery, _) => "The condition of the battery is not known.",
        (Stability, Status::Critical) => "A serious hardware fault is recorded.",
        (Stability, Status::Warning) => "Windows or a test recorded something unusual.",
        (Stability, Status::Passed) if evidence < 1.0 => "No errors in what was checked. Some tests are still open.",
        (Stability, Status::Passed) => "No errors are recorded.",
        (Stability, _) => "Errors and crashes could not be checked.",
        (Physical, Status::Critical) => "An important part does not work.",
        (Physical, Status::Warning) => "Something is wrong with the body, the screen or a port.",
        (Physical, Status::Passed) if evidence < 1.0 => "Good so far, but you have not checked everything.",
        (Physical, Status::Passed) => "You found no problem by looking and trying.",
        (Physical, _) => "You have not looked at the outside yet.",
        (Suitability, Status::Critical | Status::Warning) => "Too weak for the use you chose.",
        (Suitability, Status::Passed) if evidence < 1.0 => "Enough as far as it could be read.",
        (Suitability, Status::Passed) => "Strong enough for the use you chose.",
        (Suitability, _) => "It is not known whether it is strong enough.",
    }
}

fn worst(all: impl Iterator<Item = Status>) -> Status {
    all.fold(Status::Passed, |worst, s| match (worst, s) {
        (Status::Critical, _) | (_, Status::Critical) => Status::Critical,
        (Status::Warning, _) | (_, Status::Warning) => Status::Warning,
        _ => Status::Passed,
    })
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
        let worst = worst(all.iter().map(|d| d.status));
        area(which, weight, evidence, deductions, format!("{known} of {possible} checks gave a result"), worst)
    };
    let mut out = vec![measured(Area::Storage, 25)];
    if has_battery(inv) {
        let mut battery = measured(Area::Battery, 15);
        if battery.status == Status::Warning && inv.batteries.get().is_some_and(Vec::is_empty) {
            battery.plain = "No battery was found.".into();
        }
        out.push(battery);
    }
    let mut stability = measured(Area::Stability, 20);
    if let Some(held) = held(benchmarks).filter(|h| *h < HELD) {
        let reason = format!("Under constant load the processor kept {held:.0}% of its speed.");
        stability.deductions.push(Deduction { points: WARNING, reason });
        stability.score = stability.score.map(|s| s.saturating_sub(WARNING));
        if stability.status == Status::Passed {
            stability.status = Status::Warning;
            stability.plain = plain(Area::Stability, Status::Warning, stability.evidence).into();
        }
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
        let below = fit.iter().any(|f| f.level == FitLevel::Below);
        let worst = if below { Status::Warning } else { Status::Passed };
        out.push(area(Area::Suitability, 15, known as f64 / fit.len() as f64, deductions, basis, worst));
    }
    out
}

/// How serious a result of the physical check is; `None` when it is not a problem.
fn physical_status(check: &PhysicalCheck) -> Option<Status> {
    match check.status {
        PhysicalStatus::Failed if ESSENTIAL.contains(&check.id.as_str()) => Some(Status::Critical),
        PhysicalStatus::Failed | PhysicalStatus::Concern => Some(Status::Warning),
        _ => None,
    }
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
    let worst = worst(checks.iter().filter_map(|c| physical_status(c)));
    area(Area::Physical, 25, evidence, deductions, format!("{known} of {possible} checks done"), worst)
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

const USAGES: [Usage; 8] = [
    Usage::Everyday,
    Usage::Education,
    Usage::Office,
    Usage::WebDevelopment,
    Usage::Programming,
    Usage::Gaming,
    Usage::VideoEditing,
    Usage::AiMl,
];

/// All kinds of use at once, so nobody has to choose one first.
fn uses(inv: &Inventory) -> Vec<UseFit> {
    let one = |usage| {
        let parts = fit(inv, usage);
        let any = |level| parts.iter().any(|p| p.level == level);
        // One part that is too weak is enough to say no, even when another part is not known.
        let level = [FitLevel::Below, FitLevel::Unknown, FitLevel::Minimum].into_iter().find(|l| any(*l));
        UseFit {
            usage,
            level: level.unwrap_or(FitLevel::Recommended),
            limits: parts.into_iter().filter(|p| p.level != FitLevel::Recommended).collect(),
        }
    };
    USAGES.into_iter().map(one).collect()
}

/// Speed tests below the normal range. The processor under load is a finding of its own, because it costs points.
fn slow(all: &[TestResult]) -> Vec<Found> {
    let of = |ids: &[&str], rule, title: &str| {
        let r = all.iter().find(|r| ids.contains(&r.id.as_str()) && r.status == Status::Warning)?;
        let text = format!("Measured: {}. Normal is {}.", r.found, r.expected);
        Some(Found::new(rule, Status::Warning, title, text))
    };
    let drive = of(&[results::FILES, results::ACCESS], SLOW_DRIVE, "The drive is slower than normal");
    let memory = of(&[results::MEMORY], SLOW_MEMORY, "The memory is slower than normal");
    drive.into_iter().chain(memory).collect()
}

/// In decimal gigabytes, as printed on the drive; 0 when all drives are known and none is an SSD.
pub(crate) fn largest_ssd(inv: &Inventory) -> Option<u64> {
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

/// A risk together with the question that it raises.
struct Found {
    risk: Risk,
    question: Option<String>,
}

impl Found {
    fn new(id: &str, status: Status, title: impl Into<String>, text: String) -> Self {
        let e = explain(id, status);
        Self {
            risk: Risk { status, title: title.into(), text, meaning: e.meaning.into(), action: e.action.into() },
            question: (!e.question.is_empty()).then(|| e.question.into()),
        }
    }
}

/// Questions about the findings first, then those that are always worth asking.
fn questions(inv: &Inventory, deal: Option<&Deal>, found: &[Found]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut add = |text: String| {
        if !out.contains(&text) {
            out.push(text);
        }
    };
    found.iter().filter_map(|f| f.question.clone()).for_each(&mut add);
    let general: &[&str] = match deal.map_or(Condition::Used, |d| d.condition) {
        Condition::Used => &[
            "How long have you used it, and why are you selling it?",
            "Was it ever opened or repaired? Which parts were changed?",
            "Do you still have the invoice or the box?",
            "Can I bring it back within a few days if a fault appears?",
        ],
        Condition::Refurbished => &[
            "Who refurbished it, and which parts were replaced?",
            "Is there a written warranty, and who honours it?",
            "Can I bring it back within a few days if a fault appears?",
        ],
        Condition::New => &[
            "Is the box still sealed, and does the warranty start today?",
            "Where do I take it for a warranty repair?",
        ],
    };
    general.iter().for_each(|q| add((*q).into()));
    if has_battery(inv) {
        add("Is this the original charger, and is it part of the sale?".into());
    }
    out
}

fn part_name(part: UpgradePart) -> &'static str {
    match part {
        UpgradePart::Memory => "Memory",
        UpgradePart::Storage => "SSD",
        UpgradePart::Graphics => "Graphics",
        UpgradePart::Processor => "Processor",
        UpgradePart::Battery => "Battery",
    }
}

fn findings(
    inv: &Inventory,
    diagnostics: &[DiagnosticResult],
    benchmarks: &[BenchmarkRun],
    input: &InspectionInput,
) -> Vec<Found> {
    let momentary = |id: &str| id.starts_with("storage.space") || id.ends_with(".usage");
    let mut out: Vec<Found> = diagnostics
        .iter()
        .filter(|d| matches!(d.status, Status::Critical | Status::Warning) && !momentary(&d.id))
        .map(|d| Found::new(&d.id, d.status, d.title.clone(), d.summary.clone()))
        .collect();
    for c in &input.physical {
        let Some(status) = physical_status(c) else { continue };
        let note = c.note.trim();
        let text = if note.is_empty() { "Noted in the physical check.".into() } else { note.to_owned() };
        let part = physical_title(&c.id);
        out.push(Found {
            question: Some(format!("What happened to this part: {part}? Was it repaired before?")),
            ..Found::new(PHYSICAL, status, part, text)
        });
    }
    if let Some(held) = held(benchmarks).filter(|h| *h < HELD) {
        let text = format!(
            "The processor kept {held:.0}% of its speed under constant load. Dust or old thermal paste are common reasons."
        );
        out.push(Found::new(SPEED_DROP, Status::Warning, "Speed drops under load", text));
    }
    let Some(deal) = &input.deal else { return out };
    if deal.condition == Condition::New {
        for d in inv.storage.get().into_iter().flat_map(|s| &s.drives) {
            if let Some(hours) = d.health.get().and_then(|h| h.power_on_hours.val()).filter(|h| *h > 50) {
                let name = d.model.get().map_or("A drive", |m| m.as_str());
                let text =
                    format!("{name} has run for {hours} hours. A new computer has only a few. Ask the seller why.");
                out.push(Found::new(NEW_BUT_USED, Status::Warning, "Sold as new, but the drive was used", text));
            }
        }
        for b in inv.batteries.get().into_iter().flatten() {
            if let Some(cycles) = b.cycle_count.val().filter(|c| *c > 20) {
                let text =
                    format!("The battery has {cycles} charge cycles. A new one has only a few. Ask the seller why.");
                out.push(Found::new(NEW_BUT_USED, Status::Warning, "Sold as new, but the battery was used", text));
            }
        }
        if deal.warranty_months == Some(0) {
            let text = "New computers normally have a warranty. Ask for the invoice.".into();
            out.push(Found::new(NO_WARRANTY, Status::Warning, "New without warranty", text));
        }
    }
    if let PriceAssessment { level: PriceLevel::UnusuallyLow, text, .. } = price(Some(deal), 0) {
        out.push(Found::new(LOW_PRICE, Status::Warning, "Unusually low price", text));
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
        text = format!("{text} The reference is for a working computer, so take the cost of repairs off first.");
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
            claims: Claims::default(),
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
    fn every_use_is_judged_without_input() {
        let a = go(&fixtures::laptop(), &InspectionInput::default());
        assert_eq!(a.uses.len(), 8);
        let of = |usage| a.uses.iter().find(|u| u.usage == usage).unwrap();
        assert_eq!((of(Usage::Everyday).level, of(Usage::Everyday).limits.len()), (FitLevel::Recommended, 0));
        assert_eq!(of(Usage::Gaming).level, FitLevel::Below);
        assert!(of(Usage::Gaming).limits.iter().any(|p| p.component == "Dedicated graphics memory"));
        let nothing = go(&fixtures::minimal(), &InspectionInput::default());
        assert!(nothing.uses.iter().all(|u| u.level == FitLevel::Unknown));
    }

    #[test]
    fn a_slow_drive_is_a_finding_and_costs_no_points() {
        let inv = fixtures::laptop();
        let run = |value| BenchmarkRun {
            id: String::new(),
            at: String::new(),
            suite_version: 1,
            kind: BenchmarkKind::StorageSequential,
            config: "512 MiB file on C:, 3 s per test".into(),
            metrics: vec![Metric {
                id: "storage_read".into(),
                label: "Sequential read".into(),
                value,
                unit: "MB/s".into(),
                higher_is_better: true,
            }],
            elapsed_ms: 1,
            temperature_start_c: None,
            temperature_end_c: None,
            cpu_model: None,
        };
        let of = |value| assess(&inv, &diagnostics::evaluate(&inv, None), &[run(value)], &InspectionInput::default());
        let (slow, fast) = (of(90.0), of(2000.0));
        let found = |a: &Assessment| a.risks.iter().any(|r| r.title.contains("slower than normal"));
        assert!(found(&slow) && !found(&fast));
        assert!(slow.risks.iter().all(|r| !r.meaning.is_empty() && !r.action.is_empty()));
        assert_eq!(slow.score, fast.score);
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
    fn every_risk_is_explained_in_plain_words() {
        let mut physical = checks(PhysicalStatus::Failed);
        physical[0].status = PhysicalStatus::Concern;
        let mut offer = Deal { condition: Condition::New, price: Some(1.0), ..deal(Usage::AiMl) };
        offer.claims = Claims { memory_gb: Some(256), ..Default::default() };
        for inv in [fixtures::laptop(), fixtures::desktop(), fixtures::minimal()] {
            let a = go(&inv, &input(Some(offer.clone()), physical.clone()));
            assert!(!a.risks.is_empty());
            for r in &a.risks {
                assert!(!r.meaning.is_empty() && !r.action.is_empty(), "{r:?}");
            }
            let mut unique = a.questions.clone();
            unique.sort();
            unique.dedup();
            assert_eq!(unique.len(), a.questions.len(), "no question is asked twice");
        }
    }

    #[test]
    fn false_claims_are_shown_and_asked_about() {
        let mut offer = deal(Usage::Office);
        offer.claims = Claims { processor: "i7 11th gen".into(), memory_gb: Some(16), ..Default::default() };
        let a = go(&fixtures::laptop(), &input(Some(offer), checks(PhysicalStatus::Passed)));
        assert_eq!(a.claims.iter().map(|c| c.result).collect::<Vec<_>>(), [ClaimResult::Differs, ClaimResult::Matches]);
        assert!(a.risks.iter().any(|r| r.title == "Not as described: Processor"));
        assert!(a.questions.iter().any(|q| q.contains("i7 11th gen") && q.contains("i5-1135G7")), "{:?}", a.questions);
        assert_ne!(a.verdict, Verdict::NoConcernsFound);
    }

    #[test]
    fn areas_say_the_same_as_their_findings() {
        let a = go(&fixtures::laptop(), &input(Some(deal(Usage::Office)), vec![]));
        let of = |area| a.areas.iter().find(|x| x.area == area).unwrap();
        assert_eq!(of(Area::Battery).status, Status::Warning);
        assert_eq!(of(Area::Physical).status, Status::Unknown);
        assert!(of(Area::Physical).plain.contains("not looked"));
        for area in &a.areas {
            assert_eq!(
                area.status == Status::Passed,
                area.evidence > 0.0 && area.deductions.iter().all(|d| d.points <= 10)
            );
        }
        let nothing = go(&fixtures::minimal(), &InspectionInput::default());
        assert!(nothing.areas.iter().all(|x| x.status != Status::Passed), "unknown is never shown as good");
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
