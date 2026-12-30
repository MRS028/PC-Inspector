//! ATA SMART attribute and threshold sectors.

use crate::model::{DriveHealth, Reading, SmartAttribute};

const SOURCE: &str = "ATA SMART";

/// `values` and `thresholds` are the 512 byte sectors. `passed` is the drive's own verdict when it was returned.
pub fn parse(values: &[u8], thresholds: Option<&[u8]>, passed: Option<bool>) -> Option<DriveHealth> {
    let values = values.get(..512).filter(|v| checksum_ok(v))?;
    let limits = thresholds.and_then(|t| t.get(..512)).filter(|t| checksum_ok(t));
    let limit = |id: u8| limits?[2..362].as_chunks::<12>().0.iter().find(|c| c[0] == id).map(|c| c[1]);
    let attributes: Vec<SmartAttribute> = values[2..362]
        .as_chunks::<12>()
        .0
        .iter()
        .filter(|a| a[0] != 0)
        .map(|a| SmartAttribute {
            id: a[0],
            name: name(a[0]).into(),
            current: a[3],
            worst: a[4],
            threshold: limit(a[0]),
            raw: a[5..11].iter().rev().fold(0, |v, &b| (v << 8) | u64::from(b)),
        })
        .collect();
    if attributes.is_empty() {
        return None;
    }
    let raw = |id: u8| attributes.iter().find(|a| a.id == id).map(|a| a.raw);
    let low32 = |id: u8| raw(id).map(|v| v & 0xFFFF_FFFF);
    let field = |value: Option<u64>| Reading::from_option(value, SOURCE, "The drive does not report this attribute.");
    let temperature = [194, 190].into_iter().filter_map(raw).map(|v| (v & 0xFF) as i32).find(|t| (1..=100).contains(t));
    let failing: Vec<String> = attributes
        .iter()
        .filter(|a| a.threshold.is_some_and(|t| t > 0 && a.current <= t))
        .map(|a| format!("{} is at or below its failure threshold", a.name))
        .collect();
    Some(DriveHealth {
        protocol: "ATA".into(),
        self_assessment_ok: Reading::from_option(passed, SOURCE, "The drive did not answer the SMART status request."),
        warnings: if limits.is_some() {
            Reading::ok(failing, SOURCE)
        } else {
            Reading::missing("The drive did not return its failure thresholds.")
        },
        temperature_c: Reading::from_option(temperature, SOURCE, "The drive does not report a temperature."),
        // The upper bytes hold minutes or other data on some models.
        power_on_hours: field(low32(9).filter(|&h| h < 400_000)),
        power_cycles: field(low32(12)),
        host_writes_bytes: if raw(241).or(raw(246)).is_some() {
            Reading::missing("The unit differs by manufacturer. See attribute 241 or 246 in the table.")
        } else {
            Reading::missing("The drive does not report total writes.")
        },
        percentage_used: nvme_only(),
        available_spare: nvme_only(),
        spare_threshold: nvme_only(),
        media_errors: nvme_only(),
        unsafe_shutdowns: field(low32(192).or(low32(174))),
        reallocated_sectors: field(low32(5)),
        pending_sectors: field(low32(197)),
        uncorrectable_sectors: field(low32(198)),
        attributes,
    })
}

fn nvme_only<T>() -> Reading<T> {
    Reading::unsupported("Reported in a standard form by NVMe drives only.")
}

fn checksum_ok(sector: &[u8]) -> bool {
    sector.iter().fold(0u8, |a, b| a.wrapping_add(*b)) == 0
}

fn name(id: u8) -> &'static str {
    match id {
        1 => "Raw read error rate",
        2 => "Throughput performance",
        3 => "Spin-up time",
        4 => "Start/stop count",
        5 => "Reallocated sectors",
        7 => "Seek error rate",
        9 => "Power-on hours",
        10 => "Spin retry count",
        12 => "Power cycles",
        184 => "End-to-end errors",
        187 => "Reported uncorrectable errors",
        188 => "Command timeouts",
        190 => "Airflow temperature",
        191 => "Shock count",
        192 => "Unsafe power-off count",
        193 => "Head load cycles",
        194 => "Temperature",
        195 => "Hardware ECC recovered",
        196 => "Reallocation events",
        197 => "Pending sectors",
        198 => "Offline uncorrectable sectors",
        199 => "Interface CRC errors",
        240 => "Head flying hours",
        241 => "Total writes (vendor unit)",
        242 => "Total reads (vendor unit)",
        // 170 to 180, 231 and others are used differently by each manufacturer.
        _ => "Vendor specific",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sector(attrs: &[(u8, u8, u8, u64)]) -> Vec<u8> {
        let mut s = vec![0u8; 512];
        for (i, (id, current, worst, raw)) in attrs.iter().enumerate() {
            let at = 2 + i * 12;
            s[at] = *id;
            s[at + 3] = *current;
            s[at + 4] = *worst;
            s[at + 5..at + 11].copy_from_slice(&raw.to_le_bytes()[..6]);
        }
        seal(s)
    }

    fn seal(mut s: Vec<u8>) -> Vec<u8> {
        s[511] = 0;
        s[511] = 0u8.wrapping_sub(s.iter().fold(0u8, |a, b| a.wrapping_add(*b)));
        s
    }

    #[test]
    fn decodes_attributes_and_thresholds() {
        let values = sector(&[
            (5, 10, 10, 24),
            (9, 70, 70, 26_800 | (55 << 32)),
            (194, 36, 40, 36 | (50 << 16)),
            (197, 100, 100, 8),
            (241, 100, 100, 1),
        ]);
        let mut limits = vec![0u8; 512];
        limits[2] = 5;
        limits[3] = 10;
        let h = parse(&values, Some(&seal(limits)), Some(true)).unwrap();
        assert_eq!(h.power_on_hours.val(), Some(26_800));
        assert_eq!(h.temperature_c.val(), Some(36));
        assert_eq!(h.reallocated_sectors.val(), Some(24));
        assert_eq!(h.pending_sectors.val(), Some(8));
        assert_eq!(h.warnings.get().unwrap().len(), 1);
        assert_eq!(h.uncorrectable_sectors.get(), None);
        assert!(h.host_writes_bytes.reason().unwrap().contains("unit differs"));
    }

    #[test]
    fn corrupt_sector_is_no_data() {
        let mut s = sector(&[(5, 100, 100, 0)]);
        s[40] ^= 0xFF;
        assert_eq!(parse(&s, None, None), None);
        assert_eq!(parse(&vec![0; 512], None, None), None);
    }
}
