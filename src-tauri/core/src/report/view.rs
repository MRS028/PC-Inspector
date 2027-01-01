//! What a report says, independent of the file format.

use super::{REMOVED, ReportDetail};
use crate::assessment::{PHYSICAL_ITEMS, physical_title};
use crate::locale;
use crate::model::*;
use crate::settings::{Language, ReportPreferences};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Tone {
    Good,
    Warn,
    Bad,
    Neutral,
}

#[derive(Debug, Serialize)]
pub struct View {
    pub language: &'static str,
    /// Less space between the parts, for the report of one page.
    pub compact: bool,
    pub labels: Labels,
    pub title: String,
    pub device: String,
    pub created: String,
    pub app_version: String,
    /// Who made the report; empty when not entered.
    pub by: String,
    pub privacy: String,
    pub verdict: Option<VerdictView>,
    pub sections: Vec<Section>,
}

/// Fixed words of the layout.
#[derive(Debug, Serialize)]
pub struct Labels {
    pub report: &'static str,
    pub score: &'static str,
    pub judged: &'static str,
    pub page: &'static str,
    pub made_with: &'static str,
}

#[derive(Debug, Serialize)]
pub struct VerdictView {
    pub tone: Tone,
    pub title: String,
    pub headline: String,
    pub score: String,
    pub judged: String,
    pub disclaimer: String,
}

#[derive(Debug, Serialize)]
pub struct Section {
    pub title: String,
    pub blocks: Vec<Block>,
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", content = "content", rename_all = "snake_case")]
pub enum Block {
    Heading(String),
    Text(String),
    Fields(Vec<(String, String)>),
    List(Vec<String>),
    Table { columns: Vec<String>, rows: Vec<Vec<String>> },
    Findings(Vec<Finding>),
}

#[derive(Debug, Serialize)]
pub struct Finding {
    pub tone: Tone,
    pub status: String,
    pub title: String,
    pub text: String,
}

fn show<T>(reading: &Reading<T>, format: impl Fn(&T) -> String) -> String {
    match reading {
        Reading::Available { value, .. } => format(value),
        Reading::Unavailable { reason } if reason == REMOVED => "Removed for privacy".into(),
        Reading::Unavailable { .. } => "Unavailable".into(),
        Reading::NotSupported { .. } => "Not supported".into(),
        Reading::NeedsAdmin { .. } => "Needs administrator".into(),
    }
}
fn text(reading: &Reading<String>) -> String {
    show(reading, String::clone)
}
fn number<T: ToString>(reading: &Reading<T>, unit: &str) -> String {
    show(reading, |v| if unit.is_empty() { v.to_string() } else { format!("{} {unit}", v.to_string()) })
}
fn yes(reading: &Reading<bool>) -> String {
    show(reading, |v| if *v { "Yes" } else { "No" }.into())
}
fn gib(bytes: u64) -> String {
    let value = bytes as f64 / (1u64 << 30) as f64;
    format!("{value:.*} GB", usize::from(value < 10.0 && value.fract() > 0.05))
}
fn decimal(bytes: u64) -> String {
    if bytes >= 1_000_000_000_000 {
        format!("{:.2} TB", bytes as f64 / 1e12).replace(".00", "")
    } else {
        format!("{:.0} GB", bytes as f64 / 1e9)
    }
}
fn date(rfc3339: &str, language: Language) -> String {
    let format = match language {
        Language::En => "%-d %B %Y, %H:%M (UTC%:z)",
        Language::Bn => "%d-%m-%Y, %H:%M (UTC%:z)",
    };
    chrono::DateTime::parse_from_rfc3339(rfc3339).map_or_else(|_| rfc3339.into(), |d| d.format(format).to_string())
}

fn status(status: Status) -> (Tone, &'static str) {
    match status {
        Status::Passed => (Tone::Good, "Passed"),
        Status::Warning => (Tone::Warn, "Warning"),
        Status::Critical => (Tone::Bad, "Critical"),
        Status::NotTested => (Tone::Neutral, "Not tested"),
        Status::Unsupported => (Tone::Neutral, "Unsupported"),
        Status::Unknown => (Tone::Neutral, "Unknown"),
    }
}

fn columns(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| (*n).into()).collect()
}

