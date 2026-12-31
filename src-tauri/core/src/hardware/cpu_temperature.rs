//! Processor temperature through the PawnIO driver, only when the user switched it on.
//!
//! PC Inspect does not contain, install or start the driver. It opens a driver that the user installed and lets it
//! run one of two signed modules, see `assets/pawnio`. Only the read functions below are ever called.

use super::win::{Device, is_access_denied};
use crate::model::Reading;
use crate::parse::cpu_temperature as decode;
use raw_cpuid::CpuId;
use windows::Win32::Foundation::{
    ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, GENERIC_READ, GENERIC_WRITE, HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0,
};
use windows::Win32::System::Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject};
use windows::core::{Owned, w};

const DEVICE: &str = r"\\?\GLOBALROOT\Device\PawnIO";
const LOAD_BINARY: u32 = 41394 << 16 | 0x821 << 2;
const EXECUTE: u32 = 41394 << 16 | 0x841 << 2;
const NAME_LENGTH: usize = 32;

const INTEL_MODULE: &[u8] = include_bytes!("../../assets/pawnio/IntelMSR.bin");
const AMD_MODULE: &[u8] = include_bytes!("../../assets/pawnio/AMDFamily17.bin");

const TEMPERATURE_TARGET: u64 = 0x1A2;
const PACKAGE_THERM_STATUS: u64 = 0x1B1;
const THM_TCON_CUR_TMP: u64 = 0x0005_9800;

const SOURCE: &str = "Processor sensor through the PawnIO driver";
const OFF: &str = "Windows has no interface for the processor temperature. It can be read through PawnIO, a separate driver. This is off; see Settings.";
const NOT_INSTALLED: &str = "The PawnIO driver is not installed or not running. PC Inspect does not install it.";
const NEEDS_ADMIN: &str = "The PawnIO driver answers only programs with administrator rights.";
const REFUSED: &str = "The PawnIO driver did not accept the sensor module. Update PawnIO to the newest version.";
const NO_ANSWER: &str = "The processor gave no usable temperature.";
const BUSY: &str = "Another monitoring program is using the sensor.";
const UNSUPPORTED: &str = "PC Inspect cannot read the temperature of this processor model.";

enum Sensor {
    Intel,
    Amd { family: u32, model: String },
}

impl Sensor {
    /// `None` when the processor has no sensor this module can read.
    fn detect() -> Option<Self> {
        let cpuid = CpuId::new();
        let vendor = cpuid.get_vendor_info()?;
        match vendor.as_str() {
            "GenuineIntel" => cpuid.get_thermal_power_info()?.has_ptm().then_some(Self::Intel),
            "AuthenticAMD" => {
                let family = u32::from(cpuid.get_feature_info()?.family_id());
                let model = cpuid.get_processor_brand_string()?.as_str().to_owned();
                (0x17..=0x1A).contains(&family).then_some(Self::Amd { family, model })
            }
            _ => None,
        }
    }
}

/// A module loaded into the driver. Closing the handle unloads it.
struct Module(Device);

// SAFETY: a device handle belongs to the process, not to a thread; access is serialised by the monitor's mutex.
unsafe impl Send for Module {}

impl Module {
    fn load(binary: &[u8]) -> Result<Self, Reading<f64>> {
        let device = Device::open(DEVICE, GENERIC_READ.0 | GENERIC_WRITE.0).map_err(|error| {
            let code = error.code();
            if is_access_denied(&error) {
                Reading::needs_admin(NEEDS_ADMIN)
            } else if code == ERROR_FILE_NOT_FOUND.to_hresult() || code == ERROR_PATH_NOT_FOUND.to_hresult() {
                Reading::unsupported(NOT_INSTALLED)
            } else {
                tracing::warn!(%error, "PawnIO could not be opened");
                Reading::missing(NOT_INSTALLED)
            }
        })?;
        device.control(LOAD_BINARY, binary, 0).map_err(|error| {
            tracing::warn!(%error, "PawnIO refused the module");
            Reading::missing(REFUSED)
        })?;
        Ok(Self(device))
    }

    fn read(&self, function: &str, register: u64) -> Option<u64> {
        let mut input = [0u8; NAME_LENGTH + 8];
        input[..function.len()].copy_from_slice(function.as_bytes());
        input[NAME_LENGTH..].copy_from_slice(&register.to_le_bytes());
        let out = self.0.control(EXECUTE, &input, 8).ok()?;
        Some(u64::from_le_bytes(out.try_into().ok()?))
    }
    fn msr(&self, register: u64) -> Option<u64> {
        self.read("ioctl_read_msr", register)
    }
    fn smn(&self, register: u64) -> Option<u32> {
        self.read("ioctl_read_smn", register).map(|v| v as u32)
    }
}

/// The lock that monitoring programs share, because AMD sensors are read in two steps that must not mix.
struct PciLock(Owned<HANDLE>);

impl PciLock {
    fn take() -> Option<Self> {
        // SAFETY: plain calls with a valid name; the handle is owned by the result.
        unsafe {
            let mutex = Owned::new(CreateMutexW(None, false, w!(r"Global\Access_PCI")).ok()?);
            let wait = WaitForSingleObject(*mutex, 100);
            (wait == WAIT_OBJECT_0 || wait == WAIT_ABANDONED).then_some(Self(mutex))
        }
    }
}

impl Drop for PciLock {
    fn drop(&mut self) {
        // SAFETY: taken by the same thread in `take`; the value never leaves `CpuTemperature::read`.
        let _ = unsafe { ReleaseMutex(*self.0) };
    }
}

/// Holds the loaded module between two samples.
#[derive(Default)]
pub struct CpuTemperature {
    module: Option<Module>,
}

impl CpuTemperature {
    pub fn read(&mut self, enabled: bool) -> Reading<f64> {
        if !enabled {
            self.module = None;
            return Reading::unsupported(OFF);
        }
        let Some(sensor) = Sensor::detect() else { return Reading::unsupported(UNSUPPORTED) };
        let module = match self.module.take() {
            Some(module) => module,
            None => {
                let binary = if matches!(sensor, Sensor::Intel) { INTEL_MODULE } else { AMD_MODULE };
                match Module::load(binary) {
                    Ok(module) => module,
                    Err(reason) => return reason,
                }
            }
        };
        let celsius = match &sensor {
            Sensor::Intel => module
                .msr(TEMPERATURE_TARGET)
                .zip(module.msr(PACKAGE_THERM_STATUS))
                .and_then(|(target, status)| decode::intel(target, status)),
            Sensor::Amd { family, model } => {
                let Some(_lock) = PciLock::take() else {
                    self.module = Some(module);
                    return Reading::missing(BUSY);
                };
                module.smn(THM_TCON_CUR_TMP).and_then(|register| decode::amd(register, *family, model))
            }
        };
        // After a failure the module is dropped and loaded again, in case the driver was restarted.
        if celsius.is_some() {
            self.module = Some(module);
        }
        Reading::from_option(celsius, SOURCE, NO_ANSWER)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_never_touches_the_driver() {
        let mut sensor = CpuTemperature::default();
        assert_eq!(sensor.read(false), Reading::unsupported(OFF));
        assert!(sensor.module.is_none());
    }

    #[test]
    fn on_gives_a_plausible_value_or_a_reason() {
        match CpuTemperature::default().read(true) {
            Reading::Available { value, .. } => assert!((1.0..=130.0).contains(&value)),
            other => assert!(other.reason().is_some_and(|r| !r.is_empty())),
        }
    }
}
