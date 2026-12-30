//! NVMe SMART / Health Information log page (02h).

use super::u16_at;
use crate::model::{DriveHealth, Reading};

const SOURCE: &str = "NVMe health log";

pub fn parse(log: &[u8]) -> Option<DriveHealth> {
    let log = log.get(..512)?;
    // A drive that is in use always has a temperature. An empty page means a bridge swallowed the request.
    let kelvin = u16_at(log, 1)?;
    if kelvin == 0 && log.iter().all(|&b| b == 0) {
        return None;
    }
    let number = |offset: usize| -> u64 {
        let wide = u128::from_le_bytes(log[offset..offset + 16].try_into().unwrap_or_default());
        u64::try_from(wide).unwrap_or(u64::MAX)
    };
    const FLAGS: [&str; 6] = [
        "Available spare is below its threshold",
        "Temperature is outside the allowed range",
        "Reliability is degraded by media or internal errors",
        "The drive is in read-only mode",
        "The volatile memory backup has failed",
        "The persistent memory region is read-only or unreliable",
    ];
    let warnings: Vec<String> =
        FLAGS.iter().enumerate().filter(|(bit, _)| log[0] & (1 << bit) != 0).map(|(_, t)| (*t).into()).collect();
    let celsius = i32::from(kelvin) - 273;
    let no = || Reading::unsupported("Not part of the NVMe health log.");
    Some(DriveHealth {
        protocol: "NVMe".into(),
        self_assessment_ok: Reading::ok(warnings.is_empty(), SOURCE),
        warnings: Reading::ok(warnings, SOURCE),
        temperature_c: if (-40..=150).contains(&celsius) && kelvin != 0 {
            Reading::ok(celsius, SOURCE)
        } else {
            Reading::missing("The drive reports no plausible temperature.")
        },
        power_on_hours: Reading::ok(number(128), SOURCE),
        power_cycles: Reading::ok(number(112), SOURCE),
        // One data unit is 1000 blocks of 512 bytes.
        host_writes_bytes: Reading::ok(number(48).saturating_mul(512_000), SOURCE),
        percentage_used: Reading::ok(u32::from(log[5]), SOURCE),
        available_spare: Reading::ok(u32::from(log[3]), SOURCE),
        spare_threshold: Reading::ok(u32::from(log[4]), SOURCE),
        media_errors: Reading::ok(number(160), SOURCE),
        unsafe_shutdowns: Reading::ok(number(144), SOURCE),
        reallocated_sectors: no(),
        pending_sectors: no(),
        uncorrectable_sectors: no(),
        attributes: vec![],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_log() {
        let mut log = vec![0u8; 512];
        log[0] = 0b101;
        log[1..3].copy_from_slice(&314u16.to_le_bytes());
        log[3] = 8;
        log[4] = 10;
        log[5] = 103; // Values above 100 are allowed.
        log[48..56].copy_from_slice(&75_000_000u64.to_le_bytes());
        log[128..136].copy_from_slice(&9120u64.to_le_bytes());
        let h = parse(&log).unwrap();
        assert_eq!(h.temperature_c.val(), Some(41));
        assert_eq!(h.warnings.get().unwrap().len(), 2);
        assert_eq!(h.self_assessment_ok.val(), Some(false));
        assert_eq!(h.percentage_used.val(), Some(103));
        assert_eq!(h.host_writes_bytes.val(), Some(38_400_000_000_000));
        assert_eq!(h.power_on_hours.val(), Some(9120));
    }

    #[test]
    fn empty_or_short_logs_are_no_data() {
        assert_eq!(parse(&[0; 512]), None);
        assert_eq!(parse(&[1; 100]), None);
    }
}