/// Fields of a section, or the reason why it has none.
fn section<T>(title: &str, reading: &Reading<T>, blocks: impl Fn(&T) -> Vec<Block>) -> Section {
    let blocks = match reading {
        Reading::Available { value, .. } => blocks(value),
        _ => {
            vec![Block::Text(format!("{}: {}", show(reading, |_| String::new()), reading.reason().unwrap_or_default()))]
        }
    };
    Section { title: title.into(), blocks }
}

fn fields<const N: usize>(rows: [(&str, String); N]) -> Block {
    Block::Fields(rows.into_iter().map(|(label, value)| (label.into(), value)).collect())
}

pub fn build(
    doc: InspectionDocument,
    preferences: &ReportPreferences,
    detail: ReportDetail,
    language: Language,
) -> View {
    let doc = &locale::document(language, doc);
    let device = crate::database::device_name(doc);
    let sections = match detail {
        ReportDetail::Summary => short(doc),
        ReportDetail::Full => full(doc, preferences),
    };
    let word = |english| locale::word(language, english);
    let by: Vec<_> = [&preferences.inspector_name, &preferences.business_name]
        .into_iter()
        .filter(|s| !s.is_empty())
        .map(String::as_str)
        .collect();
    let mut view = View {
        language: match language {
            Language::En => "en",
            Language::Bn => "bn",
        },
        compact: detail == ReportDetail::Summary,
        labels: Labels {
            report: word("PC inspection report"),
            score: word("Score"),
            judged: word("Judged"),
            page: word("Page"),
            made_with: word("Made offline with PC Inspect"),
        },
        title: if doc.label.is_empty() { device.clone() } else { doc.label.clone() },
        device,
        created: date(&doc.created_at, language),
        app_version: doc.app_version.clone(),
        by: if by.is_empty() { String::new() } else { format!("{}: {}", word("Inspected by"), by.join(", ")) },
        privacy: if doc.redacted.is_empty() {
            "This report contains identifiers such as serial numbers. Share it only with people you trust.".into()
        } else {
            format!("Removed for privacy: {}.", doc.redacted.join(", "))
        },
        verdict: doc.assessment.as_ref().map(verdict),
        sections,
    };
    if language != Language::En {
        translate(&mut view, language);
    }
    if !doc.notes.is_empty() && detail == ReportDetail::Full {
        // Added last, because what a person wrote is never translated.
        let at = view.sections.iter().position(|s| s.title == word("Physical check")).map_or(0, |i| i + 1);
        let blocks = vec![Block::Text(doc.notes.clone())];
        view.sections.insert(at, Section { title: word("Notes of the inspector").into(), blocks });
    }
    view
}

fn translate(view: &mut View, language: Language) {
    let t = |s: &mut String| *s = locale::text(language, s);
    t(&mut view.privacy);
    if let Some(v) = &mut view.verdict {
        t(&mut v.title);
        t(&mut v.score);
    }
    for section in &mut view.sections {
        t(&mut section.title);
        for block in &mut section.blocks {
            match block {
                Block::Heading(s) | Block::Text(s) => t(s),
                Block::Fields(rows) => rows.iter_mut().for_each(|(label, value)| {
                    t(label);
                    t(value);
                }),
                Block::List(items) => items.iter_mut().for_each(t),
                Block::Table { columns, rows } => {
                    columns.iter_mut().for_each(t);
                    // Several values in one cell stand on lines of their own.
                    for cell in rows.iter_mut().flatten() {
                        *cell = cell.split('\n').map(|l| locale::text(language, l)).collect::<Vec<_>>().join("\n");
                    }
                }
                Block::Findings(all) => all.iter_mut().for_each(|f| {
                    t(&mut f.status);
                    t(&mut f.title);
                    f.text = f.text.split('\n').map(|l| locale::text(language, l)).collect::<Vec<_>>().join("\n");
                }),
            }
        }
    }
}

fn full(doc: &InspectionDocument, preferences: &ReportPreferences) -> Vec<Section> {
    let mut sections = vec![summary(doc)];
    if let Some(a) = &doc.assessment {
        sections.extend(glance(a));
        sections.extend(measured(a));
        sections.extend(assessment(a, doc.deal.as_ref()));
    }
    sections.push(diagnostics(doc));
    sections.push(physical(doc));
    if preferences.include_benchmarks {
        sections.push(benchmarks(doc));
    }
    sections.extend(hardware(&doc.inventory, preferences.include_smart_attributes));
    sections
}

