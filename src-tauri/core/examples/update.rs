//! Tries the update path: `cargo run -p inspect-core --example update -- C:\copy\of\program.exe`.
//! Without a file it only asks GitHub for the newest release.

use inspect_core::update;
use std::sync::atomic::AtomicBool;

fn main() -> inspect_core::Result<()> {
    let Some(release) = update::check()? else {
        println!("{} is the newest version.", inspect_core::APP_VERSION);
        return Ok(());
    };
    println!("{}", serde_json::to_string_pretty(&release.info)?);
    if let Some(program) = std::env::args_os().nth(1) {
        let package = update::download(&release, &AtomicBool::new(false), &|percent| print!("\r{percent}%"))?;
        update::install(&package, program.as_ref())?;
        println!("\rReplaced {}", program.display());
    }
    Ok(())
}
