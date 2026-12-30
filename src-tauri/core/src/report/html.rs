//! One file without scripts or links to other files, so it opens offline in any browser.

use super::view::{Block, Tone, View};
use std::fmt::Write;

const STYLE: &str = include_str!("report.css");

/// Replaces every character with a meaning in HTML. All text of a report goes through here.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            '\n' => out.push_str("<br>"),
            c => out.push(c),
        }
    }
    out
}

fn class(tone: Tone) -> &'static str {
    match tone {
        Tone::Good => "good",
        Tone::Warn => "warn",
        Tone::Bad => "bad",
        Tone::Neutral => "neutral",
    }
}

// Writing to a string cannot fail.
macro_rules! put { ($out:expr, $($arg:tt)*) => { { let _ = write!($out, $($arg)*); } } }

pub fn render(view: &View) -> String {
    let e = escape;
    let mut out = String::new();
    put!(
        out,
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'\">\
         <meta name=\"viewport\" content=\"width=device-width\"><title>{}</title><style>{STYLE}</style></head><body><main>",
        e(&view.title)
    );
    put!(
        out,
        "<header><p class=\"brand\">PC inspection report</p><h1>{}</h1><p>{}</p><p>{}</p>",
        e(&view.title),
        e(&view.device),
        e(&view.created)
    );
    if !view.business.is_empty() || !view.inspector.is_empty() {
        let by: Vec<_> =
            [&view.inspector, &view.business].into_iter().filter(|s| !s.is_empty()).map(|s| e(s)).collect();
        put!(out, "<p>Inspected by {}</p>", by.join(", "));
    }
    out.push_str("</header>");
    if let Some(v) = &view.verdict {
        put!(
            out,
            "<section class=\"verdict {}\"><div><h2>{}</h2><p>{}</p></div><dl><div><dt>Score</dt><dd>{}</dd></div>\
             <div><dt>Judged</dt><dd>{}</dd></div></dl><p class=\"small\">{}</p></section>",
            class(v.tone),
            e(v.title),
            e(&v.headline),
            e(&v.score),
            e(&v.judged),
            e(&v.disclaimer)
        );
    }
    for section in &view.sections {
        put!(out, "<section><h2>{}</h2>", e(&section.title));
        for block in &section.blocks {
            render_block(&mut out, block);
        }
        out.push_str("</section>");
    }
    put!(
        out,
        "<footer><p>{}</p><p>Made offline with PC Inspect {}</p></footer></main></body></html>",
        e(&view.privacy),
        e(&view.app_version)
    );
    out
}

fn render_block(out: &mut String, block: &Block) {
    let e = escape;
    match block {
        Block::Heading(text) => put!(out, "<h3>{}</h3>", e(text)),
        Block::Text(text) => put!(out, "<p>{}</p>", e(text)),
        Block::Fields(rows) => {
            out.push_str("<dl class=\"fields\">");
            for (label, value) in rows {
                put!(out, "<div><dt>{}</dt><dd>{}</dd></div>", e(label), e(value));
            }
            out.push_str("</dl>");
        }
        Block::List(items) => {
            out.push_str("<ul>");
            for item in items {
                put!(out, "<li>{}</li>", e(item));
            }
            out.push_str("</ul>");
        }
        Block::Table { columns, rows } => {
            out.push_str("<div class=\"scroll\"><table><thead><tr>");
            for column in columns {
                put!(out, "<th>{}</th>", e(column));
            }
            out.push_str("</tr></thead><tbody>");
            for row in rows {
                out.push_str("<tr>");
                for cell in row {
                    put!(out, "<td>{}</td>", e(cell));
                }
                out.push_str("</tr>");
            }
            out.push_str("</tbody></table></div>");
        }
        Block::Findings(findings) => {
            out.push_str("<ul class=\"findings\">");
            for f in findings {
                put!(
                    out,
                    "<li><span class=\"tag {}\">{}</span><div><strong>{}</strong><p>{}</p></div></li>",
                    class(f.tone),
                    e(f.status),
                    e(&f.title),
                    e(&f.text)
                );
            }
            out.push_str("</ul>");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{tests::sample, view};
    use super::*;
    use crate::fixtures;
    use crate::settings::ReportPreferences;

    #[test]
    fn text_is_escaped_and_nothing_is_loaded() {
        let preferences = ReportPreferences { business_name: "A \"<b>\" shop".into(), ..Default::default() };
        let html = render(&view::build(&sample(fixtures::laptop()), &preferences));
        assert!(!html.contains("<script") && !html.contains("<b>"));
        assert!(html.contains("&lt;script&gt;") && html.contains("Shop &lt;laptop&gt; &amp; #1"));
        assert!(html.contains("বাংলা নোট"));
        for loader in [" src=", "@import", "url(", "<link"] {
            assert!(!html.contains(loader), "{loader}");
        }
        assert_eq!(html.matches("<section").count(), html.matches("</section>").count());
    }
}
