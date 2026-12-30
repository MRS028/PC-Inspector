//! Builds an inspection document from a saved inventory and, optionally, user input:
//! `cargo run -p inspect-core --example evaluate -- inventory.json [input.json]`.

use inspect_core::{diagnostics, document, upgrade};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let inventory = serde_json::from_str(&std::fs::read_to_string(args.next().ok_or("inventory file missing")?)?)?;
    let input = match args.next() {
        Some(path) => serde_json::from_str(&std::fs::read_to_string(path)?)?,
        None => Default::default(),
    };
    let results = diagnostics::evaluate(&inventory, None);
    let upgrades = upgrade::advise(&inventory);
    let document = document::build(inventory, results, vec![], input)?;
    println!("{}", serde_json::to_string_pretty(&serde_json::json!({ "document": document, "upgrades": upgrades }))?);
    Ok(())
}