/// One page, so long lists are cut and the report says so.
fn short(doc: &InspectionDocument) -> Vec<Section> {
    let mut sections = vec![summary(doc)];
    let Some(a) = &doc.assessment else { return sections };
    // The table of the seller's words needs room of its own.
    let most = if a.claims.is_empty() { 4 } else { 3 };
    sections.extend(glance(a));
    if !a.risks.is_empty() {
        let finding = |r: &Risk| {
            let (tone, status) = status(r.status);
            Finding { tone, status: status.into(), title: r.title.clone(), text: cut(&r.action, 150) }
        };
        let mut blocks = vec![Block::Findings(a.risks.iter().take(most).map(finding).collect())];
        if a.risks.len() > most {
            blocks.push(Block::Text(format!("{} more point(s) are in the full report.", a.risks.len() - most)));
        }
        sections.push(Section { title: "Look at these points".into(), blocks });
    }
    sections.extend(claims(a));
    if !a.questions.is_empty() {
        let list = a.questions.iter().take(most).map(|q| cut(q, 160)).collect();
        sections.push(Section { title: "Ask the seller".into(), blocks: vec![Block::List(list)] });
    }
    sections
}

fn cut(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.into();
    }
    format!("{}…", text.chars().take(max).collect::<String>().trim_end())
}

fn area_name(area: Area) -> &'static str {
    match area {
        Area::Storage => "Drive condition",
        Area::Battery => "Battery condition",
        Area::Stability => "Errors and stability",
        Area::Physical => "Physical condition",
        Area::Suitability => "Fit for the use",
    }
}

/// Reports of version 0.1.0 have no plain results.
fn glance(a: &Assessment) -> Option<Section> {
    let finding = |x: &AreaScore| {
        let (tone, status) = match x.status {
            Status::Passed => (Tone::Good, "Good"),
            Status::Warning => (Tone::Warn, "Careful"),
            Status::Critical => (Tone::Bad, "Problem"),
            _ => (Tone::Neutral, "Not known"),
        };
        Finding { tone, status: status.into(), title: area_name(x.area).into(), text: x.plain.clone() }
    };
    let all: Vec<_> = a.areas.iter().filter(|x| !x.plain.is_empty()).map(finding).collect();
    (!all.is_empty()).then(|| Section { title: "At a glance".into(), blocks: vec![Block::Findings(all)] })
}

fn usage_name(usage: Usage) -> &'static str {
    match usage {
        Usage::Office => "Office and productivity",
        Usage::Programming => "Programming",
        Usage::WebDevelopment => "Web development",
        Usage::AiMl => "AI and machine learning",
        Usage::Gaming => "Gaming",
        Usage::VideoEditing => "Video editing",
        Usage::Education => "General education",
        Usage::Everyday => "Everyday use",
    }
}

fn level_name(level: FitLevel) -> &'static str {
    match level {
        FitLevel::Recommended => "Good",
        FitLevel::Minimum => "Enough",
        FitLevel::Below => "Too little",
        FitLevel::Unknown => "Not known",
    }
}

/// Reports of older versions have neither of these.
fn measured(a: &Assessment) -> Vec<Section> {
    let mut out = vec![];
    if !a.results.is_empty() {
        let row = |r: &TestResult| {
            let result = match r.status {
                Status::Passed => "Good",
                Status::Warning => "Careful",
                Status::Critical => "Problem",
                Status::NotTested => "Not tested",
                _ => "Not known",
            };
            vec![r.title.clone(), r.found.clone(), r.expected.clone(), result.into()]
        };
        let table = Block::Table {
            columns: columns(&["Test", "This computer", "Should be", "Result"]),
            rows: a.results.iter().map(row).collect(),
        };
        out.push(Section { title: "Test results".into(), blocks: vec![table] });
    }
    if !a.uses.is_empty() {
        let row = |u: &UseFit| {
            let limits: Vec<_> = u.limits.iter().map(|l| format!("{}: {}", l.component, l.found)).collect();
            let limits = if limits.is_empty() { "None".into() } else { limits.join("\n") };
            vec![usage_name(u.usage).into(), level_name(u.level).into(), limits]
        };
        let table =
            Block::Table { columns: columns(&["Use", "Result", "Limited by"]), rows: a.uses.iter().map(row).collect() };
        out.push(Section { title: "What it is good for".into(), blocks: vec![table] });
    }
    out
}

