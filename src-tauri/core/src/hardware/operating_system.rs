use super::cpu;
use super::win::{self, registry};
use crate::model::{OsInfo, Reading};
use windows::Win32::System::SystemInformation::GetTickCount64;

const KEY: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
const SOURCE: &str = "Windows registry";

pub fn uptime_seconds() -> u64 {
    // SAFETY: no arguments.
    unsafe { GetTickCount64() / 1000 }
}

pub fn collect() -> OsInfo {
    let missing = "Windows does not report this.";
    let build: Option<u32> = registry::text(KEY, "CurrentBuildNumber").and_then(|b| b.parse().ok());
    let revision = registry::number(KEY, "UBR");
    // Windows 11 kept the product name "Windows 10" in the registry. The build number is authoritative.
    let edition = registry::text(KEY, "ProductName").map(|name| match build {
        Some(b) if b >= 22000 => name.replacen("Windows 10", "Windows 11", 1),
        _ => name,
    });
    let booted = chrono::Utc::now().timestamp() - uptime_seconds() as i64;
    OsInfo {
        edition: Reading::from_option(edition, SOURCE, missing),
        version: Reading::from_option(
            registry::text(KEY, "DisplayVersion").or_else(|| registry::text(KEY, "ReleaseId")),
            SOURCE,
            missing,
        ),
        build: Reading::from_option(
            build.map(|b| revision.map_or(b.to_string(), |r| format!("{b}.{r}"))),
            SOURCE,
            missing,
        ),
        architecture: Reading::from_option(
            cpu::architecture().map(|a| if a == "x86" { "32-bit (x86)".into() } else { format!("64-bit ({a})") }),
            "Windows system information",
            missing,
        ),
        installed_at: Reading::from_option(
            registry::number(KEY, "InstallDate").filter(|&t| t > 0).and_then(|t| win::local_time(t.into())),
            "Windows registry; reset by feature updates",
            missing,
        ),
        booted_at: Reading::from_option(
            win::local_time(booted),
            "Windows uptime; includes Fast Startup sessions",
            missing,
        ),
    }
}
