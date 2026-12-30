//! Interpretation of storage descriptor values.

use crate::model::DriveKind;

/// Bus numbers are `STORAGE_BUS_TYPE`.
pub fn interface(bus: u32) -> &'static str {
    match bus {
        1 => "SCSI",
        2 | 3 => "ATA",
        7 => "USB",
        8 => "RAID controller",
        9 => "iSCSI",
        10 => "SAS",
        11 => "SATA",
        12 => "SD",
        13 => "MMC",
        14 | 15 => "Virtual",
        16 => "Storage Spaces",
        17 => "NVMe",
        19 => "UFS",
        _ => "Other",
    }
}

pub fn kind(bus: u32, seek_penalty: Option<bool>) -> Option<DriveKind> {
    Some(match (bus, seek_penalty) {
        (17, _) => DriveKind::NvmeSsd,
        (7, _) => DriveKind::Usb,
        (12 | 13, _) => DriveKind::MemoryCard,
        (14 | 15, _) => DriveKind::Virtual,
        (3 | 11, Some(false)) => DriveKind::SataSsd,
        (_, Some(false)) => DriveKind::Ssd,
        (_, Some(true)) => DriveKind::Hdd,
        (_, None) => return None,
    })
}

/// Manufacturer from an unambiguous model prefix.
pub fn vendor(model: &str) -> Option<&'static str> {
    const PREFIXES: &[(&str, &str)] = &[
        ("samsung", "Samsung"),
        ("mz", "Samsung"),
        ("wd", "Western Digital"),
        ("western digital", "Western Digital"),
        ("sandisk", "SanDisk"),
        ("st", "Seagate"),
        ("seagate", "Seagate"),
        ("toshiba", "Toshiba"),
        ("kioxia", "KIOXIA"),
        ("kbg", "KIOXIA"),
        ("kxg", "KIOXIA"),
        ("hgst", "HGST"),
        ("hitachi", "Hitachi"),
        ("intel", "Intel"),
        ("ssdpe", "Intel"),
        ("solidigm", "Solidigm"),
        ("kingston", "Kingston"),
        ("crucial", "Crucial"),
        ("ct", "Crucial"),
        ("micron", "Micron"),
        ("mtfd", "Micron"),
        ("sk hynix", "SK hynix"),
        ("skhynix", "SK hynix"),
        ("hfs", "SK hynix"),
        ("hfm", "SK hynix"),
        ("adata", "ADATA"),
        ("xpg", "ADATA"),
        ("transcend", "Transcend"),
        ("ts", "Transcend"),
        ("lexar", "Lexar"),
        ("pny", "PNY"),
        ("corsair", "Corsair"),
        ("sabrent", "Sabrent"),
        ("lite-on", "LITE-ON"),
        ("liteon", "LITE-ON"),
        ("teamgroup", "Team Group"),
        ("netac", "Netac"),
        ("gigabyte", "Gigabyte"),
        ("patriot", "Patriot"),
        ("apacer", "Apacer"),
    ];
    let model = model.to_lowercase();
    let (prefix, name) = PREFIXES.iter().find(|(p, _)| model.starts_with(p))?;
    // Two letter prefixes are only meaningful when a digit follows, as in ST2000DM008 or CT500MX500.
    let next = model[prefix.len()..].chars().next();
    let short = matches!(*prefix, "st" | "ct" | "ts");
    (!short || next.is_some_and(|c| c.is_ascii_digit())).then_some(*name)
}

pub fn gpt_type(guid: [u8; 16]) -> &'static str {
    // First field of the type GUID, stored little endian.
    match u32::from_le_bytes([guid[0], guid[1], guid[2], guid[3]]) {
        0xC12A_7328 => "EFI system",
        0xE3C9_E316 => "Microsoft reserved",
        0xEBD0_A0A2 => "Windows data",
        0xDE94_BBA4 => "Recovery",
        0x0FC6_3DAF => "Linux data",
        _ => "Other",
    }
}

pub fn mbr_type(code: u8) -> &'static str {
    match code {
        0x07 => "NTFS or exFAT",
        0x0B | 0x0C => "FAT32",
        0x27 => "Recovery",
        0x82 | 0x83 => "Linux",
        0xEF => "EFI system",
        _ => "Other",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_need_evidence() {
        assert_eq!(kind(11, Some(false)), Some(DriveKind::SataSsd));
        assert_eq!(kind(11, Some(true)), Some(DriveKind::Hdd));
        assert_eq!(kind(11, None), None);
        assert_eq!(kind(17, None), Some(DriveKind::NvmeSsd));
    }

    #[test]
    fn vendors() {
        assert_eq!(vendor("ST2000DM008-2FR102"), Some("Seagate"));
        assert_eq!(vendor("STORE N GO"), None);
        assert_eq!(vendor("WDC WD10EZEX"), Some("Western Digital"));
        assert_eq!(vendor("CT500MX500SSD1"), Some("Crucial"));
        assert_eq!(vendor("ü"), None);
    }
}
