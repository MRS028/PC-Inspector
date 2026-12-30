//! Prints everything PC Inspect can read as JSON: `cargo run -p inspect-core --example probe`.
//! The output contains serial numbers and addresses. Remove them before sharing it.

use inspect_core::hardware::{Monitor, collect};

fn main() {
    let inventory = collect();
    let mut monitor = Monitor::default();
    monitor.sample();
    std::thread::sleep(std::time::Duration::from_secs(1));
    let live = monitor.sample();
    let out = serde_json::json!({ "inventory": inventory, "live": live });
    println!("{}", serde_json::to_string_pretty(&out).unwrap_or_default());
}