fn claims(a: &Assessment) -> Option<Section> {
    let row = |c: &ClaimCheck| {
        let part = match c.part {
            UpgradePart::Memory => "Memory",
            UpgradePart::Storage => "SSD",
            UpgradePart::Graphics => "Graphics",
            UpgradePart::Processor => "Processor",
            UpgradePart::Battery => "Battery",
        };
        let result = match c.result {
            ClaimResult::Matches => "Matches",
            ClaimResult::Differs => "Different",
            ClaimResult::Unknown => "Not known",
        };
        vec![part.into(), cut(&c.claimed, 40), cut(&c.found, 70), result.into()]
    };
    let table = Block::Table {
        columns: columns(&["Part", "The seller says", "The computer reports", "Result"]),
        rows: a.claims.iter().map(row).collect(),
    };
    (!a.claims.is_empty()).then(|| Section { title: "What the seller said".into(), blocks: vec![table] })
}

fn verdict(a: &Assessment) -> VerdictView {
    let (tone, title) = match a.verdict {
        Verdict::NoConcernsFound => (Tone::Good, "No concerns found"),
        Verdict::CheckConcerns => (Tone::Warn, "Check these points"),
        Verdict::SeriousConcerns => (Tone::Bad, "Serious concerns"),
        Verdict::NotEnoughInformation => (Tone::Neutral, "Not enough information"),
    };
    VerdictView {
        tone,
        title: title.into(),
        headline: a.headline.clone(),
        score: a.score.map_or("None".into(), |s| format!("{s} / 100")),
        judged: format!("{}%", a.coverage_percent),
        disclaimer: a.disclaimer.clone(),
    }
}

fn summary(doc: &InspectionDocument) -> Section {
    let inv = &doc.inventory;
    let drives = show(&inv.storage, |s| {
        let list: Vec<_> = s
            .drives
            .iter()
            .map(|d| format!("{} {}", show(&d.capacity_bytes, |b| decimal(*b)), text(&d.model)))
            .collect();
        list.join("; ")
    });
    let battery = show(&inv.batteries, |all| {
        let list: Vec<_> =
            all.iter().map(|b| show(&b.health_percent, |h| format!("{h:.0}% of the original capacity"))).collect();
        if list.is_empty() { "No battery".into() } else { list.join("; ") }
    });
    let field = |r: Option<&Reading<String>>| r.map_or("Unavailable".into(), text);
    Section {
        title: "Summary".into(),
        blocks: vec![fields([
            ("Manufacturer", field(inv.system.get().map(|s| &s.manufacturer))),
            ("Model", field(inv.system.get().map(|s| &s.model))),
            ("Processor", field(inv.cpu.get().map(|c| &c.model))),
            ("Graphics", show(&inv.gpus, |g| g.iter().map(|g| g.model.as_str()).collect::<Vec<_>>().join("; "))),
            ("Memory", inv.memory.get().map_or("Unavailable".into(), |m| show(&m.installed_bytes, |b| gib(*b)))),
            ("Storage", drives),
            ("Battery", battery),
            ("Windows", show(&inv.os, |o| format!("{} {} ({})", text(&o.edition), text(&o.version), text(&o.build)))),
        ])],
    }
}

