//! Evaluates a saved inventory: `cargo run -p inspect-core --example evaluate -- inventory.json`.

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args().nth(1).ok_or("usage: evaluate <inventory.json>")?;
    let inventory = serde_json::from_str(&std::fs::read_to_string(path)?)?;
    let results = inspect_core::diagnostics::evaluate(&inventory, None);
    println!("{}", serde_json::to_string_pretty(&results)?);
    Ok(())
}
