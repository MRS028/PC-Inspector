use super::firmware::Firmware;
use crate::model::{MemoryInfo, MemoryModule, Reading};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

const SOURCE: &str = "Firmware (SMBIOS)";

/// Total and available physical memory in bytes.
pub fn status() -> Option<(u64, u64)> {
    let mut s = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    // SAFETY: the structure carries its own size.
    unsafe { GlobalMemoryStatusEx(&mut s) }.ok()?;
    Some((s.ullTotalPhys, s.ullAvailPhys))
}

pub fn collect(firmware: &Firmware) -> MemoryInfo {
    let field = |v: Option<String>| Reading::from_option(v, SOURCE, "The module or firmware does not report this.");
    let modules = firmware.get(
        |s| {
            (!s.modules.is_empty()).then(|| {
                s.modules
                    .iter()
                    .map(|m| MemoryModule {
                        slot: m.slot.clone(),
                        capacity_bytes: Reading::from_option(m.bytes, SOURCE, "The firmware does not know the size."),
                        manufacturer: field(m.manufacturer.clone()),
                        part_number: field(m.part_number.clone()),
                        serial: field(m.serial.clone()),
                        memory_type: field(m.memory_type.map(Into::into)),
                        form_factor: field(m.form_factor.map(Into::into)),
                        rated_mts: Reading::from_option(m.rated_mts, SOURCE, "The rated speed is not recorded."),
                        configured_mts: Reading::from_option(
                            m.configured_mts,
                            SOURCE,
                            "The configured speed is not recorded.",
                        ),
                    })
                    .collect::<Vec<_>>()
            })
        },
        "The firmware lists no memory modules.",
    );
    let populated = modules.get().map(|m| m.len() as u32);
    let installed = modules.get().and_then(|m| m.iter().map(|m| m.capacity_bytes.val()).sum::<Option<u64>>());
    MemoryInfo {
        usable_bytes: Reading::from_option(status().map(|s| s.0), "Windows", "Windows did not return the memory size."),
        installed_bytes: Reading::from_option(installed, SOURCE, "The size of every module is not known."),
        slots_populated: Reading::from_option(populated, SOURCE, "The firmware lists no memory modules."),
        // Firmware sometimes claims fewer slots than it lists modules. Such a total is wrong and is not shown.
        slots_total: firmware.get(
            |s| s.memory_slots.filter(|&n| n > 0 && n >= populated.unwrap_or(0)),
            "The firmware does not report a consistent number of slots.",
        ),
        max_capacity_bytes: firmware.get(
            |s| s.max_memory_bytes.filter(|&m| m >= installed.unwrap_or(0)),
            "The firmware does not report a plausible maximum.",
        ),
        modules,
    }
}