fn assessment(a: &Assessment, deal: Option<&Deal>) -> Vec<Section> {
    let mut out = vec![];
    if !a.risks.is_empty() {
        let finding = |r: &Risk| {
            let (tone, status) = status(r.status);
            let text = [&r.text, &r.meaning, &r.action].into_iter().filter(|t| !t.is_empty());
            let text = text.map(String::as_str).collect::<Vec<_>>().join("\n");
            Finding { tone, status: status.into(), title: r.title.clone(), text }
        };
        let blocks = vec![Block::Findings(a.risks.iter().map(finding).collect())];
        out.push(Section { title: "Possible risks".into(), blocks });
    }
    out.extend(claims(a));
    let mut blocks = vec![Block::Table {
        columns: columns(&["Area", "Share", "Judged", "Score", "Reasons for deductions"]),
        rows: a
            .areas
            .iter()
            .map(|x| {
                let reasons: Vec<_> = x.deductions.iter().map(|d| format!("−{} {}", d.points, d.reason)).collect();
                vec![
                    area_name(x.area).into(),
                    format!("{}%", x.weight),
                    format!("{:.0}%", x.evidence * 100.0),
                    x.score.map_or("Not judged".into(), |s| s.to_string()),
                    if reasons.is_empty() { "None".into() } else { reasons.join("\n") },
                ]
            })
            .collect(),
    }];
    blocks.push(Block::Text(
        "The score is the average of the areas, weighted by their share and by how much of them could be judged. \
         What was not checked costs no points."
            .into(),
    ));
    out.push(Section { title: "How the score is made".into(), blocks });
    if let Some(deal) = deal {
        let money = |v: Option<f64>| v.map_or("Not entered".into(), |v| format!("{v:.0} {}", deal.currency));
        let condition = match deal.condition {
            Condition::New => "New",
            Condition::Used => "Used",
            Condition::Refurbished => "Refurbished",
        };
        let warranty = match deal.warranty_months {
            None => "Not entered".into(),
            Some(0) => "None".into(),
            Some(m) => format!("{m} months"),
        };
        let mut blocks = vec![
            fields([
                ("Sold as", condition.into()),
                ("Intended use", usage_name(deal.usage).into()),
                ("Asking price", money(deal.price)),
                ("Usual local price", money(deal.reference_price)),
                ("Warranty", warranty),
            ]),
            Block::Text(a.price.text.clone()),
        ];
        if !a.fit.is_empty() {
            let rows = a.fit.iter().map(|f| {
                vec![
                    f.component.clone(),
                    f.found.clone(),
                    f.minimum.clone(),
                    f.recommended.clone(),
                    level_name(f.level).into(),
                ]
            });
            blocks.push(Block::Table {
                columns: columns(&["For this use", "Found", "At least", "Better", "Result"]),
                rows: rows.collect(),
            });
        }
        out.push(Section { title: "Offer and use".into(), blocks });
    }
    if !a.missing.is_empty() {
        out.push(Section { title: "Not checked or not known".into(), blocks: vec![Block::List(a.missing.clone())] });
    }
    if !a.questions.is_empty() {
        let blocks = vec![Block::List(a.questions.clone())];
        out.push(Section { title: "Ask the seller".into(), blocks });
    }
    out.push(Section { title: "Before you pay".into(), blocks: vec![Block::List(a.checklist.clone())] });
    let upgrades = a.upgrades.iter().map(|u| {
        let part = match u.part {
            UpgradePart::Memory => "Memory",
            UpgradePart::Storage => "Storage",
            UpgradePart::Graphics => "Graphics",
            UpgradePart::Processor => "Processor",
            UpgradePart::Battery => "Battery",
        };
        let outlook = match u.outlook {
            Outlook::Possible => "Possible",
            Outlook::Limited => "With limits",
            Outlook::NotPossible => "Not possible",
            Outlook::Unknown => "Not known",
        };
        vec![part.into(), outlook.into(), u.summary.clone()]
    });
    let table = Block::Table { columns: columns(&["Part", "Upgrade", "Details"]), rows: upgrades.collect() };
    out.push(Section { title: "Upgrade options".into(), blocks: vec![table] });
    out
}

fn diagnostics(doc: &InspectionDocument) -> Section {
    let findings = doc.diagnostics.iter().map(|d| {
        let (tone, status) = status(d.status);
        let facts: Vec<_> = d.facts.iter().map(|f| format!("{}: {}", f.label, f.value)).collect();
        let facts = if facts.is_empty() { String::new() } else { format!("\n{}.", facts.join(", ")) };
        let text = format!("{}{facts}\nLimits: {}", d.summary, d.limitations);
        Finding { tone, status: status.into(), title: d.title.clone(), text }
    });
    Section { title: "Diagnostics".into(), blocks: vec![Block::Findings(findings.collect())] }
}

