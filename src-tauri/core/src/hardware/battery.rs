use super::win::{Device, interface_paths};
use crate::model::{BatteryInfo, BatteryState, Reading};
use crate::parse::{clean, u32_at};
use windows::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::core::GUID;

const CLASS: GUID = GUID::from_u128(0x72631e54_78a4_11d0_bcf7_00aa00b7b32a);
const QUERY_TAG: u32 = 0x0029_4040;
const QUERY_INFORMATION: u32 = 0x0029_4044;
const QUERY_STATUS: u32 = 0x0029_404C;
const UNKNOWN: u32 = 0xFFFF_FFFF;
const SOURCE: &str = "Battery controller";

pub fn collect() -> Reading<Vec<BatteryInfo>> {
    match interface_paths(&CLASS) {
        Ok(paths) => Reading::ok(paths.iter().filter_map(|p| battery(p)).collect(), SOURCE),
        Err(e) => Reading::missing(format!("Windows did not list batteries: {}", e.message())),
    }
}

pub fn charge_percent() -> Option<f64> {
    let mut s = SYSTEM_POWER_STATUS::default();
    // SAFETY: writes to a live local.
    unsafe { GetSystemPowerStatus(&mut s) }.ok()?;
    (s.BatteryFlag & 128 == 0 && s.BatteryLifePercent <= 100).then(|| f64::from(s.BatteryLifePercent))
}

/// Capacity left in percent, only when both values are plausible. New batteries may slightly exceed their design.
pub fn health_percent(design: Option<u32>, full: Option<u32>) -> Reading<f64> {
    match (design, full) {
        (Some(d), Some(f)) if d > 1000 && f > 0 && f64::from(f) / f64::from(d) <= 1.3 => {
            Reading::ok((f64::from(f) / f64::from(d) * 1000.0).round() / 10.0, "Full charge capacity / design capacity")
        }
        (Some(_), Some(_)) => {
            Reading::missing("The battery reports implausible capacities, so its health cannot be calculated.")
        }
        _ => Reading::missing("The battery does not report both capacities."),
    }
}

fn battery(path: &str) -> Option<BatteryInfo> {
    let device = Device::open(path, GENERIC_READ.0 | GENERIC_WRITE.0).ok()?;
    let tag = u32_at(&device.control(QUERY_TAG, &0u32.to_le_bytes(), 4).ok()?, 0).filter(|&t| t != 0)?;
    // BATTERY_QUERY_INFORMATION: tag, level, rate.
    let query = |level: u32, capacity: usize| {
        let input: Vec<u8> = [tag, level, 0].iter().flat_map(|v| v.to_le_bytes()).collect();
        device.control(QUERY_INFORMATION, &input, capacity).ok()
    };
    let text = |level: u32| {
        let units: Vec<u16> =
            query(level, 512)?.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        clean(&super::win::wide(&units))
    };
    // Capabilities, technology, reserved[3], chemistry[4], designed, full, alert 1, alert 2, bias, cycles.
    let info = query(0, 36)?;
    let capabilities = u32_at(&info, 0)?;
    if capabilities & 0x8000_0000 == 0 || capabilities & 0x2000_0000 != 0 {
        return None; // Not a system battery, or an uninterruptible power supply.
    }
    let relative = capabilities & 0x4000_0000 != 0;
    let known = |v: Option<u32>| v.filter(|&v| v != UNKNOWN && v != 0);
    let absolute = |v: Option<u32>| known(v).filter(|_| !relative);
    let (design, full) = (absolute(u32_at(&info, 12)), absolute(u32_at(&info, 16)));

    // BATTERY_WAIT_STATUS: tag, timeout, power state, low and high capacity. Answer: state, capacity, voltage, rate.
    let wait: Vec<u8> = [tag, 0, 0, 0, 0].iter().flat_map(|v| v.to_le_bytes()).collect();
    let status = device.control(QUERY_STATUS, &wait, 16).unwrap_or_default();
    let remaining = absolute(u32_at(&status, 4));
    let missing = "The battery does not report this.";
    let state = u32_at(&status, 0).map(|s| match s {
        s if s & 8 != 0 => BatteryState::Critical,
        s if s & 4 != 0 => BatteryState::Charging,
        s if s & 2 != 0 => BatteryState::Discharging,
        _ => BatteryState::Idle,
    });
    let tenths_kelvin = query(2, 4).and_then(|t| u32_at(&t, 0)).filter(|t| (2332..=3732).contains(t));
    let charge = match (remaining, full) {
        (Some(r), Some(f)) => Some((f64::from(r) / f64::from(f) * 1000.0).round().min(1000.0) / 10.0),
        _ => charge_percent(),
    };
    Some(BatteryInfo {
        manufacturer: Reading::from_option(text(6), SOURCE, missing),
        model: Reading::from_option(text(4), SOURCE, missing),
        serial: Reading::from_option(text(8), SOURCE, missing),
        chemistry: Reading::from_option(
            info.get(8..12).and_then(|c| clean(&String::from_utf8_lossy(c))).map(chemistry),
            SOURCE,
            missing,
        ),
        design_mwh: Reading::from_option(design, SOURCE, missing),
        full_charge_mwh: Reading::from_option(full, SOURCE, missing),
        remaining_mwh: Reading::from_option(remaining, SOURCE, missing),
        charge_percent: Reading::from_option(charge, SOURCE, missing),
        health_percent: health_percent(design, full),
        cycle_count: Reading::from_option(
            known(u32_at(&info, 32)),
            SOURCE,
            "The battery reports no cycle count, or zero.",
        ),
        state: Reading::from_option(state, SOURCE, missing),
        voltage_mv: Reading::from_option(known(u32_at(&status, 8)), SOURCE, missing),
        temperature_c: Reading::from_option(
            tenths_kelvin.map(|t| (f64::from(t) - 2731.5).round() / 10.0),
            SOURCE,
            "The battery does not report its temperature.",
        ),
    })
}

fn chemistry(code: String) -> String {
    match code.to_uppercase().trim_matches('\0') {
        "LION" | "LI-I" => "Lithium-ion".into(),
        "LIP" | "LIPO" => "Lithium polymer".into(),
        "NIMH" => "Nickel-metal hydride".into(),
        "NICD" => "Nickel-cadmium".into(),
        "PBAC" => "Lead-acid".into(),
        _ => code,
    }
}

#[cfg(test)]
mod tests {
    use super::health_percent;

    #[test]
    fn health_needs_plausible_values() {
        assert_eq!(health_percent(Some(50_000), Some(37_800)).val(), Some(75.6));
        assert_eq!(health_percent(Some(50_000), None).val(), None);
        assert_eq!(health_percent(Some(100), Some(90)).val(), None);
        assert_eq!(health_percent(Some(50_000), Some(90_000)).val(), None);
    }
}
