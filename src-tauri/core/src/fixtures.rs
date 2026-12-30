//! Recorded shapes of real systems for tests. Never compiled into the application.

use crate::model::Inventory;

fn load(text: &str) -> Inventory {
    serde_json::from_str(text).expect("fixture matches the model")
}
pub fn laptop() -> Inventory {
    load(include_str!("../../../tests/fixtures/laptop.json"))
}
pub fn desktop() -> Inventory {
    load(include_str!("../../../tests/fixtures/desktop.json"))
}
/// A computer that reveals nothing.
pub fn minimal() -> Inventory {
    load(include_str!("../../../tests/fixtures/minimal.json"))
}