fn physical(doc: &InspectionDocument) -> Section {
    let rows = PHYSICAL_ITEMS.iter().map(|(id, _)| {
        let check = doc.physical.iter().find(|c| c.id == *id);
        let status = match check.map(|c| c.status) {
            None | Some(PhysicalStatus::NotTested) => "Not tested",
            Some(PhysicalStatus::Passed) => "Good",
            Some(PhysicalStatus::Concern) => "Concern",
            Some(PhysicalStatus::Failed) => "Not working",
            Some(PhysicalStatus::NotApplicable) => "Not present",
        };
        let basis = match check.filter(|c| c.status != PhysicalStatus::NotTested).map(|c| c.basis) {
            None => "",
            Some(CheckBasis::Automated) => "Detected",
            Some(CheckBasis::UserConfirmed) => "Confirmed by a person",
        };
        vec![physical_title(id).into(), status.into(), basis.into(), check.map_or(String::new(), |c| c.note.clone())]
    });
    let table = Block::Table { columns: columns(&["Check", "Result", "Basis", "Note"]), rows: rows.collect() };
    Section { title: "Physical check".into(), blocks: vec![table] }
}

fn benchmarks(doc: &InspectionDocument) -> Section {
    let blocks = if doc.benchmarks.is_empty() {
        vec![Block::Text("No benchmark was run.".into())]
    } else {
        let rows = doc.benchmarks.iter().flat_map(|b| {
            b.metrics.iter().map(move |m| {
                let value = format!("{:.*} {}", usize::from(m.value < 100.0), m.value, m.unit);
                vec![m.label.clone(), value, b.config.clone(), b.suite_version.to_string()]
            })
        });
        vec![
            Block::Table { columns: columns(&["Test", "Result", "Settings", "Version"]), rows: rows.collect() },
            Block::Text("Compare results only when settings and version are the same.".into()),
        ]
    };
    Section { title: "Benchmarks".into(), blocks }
}

