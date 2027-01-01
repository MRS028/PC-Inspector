//! Bangla for the texts that the core makes. Inspections are always stored and exported as JSON in English, so they
//! can be compared and read everywhere; texts are translated only when they are shown.
//!
//! `data/bn.json` maps an English template to its translation. `{}` stands for a value in the English text, and
//! `{0}`, `{1}` for the same values in the translation. A text without an entry stays English and is never dropped.
//! A test reads the source files and fails when a text has no entry.

use crate::model::*;
use crate::settings::Language;
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::OnceLock;

struct Template {
    /// The fixed parts of the English text, with a value between each two of them.
    parts: Vec<String>,
    translation: String,
}

fn catalogue() -> &'static [Template] {
    static CATALOGUE: OnceLock<Vec<Template>> = OnceLock::new();
    CATALOGUE.get_or_init(|| {
        // Checked by a test, so a mistake cannot reach a release.
        let entries: BTreeMap<String, String> =
            serde_json::from_str(include_str!("../data/bn.json")).unwrap_or_default();
        let mut all: Vec<Template> = entries
            .into_iter()
            .map(|(english, translation)| Template {
                parts: english.split("{}").map(String::from).collect(),
                translation,
            })
            .collect();
        // The template with the most fixed text describes a sentence best.
        all.sort_by_key(|t| std::cmp::Reverse(t.parts.iter().map(String::len).sum::<usize>()));
        all
    })
}

impl Template {
    /// The values, when the text has this form.
    fn values<'a>(&self, text: &'a str) -> Option<Vec<&'a str>> {
        let (first, others) = self.parts.split_first()?;
        let mut rest = text.strip_prefix(first.as_str())?;
        let Some((last, middle)) = others.split_last() else {
            return rest.is_empty().then(Vec::new);
        };
        let mut values = vec![];
        for part in middle {
            let (value, after) = rest.split_once(part.as_str())?;
            values.push(value);
            rest = after;
        }
        values.push(rest.strip_suffix(last.as_str())?);
        // A short ending is a unit, such as "{} hours". It belongs to one number and not to a whole sentence.
        let unit = first.is_empty() && self.parts.len() == 2 && last.len() <= 12;
        values.iter().all(|v| !v.is_empty() && !(unit && v.contains(' '))).then_some(values)
    }
}

pub fn text(language: Language, english: &str) -> String {
    if language == Language::En || english.is_empty() {
        return english.into();
    }
    if let Some(found) = whole(english) {
        return found;
    }
    // Lists that were joined, such as several signs of wear of one drive.
    if english.contains(", ") {
        return english
            .split(", ")
            .map(|part| whole(part).unwrap_or_else(|| part.into()))
            .collect::<Vec<_>>()
            .join(", ");
    }
    english.into()
}

fn whole(english: &str) -> Option<String> {
    catalogue().iter().find_map(|t| {
        let values = t.values(english)?;
        let mut out = String::new();
        let mut rest = t.translation.as_str();
        // Values are inserted once and never read as templates themselves.
        while let Some((before, after)) = rest.split_once('{') {
            let (index, after) = after.split_once('}')?;
            out.push_str(before);
            out.push_str(&text(Language::Bn, values.get(index.parse::<usize>().ok()?)?));
            rest = after;
        }
        out.push_str(rest);
        Some(out)
    })
}

