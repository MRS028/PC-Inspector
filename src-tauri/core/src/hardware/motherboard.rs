use super::firmware::Firmware;
use super::win::{self, registry};
use crate::model::{BoardInfo, ExpansionSlot, Reading};
use windows::Win32::System::SystemInformation::{FIRMWARE_TYPE, FirmwareTypeBios, FirmwareTypeUefi, GetFirmwareType};
use windows::core::s;

fn uefi() -> Option<bool> {
    let mut kind = FIRMWARE_TYPE::default();
    // SAFETY: writes to a live local.
    unsafe { GetFirmwareType(&mut kind) }.ok()?;
    match kind {
        t if t == FirmwareTypeUefi => Some(true),
        t if t == FirmwareTypeBios => Some(false),
        _ => None,
    }
}

fn secure_boot(uefi: Option<bool>) -> Reading<bool> {
    let key = r"SYSTEM\CurrentControlSet\Control\SecureBoot\State";
    match registry::number(key, "UEFISecureBootEnabled") {
        Some(v) => Reading::ok(v != 0, "Windows registry"),
        None if uefi == Some(false) => {
            Reading::unsupported("Secure Boot needs UEFI mode; this computer starts in legacy BIOS mode.")
        }
        None => Reading::missing("Windows does not report the Secure Boot state."),
    }
}

#[repr(C)]
#[derive(Default)]
struct TpmDeviceInfo {
    struct_version: u32,
    tpm_version: u32,
    interface: u32,
    revision: u32,
}

fn tpm_version() -> Reading<String> {
    type GetInfo = unsafe extern "system" fn(u32, *mut TpmDeviceInfo) -> u32;
    let mut info = TpmDeviceInfo::default();
    // SAFETY: signature of Tbsi_GetDeviceInfo from tbs.h; the size matches the structure.
    let code = unsafe {
        let Some(get) = win::system_function::<GetInfo>("tbs.dll", s!("Tbsi_GetDeviceInfo")) else {
            return Reading::unsupported("This version of Windows has no TPM interface.");
        };
        get(size_of::<TpmDeviceInfo>() as u32, &mut info)
    };
    match (code, info.tpm_version) {
        (0, 1) => Reading::ok("1.2".into(), "TPM Base Services"),
        (0, 2) => Reading::ok("2.0".into(), "TPM Base Services"),
        (0x8028_400F, _) => {
            Reading::unsupported("No TPM was found. It may be absent or switched off in the firmware settings.")
        }
        _ => Reading::missing("The TPM service did not answer."),
    }
}

/// The chipset has no interface of its own. Its name appears in the ISA bridge or in chipset components.
fn chipset() -> Option<String> {
    let class = windows::core::GUID::from_u128(0x4d36e97d_e325_11ce_bfc1_08002be10318); // System devices
    let devices = win::pnp_devices(Some(&class)).ok()?;
    let pci: Vec<&str> = devices.iter().filter(|d| d.instance.starts_with("PCI\\")).map(|d| d.name.as_str()).collect();
    let named = |word: &str| pci.iter().find(|n| n.contains(word) && !n.starts_with("PCI ")).map(|n| (*n).to_owned());
    named("LPC Controller").or_else(|| named("LPC/eSPI")).or_else(|| named("Chipset"))
}

pub fn collect(firmware: &Firmware) -> BoardInfo {
    let uefi = uefi();
    BoardInfo {
        manufacturer: firmware.text(|s| s.board_manufacturer.clone()),
        product: firmware.text(|s| s.board_product.clone()),
        version: firmware.text(|s| s.board_version.clone()),
        serial: firmware.text(|s| s.board_serial.clone()),
        chipset: Reading::from_option(chipset(), "Device Manager", "No installed driver names the chipset."),
        bios_vendor: firmware.text(|s| s.bios_vendor.clone()),
        bios_version: firmware.text(|s| s.bios_version.clone()),
        bios_date: firmware.text(|s| s.bios_date.clone()),
        uefi: Reading::from_option(uefi, "Windows", "Windows does not report the firmware type."),
        secure_boot: secure_boot(uefi),
        tpm_version: tpm_version(),
        expansion_slots: firmware.get(
            |s| {
                (!s.slots.is_empty()).then(|| {
                    s.slots
                        .iter()
                        .map(|x| ExpansionSlot {
                            name: x.name.clone(),
                            kind: x.kind.clone(),
                            in_use: Reading::from_option(
                                x.in_use,
                                "Firmware (SMBIOS)",
                                "The firmware does not state whether the slot is in use.",
                            ),
                        })
                        .collect()
                })
            },
            "The firmware lists no expansion slots.",
        ),
    }
}
