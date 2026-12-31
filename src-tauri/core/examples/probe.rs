//! Prints everything PC Inspect can read as JSON: `cargo run -p inspect-core --example probe`.
//! Add `-- --cpu-temperature` to read the processor temperature through an installed PawnIO driver.
//! The output contains serial numbers and addresses. Remove them before sharing it.

use inspect_core::hardware::{Monitor, collect};

fn main() {
    let inventory = collect();
    let mut monitor = Monitor::default();
    let cpu_temperature = std::env::args().any(|a| a == "--cpu-temperature");
    monitor.sample(cpu_temperature);
    std::thread::sleep(std::time::Duration::from_secs(1));
    let live = monitor.sample(cpu_temperature);
    let out = serde_json::json!({ "inventory": inventory, "live": live });
    println!("{}", serde_json::to_string_pretty(&out).unwrap_or_default());
}
