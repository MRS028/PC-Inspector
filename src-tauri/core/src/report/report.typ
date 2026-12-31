// Layout of the PDF report. All content comes from data.json, which is inserted as plain text.
#let data = json("data.json")
#let ink = rgb("#16242c")
#let muted = rgb("#566771")
#let line-color = rgb("#d5dee3")
#let accent = rgb("#0f5f8c")
#let tones = (
  good: (text: rgb("#1b7a4b"), fill: rgb("#e8f5ee"), line: rgb("#9fd0b6")),
  warn: (text: rgb("#8a5a00"), fill: rgb("#fdf1d8"), line: rgb("#e3bf71")),
  bad: (text: rgb("#b3261e"), fill: rgb("#fdeae8"), line: rgb("#eba9a4")),
  neutral: (text: muted, fill: rgb("#eef2f4"), line: line-color),
)

#set document(title: data.title, author: ())
#set text(font: ("Noto Sans", "Noto Sans Bengali"), size: 9pt, fill: ink, lang: data.language)
#set par(leading: 0.6em, spacing: 0.7em)
#set page(
  paper: "a4",
  margin: if data.compact { (x: 18mm, top: 12mm, bottom: 14mm) } else { (x: 18mm, top: 20mm, bottom: 20mm) },
  header: context if counter(page).get().first() > 1 {
    set text(size: 8pt, fill: muted)
    grid(columns: (1fr, auto), data.title, data.created)
  },
  footer: context {
    set text(size: 8pt, fill: muted)
    grid(
      columns: (1fr, auto),
      data.labels.made_with + " " + data.app_version,
      [#data.labels.page #counter(page).display() / #counter(page).final().first()],
    )
  },
)

#show heading.where(level: 1): it => block(above: 0pt, below: 8pt, text(size: if data.compact { 16pt } else { 21pt }, weight: "semibold", it.body))
#show heading.where(level: 2): it => block(above: if data.compact { 11pt } else { 18pt }, below: if data.compact { 5pt } else { 8pt }, sticky: true, text(size: 12.5pt, weight: "semibold", fill: accent, it.body))
#show heading.where(level: 3): it => block(above: 12pt, below: 6pt, sticky: true, text(size: 10pt, weight: "semibold", it.body))

#let tag(tone, body) = box(
  fill: tones.at(tone).fill,
  inset: (x: 5pt, y: 2.5pt),
  radius: 3pt,
  text(size: 8pt, weight: "semibold", fill: tones.at(tone).text, body),
)

// Long identifiers may break inside instead of leaving their column.
#let soft(value) = value.replace(regex("\\S{16,}"), word => word.text.replace(regex(".{8}"), m => m.text + "\u{200b}"))

#let fields(rows) = grid(
  columns: (1fr, 1fr),
  column-gutter: 22pt,
  ..rows.map(row => block(width: 100%, stroke: (bottom: 0.5pt + line-color), inset: (y: 4pt), grid(
    columns: (auto, 1fr),
    column-gutter: 10pt,
    text(fill: muted, row.at(0)),
    align(right, text(weight: "semibold", soft(row.at(1)))),
  )))
)

// Bengali letters take several bytes, so characters are counted and not bytes.
#let letters(text) = text.clusters().len()

// A column is as wide as its longest text demands, within limits.
#let widths(content) = range(content.columns.len()).map(i => {
  let longest = calc.max(letters(content.columns.at(i)), ..content.rows.map(r => calc.min(letters(r.at(i)), 46)))
  calc.max(longest, 6) * 1fr
})

#let render(block-data) = {
  let content = block-data.content
  if block-data.kind == "heading" { heading(level: 3, content) }
  if block-data.kind == "text" { par(content) }
  if block-data.kind == "fields" { fields(content) }
  if block-data.kind == "list" { list(marker: text(fill: accent, "•"), spacing: 6pt, ..content) }
  if block-data.kind == "table" {
    set text(size: 8.5pt)
    table(
      columns: widths(content),
      stroke: (x, y) => (bottom: 0.5pt + line-color),
      inset: (left: 0pt, right: 8pt, y: 4.5pt),
      table.header(..content.columns.map(c => text(fill: muted, weight: "semibold", c))),
      ..content.rows.flatten().map(soft),
    )
  }
  if block-data.kind == "findings" {
    for f in content {
      block(breakable: false, width: 100%, stroke: (bottom: 0.5pt + line-color), inset: (y: if data.compact { 3.5pt } else { 5pt }), spacing: 0pt, grid(
        columns: (62pt, 1fr),
        column-gutter: 8pt,
        tag(f.tone, f.status),
        {
          text(weight: "semibold", f.title)
          linebreak()
          text(fill: muted, f.text)
        },
      ))
    }
    v(6pt, weak: true)
  }
}

#block(width: 100%, below: 16pt, stroke: (bottom: 2pt + accent), inset: (bottom: 10pt), {
  text(fill: accent, weight: "semibold", data.labels.report)
  v(9pt, weak: true)
  heading(level: 1, data.title)
  set text(fill: muted)
  if data.device != data.title { data.device; linebreak() }
  data.created
  if data.by != "" { linebreak(); data.by }
})

#if data.verdict != none {
  let verdict = data.verdict
  let tone = tones.at(verdict.tone)
  block(width: 100%, fill: tone.fill, stroke: 0.8pt + tone.line, radius: 5pt, inset: 12pt, {
    grid(
      columns: (1fr, auto, auto),
      column-gutter: 20pt,
      {
        text(size: 14pt, weight: "semibold", verdict.title)
        linebreak()
        verdict.headline
      },
      ..((data.labels.score, verdict.score), (data.labels.judged, verdict.judged)).map(((label, value)) => align(right, {
        text(size: 8pt, fill: muted, label)
        linebreak()
        text(size: 13pt, weight: "semibold", value)
      })),
    )
    v(6pt)
    text(size: 8pt, verdict.disclaimer)
  })
}

#for section in data.sections {
  heading(level: 2, section.title)
  for item in section.blocks { render(item) }
}

#v(if data.compact { 6pt } else { 14pt })
#text(size: 8pt, fill: muted, data.privacy)
