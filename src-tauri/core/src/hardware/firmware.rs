//! SMBIOS access shared by the processor, memory, board and system collectors.

use crate::model::{FormFactor, Reading, SystemInfo};
use crate::parse::smbios::{self, Smbios};
use windows::Win32::System::SystemInformation::{
    ComputerNamePhysicalDnsHostname, GetComputerNameExW, GetSystemFirmwareTable, RSMB,
};
use windows::core::PWSTR;

const SOURCE: &str = "Firmware (SMBIOS)";
const NO_TABLE: &str = "The firmware tables could not be read.";

pub struct Firmware(pub Option<Smbios>);

impl Firmware {
    pub fn read() -> Self {
        // SAFETY: the wrapper passes the buffer length; the first call returns the size.
        let raw = unsafe {
            let size = GetSystemFirmwareTable(RSMB, 0, None);
            let mut buffer = vec![0u8; size as usize];
            let written = GetSystemFirmwareTable(RSMB, 0, Some(&mut buffer));
            buffer.truncate(written as usize);
            buffer
        };
        Self(smbios::parse(&raw))
    }

    pub fn get<T>(&self, field: impl FnOnce(&Smbios) -> Option<T>, missing: &str) -> Reading<T> {
        match &self.0 {
            None => Reading::missing(NO_TABLE),
            Some(s) => Reading::from_option(field(s), SOURCE, missing),
        }
    }

    pub fn text(&self, field: impl FnOnce(&Smbios) -> Option<String>) -> Reading<String> {
        self.get(field, "The manufacturer left this field empty or filled it with a placeholder.")
    }
}

pub fn hostname() -> Reading<String> {
    let mut buffer = [0u16; 256];
    let mut size = buffer.len() as u32;
    // SAFETY: `size` holds the buffer length in characters.
    let ok =
        unsafe { GetComputerNameExW(ComputerNamePhysicalDnsHostname, Some(PWSTR(buffer.as_mut_ptr())), &mut size) };
    match ok {
        Ok(()) => Reading::ok(super::win::wide(&buffer), "Windows"),
        Err(_) => Reading::missing("Windows did not return the computer name."),
    }
}

pub fn system(firmware: &Firmware, has_battery: bool) -> SystemInfo {
    let model = firmware.text(|s| {
        let product = s.system_product.clone();
        // Lenovo stores an order code as product and the name people know as version.
        let lenovo = s.system_manufacturer.as_deref().is_some_and(|m| m.eq_ignore_ascii_case("lenovo"));
        let named = s.system_version.clone().filter(|v| lenovo && v.contains(' '));
        // Self-built computers often have only a motherboard name.
        named.or(product).or_else(|| s.board_product.clone())
    });
    let manufacturer = firmware.text(|s| s.system_manufacturer.clone().or_else(|| s.board_manufacturer.clone()));
    let virtual_machine = [&manufacturer, &model].iter().filter_map(|r| r.get()).any(|t| {
        let t = t.to_lowercase();
        ["vmware", "virtualbox", "virtual machine", "qemu", "kvm", "parallels"].iter().any(|v| t.contains(v))
    });
    let form_factor = if virtual_machine {
        Reading::ok(FormFactor::Virtual, SOURCE)
    } else {
        match firmware.get(|s| s.form_factor, "The firmware does not state the type of enclosure.") {
            Reading::Unavailable { .. } if has_battery => {
                Reading::ok(FormFactor::Laptop, "A system battery is present")
            }
            other => other,
        }
    };
    SystemInfo {
        manufacturer,
        model,
        family: firmware.text(|s| s.system_family.clone()),
        form_factor,
        serial: firmware.text(|s| s.system_serial.clone()),
        hostname: hostname(),
    }
}
