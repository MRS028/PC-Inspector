//! Decoders for the temperature registers of processors.

/// Values outside this range are not a processor that is running.
fn plausible(celsius: f64) -> Option<f64> {
    (1.0..=130.0).contains(&celsius).then_some(celsius)
}

/// Package temperature of an Intel processor. `target` is `MSR_TEMPERATURE_TARGET` (0x1A2), `status` is
/// `IA32_PACKAGE_THERM_STATUS` (0x1B1), which counts down from the target. Without a target there is no value,
/// because the usual 100 °C would be a guess.
pub fn intel(target: u64, status: u64) -> Option<f64> {
    let limit = (target >> 16) & 0xFF;
    let valid = status & (1 << 31) != 0;
    let below = (status >> 16) & 0x7F;
    if limit == 0 || !valid {
        return None;
    }
    plausible(limit as f64 - below as f64)
}

/// Some first generation Ryzen models report a value that is too high by a fixed amount, to steer their fans.
fn fan_offset(family: u32, model: &str) -> f64 {
    const OFFSETS: &[(&str, f64)] = &[
        ("Ryzen 5 1600X", 20.0),
        ("Ryzen 7 1700X", 20.0),
        ("Ryzen 7 1800X", 20.0),
        ("Ryzen 7 2700X", 10.0),
        ("Ryzen Threadripper 19", 27.0),
        ("Ryzen Threadripper 29", 27.0),
    ];
    if family != 0x17 {
        return 0.0;
    }
    OFFSETS.iter().find(|(name, _)| model.contains(name)).map_or(0.0, |(_, offset)| *offset)
}

/// Temperature of an AMD processor of family 17h or newer from `THM_TCON_CUR_TMP` (SMN 0x59800).
pub fn amd(register: u32, family: u32, model: &str) -> Option<f64> {
    if register == 0 || register == u32::MAX {
        return None;
    }
    let raw = f64::from(register >> 21) * 0.125;
    // Either marker selects the scale that starts at -49 °C.
    let shifted = register & (1 << 19) != 0 || register & (3 << 16) == 3 << 16;
    plausible(raw - if shifted { 49.0 } else { 0.0 } - fan_offset(family, model))
}

#[cfg(test)]
mod tests {
    use super::{amd, intel};

    const VALID: u64 = 1 << 31;

    #[test]
    fn intel_counts_down_from_the_target() {
        assert_eq!(intel(100 << 16, VALID | 55 << 16), Some(45.0));
        assert_eq!(intel(105 << 16, VALID), Some(105.0));
        // The offset in bits 24 to 29 is a setting of the manufacturer and does not move the scale.
        assert_eq!(intel(10 << 24 | 100 << 16, VALID | 40 << 16), Some(60.0));
    }

    #[test]
    fn intel_never_guesses() {
        assert_eq!(intel(0, VALID | 55 << 16), None, "no target");
        assert_eq!(intel(100 << 16, 55 << 16), None, "reading not valid");
        assert_eq!(intel(100 << 16, VALID | 127 << 16), None, "implausible");
        assert_eq!(intel(1 << 16, VALID | 55 << 16), None, "below zero");
    }

    #[test]
    fn amd_uses_both_scales() {
        assert_eq!(amd(520 << 21, 0x19, "AMD Ryzen 5 5600X 6-Core Processor"), Some(65.0));
        assert_eq!(amd(912 << 21 | 1 << 19, 0x19, "AMD Ryzen 7 7800X3D"), Some(65.0));
        assert_eq!(amd(912 << 21 | 3 << 16, 0x1A, "AMD Ryzen 7 9700X"), Some(65.0));
        assert_eq!(amd(520 << 21 | 1 << 16, 0x19, ""), Some(65.0), "one of two bits is not the marker");
    }

    #[test]
    fn amd_removes_the_fan_offset() {
        assert_eq!(amd(520 << 21, 0x17, "AMD Ryzen 7 1700X Eight-Core Processor"), Some(45.0));
        assert_eq!(amd(520 << 21, 0x17, "AMD Ryzen 7 2700X Eight-Core Processor"), Some(55.0));
        assert_eq!(amd(520 << 21, 0x17, "AMD Ryzen Threadripper 2950X 16-Core Processor"), Some(38.0));
        assert_eq!(amd(520 << 21, 0x17, "AMD Ryzen 7 1700 Eight-Core Processor"), Some(65.0));
        assert_eq!(amd(520 << 21, 0x17, "AMD Ryzen 7 3700X 8-Core Processor"), Some(65.0));
    }

    #[test]
    fn amd_rejects_empty_registers() {
        assert_eq!(amd(0, 0x17, ""), None);
        assert_eq!(amd(u32::MAX, 0x17, ""), None);
        assert_eq!(amd(1 << 19, 0x17, ""), None);
    }
}
