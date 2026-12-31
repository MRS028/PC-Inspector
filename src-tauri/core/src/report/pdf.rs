//! PDF through the Typst library: real text, selectable and searchable, with correct Bengali shaping.
//! The template can read two virtual files only. It has no access to the disk or the network.

use super::view::View;
use crate::error::{CoreError, Result};
use typst::diag::{FileError, FileResult, SourceDiagnostic};
use typst::foundations::{Bytes, Datetime, Duration, Smart};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_layout::PagedDocument;
use typst_pdf::PdfOptions;

const FONTS: [&[u8]; 4] = [
    include_bytes!("../../assets/fonts/NotoSans-Regular.ttf"),
    include_bytes!("../../assets/fonts/NotoSans-SemiBold.ttf"),
    include_bytes!("../../assets/fonts/NotoSansBengali-Regular.ttf"),
    include_bytes!("../../assets/fonts/NotoSansBengali-SemiBold.ttf"),
];

struct Sandbox {
    library: LazyHash<Library>,
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
    template: Source,
    data_id: FileId,
    data: Bytes,
}

impl World for Sandbox {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }
    fn book(&self) -> &LazyHash<FontBook> {
        &self.book
    }
    fn main(&self) -> FileId {
        self.template.id()
    }
    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.template.id() { Ok(self.template.clone()) } else { Err(FileError::AccessDenied) }
    }
    fn file(&self, id: FileId) -> FileResult<Bytes> {
        if id == self.data_id { Ok(self.data.clone()) } else { Err(FileError::AccessDenied) }
    }
    fn font(&self, index: usize) -> Option<Font> {
        self.fonts.get(index).cloned()
    }
    fn today(&self, _: Option<Duration>) -> Option<Datetime> {
        None
    }
}

fn failed(errors: impl IntoIterator<Item = SourceDiagnostic>) -> CoreError {
    let text: Vec<_> = errors.into_iter().map(|e| e.message.to_string()).collect();
    CoreError::Internal(format!("The PDF could not be made: {}", text.join("; ")))
}

pub fn render(view: &View) -> Result<Vec<u8>> {
    pages(view).map(|(file, _)| file)
}

/// The file and its number of pages.
fn pages(view: &View) -> Result<(Vec<u8>, usize)> {
    let id = |name: &str| {
        VirtualPath::new(name)
            .map(|path| RootedPath::new(VirtualRoot::Project, path).intern())
            .map_err(|_| CoreError::Internal("Invalid template name.".into()))
    };
    let fonts: Vec<Font> = FONTS.iter().filter_map(|data| Font::new(Bytes::new(*data), 0)).collect();
    let world = Sandbox {
        library: LazyHash::new(Library::default()),
        book: LazyHash::new(FontBook::from_fonts(&fonts)),
        fonts,
        template: Source::new(id("report.typ")?, include_str!("report.typ").into()),
        data_id: id("data.json")?,
        data: Bytes::new(serde_json::to_vec(view)?),
    };
    let result = typst::compile::<PagedDocument>(&world);
    for warning in &result.warnings {
        tracing::warn!(message = %warning.message, "report template");
    }
    let document = result.output.map_err(failed)?;
    let options = PdfOptions { creator: Smart::Custom(Some("PC Inspect".into())), ..Default::default() };
    let file = typst_pdf::pdf(&document, &options).map_err(failed);
    // Typst keeps intermediate results for repeated runs. Reports are rare, so the memory is returned.
    comemo::evict(0);
    Ok((file?, document.pages().len()))
}

#[cfg(test)]
mod tests {
    use super::super::{ReportDetail, tests::sample, view};
    use crate::fixtures;
    use crate::settings::{Language, ReportPreferences};

    #[test]
    fn makes_a_pdf_for_every_kind_of_computer() {
        for (name, inventory) in
            [("laptop", fixtures::laptop()), ("desktop", fixtures::desktop()), ("minimal", fixtures::minimal())]
        {
            for (language, code) in [(Language::En, "en"), (Language::Bn, "bn")] {
                for detail in [ReportDetail::Summary, ReportDetail::Full] {
                    let preferences = ReportPreferences { business_name: "Shop".into(), ..Default::default() };
                    let view = view::build(sample(inventory.clone()), &preferences, detail, language);
                    let (pdf, pages) = super::pages(&view).unwrap();
                    assert!(pdf.starts_with(b"%PDF-1.") && pdf.len() > 10_000);
                    assert!(detail == ReportDetail::Full || pages == 1, "{name} {code}: {pages} pages");
                    if let Ok(dir) = std::env::var("REPORT_DIR") {
                        std::fs::write(format!("{dir}/{name}-{code}-{detail:?}.pdf"), pdf).unwrap();
                    }
                }
            }
        }
    }

    #[test]
    fn the_short_report_stays_on_one_page() {
        use crate::model::*;
        let physical = crate::assessment::PHYSICAL_ITEMS.map(|(id, _)| PhysicalCheck {
            id: id.into(),
            status: PhysicalStatus::Failed,
            basis: CheckBasis::UserConfirmed,
            note: "A long note about this part ".repeat(10),
            at: String::new(),
        });
        let deal = Deal {
            condition: Condition::New,
            usage: Usage::AiMl,
            price: Some(1.0),
            reference_price: Some(99_000.0),
            currency: "BDT".into(),
            warranty_months: Some(0),
            claims: Claims {
                processor: "Intel Core i9 14900HX 14th generation, the fastest one there is, really".into(),
                memory_gb: Some(64),
                ssd_gb: Some(4000),
                graphics: "NVIDIA GeForce RTX 4090 Laptop GPU with 16 GB of its own memory".into(),
            },
        };
        for inventory in [fixtures::laptop(), fixtures::desktop()] {
            let results = crate::diagnostics::evaluate(&inventory, None);
            let input = InspectionInput {
                label: "A long name for this inspection, as long as the field allows. ".repeat(2),
                deal: Some(deal.clone()),
                physical: physical.to_vec(),
                notes: "x".repeat(5000),
            };
            let doc = crate::document::build(inventory, results, vec![], input).unwrap();
            for language in [Language::En, Language::Bn] {
                let view = view::build(doc.clone(), &ReportPreferences::default(), ReportDetail::Summary, language);
                let (pdf, pages) = super::pages(&view).unwrap();
                if let Ok(dir) = std::env::var("REPORT_DIR") {
                    std::fs::write(format!("{dir}/longest-{}.pdf", view.language), pdf).unwrap();
                }
                assert_eq!(pages, 1);
            }
        }
    }

    #[test]
    fn all_fonts_load() {
        assert!(
            super::FONTS.iter().all(|data| typst::text::Font::new(typst::foundations::Bytes::new(*data), 0).is_some())
        );
    }
}
