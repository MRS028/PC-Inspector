//! Builds an inspection document from a saved inventory and, optionally, user input:
//! `cargo run -p inspect-core --example evaluate -- inventory.json [input.json [bn]]`.
//! With `bn` the texts are in Bangla, as the interface receives them.

use inspect_core::settings::Language;
use inspect_core::{diagnostics, document, locale, upgrade};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let inventory = serde_json::from_str(&std::fs::read_to_string(args.next().ok_or("inventory file missing")?)?)?;
    let input = match args.next() {
        Some(path) => serde_json::from_str(&std::fs::read_to_string(path)?)?,
        None => Default::default(),
    };
    let language = if args.next().as_deref() == Some("bn") { Language::Bn } else { Language::En };
    let results = diagnostics::evaluate(&inventory, None);
    let upgrades = locale::upgrades(language, upgrade::advise(&inventory));
    let document = locale::document(language, document::build(inventory, results, vec![], input)?);
    println!("{}", serde_json::to_string_pretty(&serde_json::json!({ "document": document, "upgrades": upgrades }))?);
    Ok(())
}