fn hardware(inv: &Inventory, attributes: bool) -> Vec<Section> {
    let mhz = |r: &Reading<u32>| show(r, |v| format!("{:.2} GHz", f64::from(*v) / 1000.0));
    let mut out = vec![
        section("Computer", &inv.system, |s| {
            vec![fields([
                ("Manufacturer", text(&s.manufacturer)),
                ("Model", text(&s.model)),
                ("Family", text(&s.family)),
                ("Serial number", text(&s.serial)),
                ("Computer name", text(&s.hostname)),
            ])]
        }),
        section("Processor", &inv.cpu, |c| {
            vec![fields([
                ("Model", text(&c.model)),
                ("Generation", text(&c.generation)),
                ("Architecture", text(&c.architecture)),
                ("Socket", text(&c.socket)),
                ("Cores", number(&c.physical_cores, "")),
                ("Threads", number(&c.logical_processors, "")),
                ("Base clock", mhz(&c.base_mhz)),
                ("Maximum clock", mhz(&c.max_mhz)),
                ("Level 2 cache", number(&c.l2_kb, "KB")),
                ("Level 3 cache", number(&c.l3_kb, "KB")),
                ("Virtualization supported", yes(&c.virtualization_supported)),
                ("Virtualization enabled", yes(&c.virtualization_enabled)),
                ("Instruction sets", show(&c.instruction_sets, |v| v.join(", "))),
            ])]
        }),
        section("Graphics", &inv.gpus, |gpus| {
            let mut blocks = vec![];
            for g in gpus {
                blocks.push(Block::Heading(g.model.clone()));
                blocks.push(fields([
                    ("Kind", show(&g.kind, |k| format!("{k:?}"))),
                    ("Dedicated memory", show(&g.dedicated_bytes, |b| gib(*b))),
                    ("Shared memory", show(&g.shared_bytes, |b| gib(*b))),
                    ("Driver version", text(&g.driver_version)),
                    ("Driver date", text(&g.driver_date)),
                ]));
            }
            blocks
        }),
        section("Memory", &inv.memory, |m| {
            let mut blocks = vec![fields([
                ("Installed", show(&m.installed_bytes, |b| gib(*b))),
                ("Usable by Windows", show(&m.usable_bytes, |b| gib(*b))),
                ("Slots", number(&m.slots_total, "")),
                ("Slots in use", number(&m.slots_populated, "")),
                ("Largest supported amount", show(&m.max_capacity_bytes, |b| gib(*b))),
            ])];
            if let Some(modules) = m.modules.get() {
                let row = |x: &MemoryModule| {
                    vec![
                        x.slot.clone(),
                        show(&x.capacity_bytes, |b| gib(*b)),
                        format!("{} {}", text(&x.memory_type), text(&x.form_factor)),
                        format!("{} / {}", number(&x.configured_mts, ""), number(&x.rated_mts, "MT/s")),
                        format!("{} {}", text(&x.manufacturer), text(&x.part_number)),
                        text(&x.serial),
                    ]
                };
                blocks.push(Block::Table {
                    columns: columns(&["Slot", "Size", "Type", "Speed set / rated", "Module", "Serial number"]),
                    rows: modules.iter().map(row).collect(),
                });
            }
            blocks
        }),
        section("Motherboard and firmware", &inv.board, |b| {
            vec![fields([
                ("Manufacturer", text(&b.manufacturer)),
                ("Product", text(&b.product)),
                ("Serial number", text(&b.serial)),
                ("Chipset", text(&b.chipset)),
                ("Firmware", format!("{} {}", text(&b.bios_vendor), text(&b.bios_version))),
                ("Firmware date", text(&b.bios_date)),
                ("UEFI", yes(&b.uefi)),
                ("Secure Boot", yes(&b.secure_boot)),
                ("TPM", text(&b.tpm_version)),
            ])]
        }),
        section("Storage", &inv.storage, |s| {
            let mut blocks = vec![];
            for d in &s.drives {
                blocks.push(Block::Heading(format!("Drive {}: {}", d.index, text(&d.model))));
                blocks.push(drive(d));
                let list = d.health.get().map(|h| h.attributes.as_slice()).unwrap_or_default();
                if attributes && !list.is_empty() {
                    let row = |a: &SmartAttribute| {
                        vec![
                            a.id.to_string(),
                            a.name.clone(),
                            a.current.to_string(),
                            a.worst.to_string(),
                            a.threshold.map_or("None".into(), |t| t.to_string()),
                            a.raw.to_string(),
                        ]
                    };
                    blocks.push(Block::Table {
                        columns: columns(&["Id", "SMART attribute", "Current", "Worst", "Threshold", "Raw"]),
                        rows: list.iter().map(row).collect(),
                    });
                }
            }
            let row = |v: &Volume| {
                let size = |r: &Reading<u64>| show(r, |b| gib(*b));
                vec![
                    v.mount.clone(),
                    show(&v.label, |l| if l.is_empty() { "None".into() } else { l.clone() }),
                    text(&v.file_system),
                    size(&v.total_bytes),
                    size(&v.free_bytes),
                ]
            };
            blocks.push(Block::Heading("Volumes".into()));
            blocks.push(Block::Table {
                columns: columns(&["Volume", "Label", "File system", "Size", "Free"]),
                rows: s.volumes.iter().map(row).collect(),
            });
            blocks
        }),
        section("Battery", &inv.batteries, |all| {
            if all.is_empty() {
                return vec![Block::Text("No battery is installed.".into())];
            }
            let wh = |r: &Reading<u32>| show(r, |v| format!("{:.1} Wh", f64::from(*v) / 1000.0));
            let one = |b: &BatteryInfo| {
                fields([
                    ("Model", format!("{} {}", text(&b.manufacturer), text(&b.model))),
                    ("Serial number", text(&b.serial)),
                    ("Capacity left", show(&b.health_percent, |h| format!("{h:.1}%"))),
                    ("Design capacity", wh(&b.design_mwh)),
                    ("Full charge capacity", wh(&b.full_charge_mwh)),
                    ("Charge cycles", number(&b.cycle_count, "")),
                    ("Chemistry", text(&b.chemistry)),
                ])
            };
            all.iter().map(one).collect()
        }),
        section("Displays", &inv.displays, |all| {
            let row = |d: &DisplayInfo| {
                vec![
                    text(&d.name),
                    format!("{} × {}", number(&d.width, ""), number(&d.height, "")),
                    show(&d.refresh_hz, |v| format!("{v:.0} Hz")),
                    show(&d.diagonal_inches, |v| format!("{v:.1} in")),
                    text(&d.connection),
                    yes(&d.hdr_supported),
                ]
            };
            vec![Block::Table {
                columns: columns(&["Display", "Resolution", "Refresh rate", "Size", "Connection", "HDR"]),
                rows: all.iter().map(row).collect(),
            }]
        }),
    ];
    out.push(section("Network", &inv.network, |all| {
        let list = |r: &Reading<Vec<String>>| show(r, |v| if v.is_empty() { "None".into() } else { v.join("\n") });
        let row = |n: &NetworkAdapter| {
            let speed = show(&n.link_bps, |b| format!("{} Mbps", b / 1_000_000));
            let addresses =
                if n.ipv4 == n.ipv6 { list(&n.ipv4) } else { format!("{}\n{}", list(&n.ipv4), list(&n.ipv6)) };
            let connected = if n.connected { "Yes" } else { "No" };
            vec![n.model.clone(), connected.into(), speed, text(&n.mac), addresses]
        };
        vec![Block::Table {
            columns: columns(&["Adapter", "Connected", "Speed", "MAC address", "IP addresses"]),
            rows: all.iter().map(row).collect(),
        }]
    }));
    out.push(section("Windows", &inv.os, |o| {
        vec![fields([
            ("Edition", text(&o.edition)),
            ("Version", text(&o.version)),
            ("Build", text(&o.build)),
            ("Installed on", show(&o.installed_at, |d| date(d, Language::En))),
        ])]
    }));
    out
}