/// For texts that are fixed in the program.
pub fn word(language: Language, english: &'static str) -> &'static str {
    if language == Language::En {
        return english;
    }
    let same = |t: &&Template| matches!(t.parts.as_slice(), [only] if only == english);
    catalogue().iter().find(same).map_or(english, |t| &t.translation)
}

fn change(language: Language, text_: &mut String) {
    *text_ = text(language, text_);
}

pub fn diagnostics(language: Language, mut all: Vec<DiagnosticResult>) -> Vec<DiagnosticResult> {
    for d in &mut all {
        for t in [&mut d.title, &mut d.summary, &mut d.limitations] {
            change(language, t);
        }
        for f in &mut d.facts {
            change(language, &mut f.label);
            change(language, &mut f.value);
        }
    }
    all
}

pub fn upgrades(language: Language, mut all: Vec<UpgradeAdvice>) -> Vec<UpgradeAdvice> {
    for u in &mut all {
        change(language, &mut u.summary);
        u.cautions.iter_mut().for_each(|c| change(language, c));
        for e in &mut u.evidence {
            change(language, &mut e.text);
            change(language, &mut e.source);
        }
    }
    all
}

fn assessment(language: Language, a: &mut Assessment) {
    let t = |s: &mut String| change(language, s);
    t(&mut a.headline);
    t(&mut a.disclaimer);
    t(&mut a.price.text);
    for area in &mut a.areas {
        t(&mut area.basis);
        t(&mut area.plain);
        area.deductions.iter_mut().for_each(|d| t(&mut d.reason));
    }
    for f in &mut a.fit {
        [&mut f.component, &mut f.found, &mut f.minimum, &mut f.recommended].into_iter().for_each(t);
    }
    a.claims.iter_mut().for_each(|c| t(&mut c.found));
    for r in &mut a.results {
        [&mut r.title, &mut r.found, &mut r.expected].into_iter().for_each(t);
    }
    for f in a.uses.iter_mut().flat_map(|u| &mut u.limits) {
        [&mut f.component, &mut f.found, &mut f.minimum, &mut f.recommended].into_iter().for_each(t);
    }
    for r in &mut a.risks {
        [&mut r.title, &mut r.text, &mut r.meaning, &mut r.action].into_iter().for_each(t);
    }
    for list in [&mut a.questions, &mut a.missing, &mut a.checklist, &mut a.performance] {
        list.iter_mut().for_each(t);
    }
    a.upgrades = upgrades(language, std::mem::take(&mut a.upgrades));
}

/// Notes, labels and measured benchmark runs stay as they are.
pub fn document(language: Language, mut doc: InspectionDocument) -> InspectionDocument {
    if language == Language::En {
        return doc;
    }
    doc.diagnostics = diagnostics(language, doc.diagnostics);
    if let Some(a) = &mut doc.assessment {
        assessment(language, a);
    }
    doc.inventory = inventory(language, doc.inventory);
    doc
}

/// The reasons for missing values. The values themselves are not touched.
pub fn inventory(language: Language, inventory: Inventory) -> Inventory {
    fn walk(language: Language, value: &mut Value) {
        match value {
            Value::Object(map) => {
                if map.contains_key("state")
                    && let Some(Value::String(reason)) = map.get_mut("reason")
                {
                    change(language, reason);
                }
                map.values_mut().for_each(|v| walk(language, v));
            }
            Value::Array(items) => items.iter_mut().for_each(|v| walk(language, v)),
            _ => {}
        }
    }
    if language == Language::En {
        return inventory;
    }
    let Ok(mut value) = serde_json::to_value(&inventory) else { return inventory };
    walk(language, &mut value);
    serde_json::from_value(value).unwrap_or(inventory)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{diagnostics as rules, document as documents, fixtures};
    use std::fs;
    use std::path::Path;

    /// Names, units and formats that are the same in Bangla, and texts that are never shown on their own.
    const SAME: [&str; 23] = [
        "Basic Display",
        "Basic Render",
        "GB",
        "KB",
        "MT/s",
        "MB/s",
        "IOPS",
        // Part of the configuration of a speed test.
        " on",
        "LPDDR",
        "M.2 socket 2",
        "M.2 socket 3",
        "PCI Express",
        "BGA",
        "FCBGA",
        "UEFI",
        "Secure Boot",
        "TPM",
        "HDR",
        "Id",
        "%-d %B %Y, %H:%M (UTC%:z)",
        "%d-%m-%Y, %H:%M (UTC%:z)",
        // Part of the motherboard line, which has an entry of its own.
        ", BIOS {}",
        "to be filled by o.e.m.",
    ];

    /// The string literals of a source file before its tests, with every placeholder written as `{}`.
    fn literals(source: &str) -> Vec<String> {
        let source = source.split("#[cfg(test)]\nmod tests").next().unwrap();
        let code: Vec<&str> = source.lines().filter(|l| !l.trim_start().starts_with("//")).collect();
        let code = code.join("\n").replace("'\"'", "' '");
        let mut out = vec![];
        let mut chars = code.chars().peekable();
        while let Some(c) = chars.next() {
            if c != '"' {
                continue;
            }
            let mut text = String::new();
            while let Some(c) = chars.next() {
                match c {
                    '"' => break,
                    '\\' => match chars.next() {
                        Some('n') => text.push('\n'),
                        Some('\n') => while chars.next_if(|c| c.is_whitespace()).is_some() {},
                        Some(other) => text.push(other),
                        None => {}
                    },
                    '{' => {
                        while chars.next().is_some_and(|c| c != '}') {}
                        if !text.ends_with("{}") {
                            text.push_str("{}");
                        }
                    }
                    c => text.push(c),
                }
            }
            out.extend(text.lines().map(|l| l.trim_end().to_owned()));
        }
        out
    }

    fn has_entry(english: &str) -> bool {
        let parts: Vec<&str> = english.split("{}").collect();
        catalogue().iter().any(|t| t.parts == parts)
    }

    #[test]
    fn every_text_of_the_core_has_a_translation() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let read = |path: &Path| fs::read_to_string(path).unwrap().replace("\r\n", "\n");
        let mut missing = vec![];
        for file in ["diagnostics", "assessment", "explain", "claims", "results", "upgrade", "report/view"] {
            for text in literals(&read(&folder.join(format!("{file}.rs")))) {
                let letters = text.replace("{}", "").chars().filter(char::is_ascii_alphabetic).count();
                let shown = text.contains(' ') || text.starts_with(|c: char| c.is_ascii_uppercase());
                if letters >= 2 && shown && !SAME.contains(&text.as_str()) && !has_entry(&text) {
                    missing.push(text);
                }
            }
        }
        // Collectors: whole sentences are reasons for missing values.
        for part in ["hardware", "parse"] {
            for entry in fs::read_dir(folder.join(part)).unwrap() {
                let path = entry.unwrap().path();
                // Its texts are error messages, which stay English like those of Windows.
                if path.ends_with("actions.rs") {
                    continue;
                }
                let sentence = |t: &String| t.ends_with('.') && t.matches(' ').count() >= 2;
                let all = literals(&read(&path)).into_iter().filter(sentence);
                missing.extend(all.filter(|t| !SAME.contains(&t.as_str()) && !has_entry(t)));
            }
        }
        for p in crate::upgrade::platform_texts() {
            if !has_entry(&p) {
                missing.push(p);
            }
        }
        assert!(missing.is_empty(), "add these to data/bn.json: {missing:#?}");
    }

    #[test]
    fn translations_use_every_value_once() {
        assert!(catalogue().len() > 500, "the catalogue is not readable");
        for t in catalogue() {
            let mut found: Vec<usize> =
                t.translation.split('{').skip(1).map(|p| p.split('}').next().unwrap().parse().unwrap()).collect();
            found.sort_unstable();
            assert_eq!(found, (0..t.parts.len() - 1).collect::<Vec<_>>(), "{}", t.translation);
        }
    }

    #[test]
    fn values_and_lists_inside_a_sentence() {
        let bn = |s| text(Language::Bn, s);
        assert_eq!(bn("87% of the original capacity is left."), "নতুন অবস্থার 87% ধারণক্ষমতা আছে।");
        assert_eq!(
            bn("Needs attention: 12 damaged sector(s) have been replaced, it has run for 50000 hours."),
            "নজর দেওয়া দরকার: 12টি নষ্ট সেক্টর বদলানো হয়েছে, 50000 ঘণ্টা চলেছে।"
        );
        assert_eq!(bn("Drive health: Samsung SSD 980"), "ড্রাইভের হেলথ: Samsung SSD 980");
        assert_eq!(bn("1000 MB/s or more"), "1000 MB/s বা বেশি");
        assert_eq!(bn("Unexpected shutdowns in 30 days"), "গত 30 দিনে হঠাৎ বন্ধ হওয়া");
        assert_eq!(bn("Something nobody translated"), "Something nobody translated");
        assert_eq!(bn("A {0} from outside"), "A {0} from outside");
        assert_eq!(text(Language::En, "Memory"), "Memory");
    }

    #[test]
    fn whole_documents_are_in_bangla_and_their_facts_stay() {
        let bangla = |s: &str| s.chars().any(|c| ('\u{980}'..='\u{9ff}').contains(&c));
        for inv in [fixtures::laptop(), fixtures::desktop(), fixtures::minimal()] {
            let input = InspectionInput { notes: "Good".into(), label: "Memory".into(), ..Default::default() };
            let results = rules::evaluate(&inv, Some(&LiveSample::default()));
            let doc = documents::build(inv, results, vec![], input).unwrap();
            assert_eq!(document(Language::En, doc.clone()), doc);
            let bn = document(Language::Bn, doc.clone());
            assert_eq!((bn.notes.as_str(), bn.label.as_str()), ("Good", "Memory"));
            for d in &bn.diagnostics {
                for t in [&d.title, &d.summary, &d.limitations] {
                    // Reasons in fixtures are not texts of the program.
                    assert!(bangla(t) || t.contains("ixture") || t.contains("test"), "{t}");
                }
            }
            let (a, b) = (doc.assessment.unwrap(), bn.assessment.unwrap());
            assert_eq!((a.score, a.verdict, a.coverage_percent), (b.score, b.verdict, b.coverage_percent));
            for t in b.questions.iter().chain(&b.checklist).chain(b.risks.iter().map(|r| &r.meaning)) {
                assert!(bangla(t), "{t}");
            }
            let name = |i: &Inventory| i.cpu.get().map(|c| c.model.get().cloned());
            assert_eq!(name(&bn.inventory), name(&doc.inventory));
        }
    }
}