fn drive(d: &Drive) -> Block {
    let mut rows = vec![
        ("Capacity", show(&d.capacity_bytes, |b| decimal(*b))),
        ("Interface", text(&d.interface)),
        ("Firmware", text(&d.firmware)),
        ("Serial number", text(&d.serial)),
    ];
    match &d.health {
        Reading::Available { value: h, .. } => {
            let verdict =
                show(&h.self_assessment_ok, |ok| if *ok { "No failure predicted" } else { "Failure predicted" }.into());
            rows.extend([
                ("Drive's own verdict", verdict),
                ("Temperature", number(&h.temperature_c, "°C")),
                ("Power-on time", number(&h.power_on_hours, "hours")),
                ("Power cycles", number(&h.power_cycles, "")),
                ("Written in total", show(&h.host_writes_bytes, |b| decimal(*b))),
                ("Rated life used", show(&h.percentage_used, |p| format!("{p}%"))),
            ]);
        }
        missing => {
            let why = missing.reason().unwrap_or_default();
            rows.push(("Health data", format!("{}: {why}", show(missing, |_| String::new()))));
        }
    }
    Block::Fields(rows.into_iter().map(|(a, b)| (a.into(), b)).collect())
}

#[cfg(test)]
mod tests {
    use super::super::tests::sample;
    use super::*;
    use crate::fixtures;

    #[test]
    fn contains_what_the_specification_asks_for() {
        let doc = sample(fixtures::laptop());
        let view = build(doc.clone(), &ReportPreferences::default(), ReportDetail::Full, Language::En);
        let titles: Vec<_> = view.sections.iter().map(|s| s.title.as_str()).collect();
        for title in
            ["Summary", "Diagnostics", "Physical check", "Benchmarks", "Notes of the inspector", "Processor", "Storage"]
        {
            assert!(titles.contains(&title), "{title} is missing");
        }
        assert!(view.verdict.is_some() && !view.app_version.is_empty() && view.created.contains("20"));
        let without = ReportPreferences { include_benchmarks: false, ..Default::default() };
        assert!(
            build(doc, &without, ReportDetail::Full, Language::En).sections.iter().all(|s| s.title != "Benchmarks")
        );
    }

    #[test]
    fn tables_are_rectangular_and_missing_values_are_named() {
        for inventory in [fixtures::laptop(), fixtures::desktop(), fixtures::minimal()] {
            for section in
                build(sample(inventory), &ReportPreferences::default(), ReportDetail::Full, Language::En).sections
            {
                assert!(!section.blocks.is_empty(), "{}", section.title);
                for block in section.blocks {
                    match block {
                        Block::Table { columns, rows } => assert!(rows.iter().all(|r| r.len() == columns.len())),
                        Block::Fields(rows) => assert!(rows.iter().all(|(_, v)| !v.trim().is_empty()), "{rows:?}"),
                        _ => {}
                    }
                }
            }
        }
    }

    #[test]
    fn sizes() {
        assert_eq!(decimal(2_000_398_934_016), "2 TB");
        assert_eq!(decimal(512_110_190_592), "512 GB");
        assert_eq!(gib(17_179_869_184), "16 GB");
        assert_eq!(gib(6_871_947_674), "6.4 GB");
    }
}
