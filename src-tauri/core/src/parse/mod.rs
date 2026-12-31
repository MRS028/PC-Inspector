//! Pure decoders for binary data returned by Windows and by devices. Input is untrusted: a decoder returns
//! `None` or skips an entry on malformed data and never panics.

pub mod ata;
pub mod cpu_name;
pub mod cpu_temperature;
pub mod drive;
pub mod edid;
pub mod nvme;
pub mod smbios;

pub(crate) fn u16_at(data: &[u8], offset: usize) -> Option<u16> {
    Some(u16::from_le_bytes(data.get(offset..offset + 2)?.try_into().ok()?))
}

pub(crate) fn u32_at(data: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes(data.get(offset..offset + 4)?.try_into().ok()?))
}

pub(crate) fn u64_at(data: &[u8], offset: usize) -> Option<u64> {
    Some(u64::from_le_bytes(data.get(offset..offset + 8)?.try_into().ok()?))
}

/// Trims a firmware or device string and rejects the placeholders vendors leave behind.
pub fn clean(text: &str) -> Option<String> {
    let text: String = text.chars().filter(|c| !c.is_control()).collect();
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let lower = text.to_lowercase();
    const PLACEHOLDERS: &[&str] = &[
        "to be filled by o.e.m.",
        "to be filled by oem",
        "o.e.m.",
        "oem",
        "default string",
        "system manufacturer",
        "system product name",
        "system version",
        "system serial number",
        "system sku",
        "sku",
        "not specified",
        "not available",
        "not applicable",
        "none",
        "n/a",
        "unknown",
        "undefined",
        "empty",
        "no dimm",
        "invalid",
        "chassis serial number",
        "base board serial number",
        "type2 - board serial number",
        "board serial number",
        "123456789",
        "0123456789",
        "x.x",
    ];
    let first = text.chars().next()?;
    let filler = text.len() > 1 && "0xXfF-. ".contains(first) && text.chars().all(|c| c == first);
    if PLACEHOLDERS.contains(&lower.as_str()) || filler {
        return None;
    }
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::clean;

    #[test]
    fn placeholders_are_not_values() {
        for bad in ["", "  ", "To Be Filled By O.E.M.", "Default string", "00000000", "FFFFFFFF", "--", "None"] {
            assert_eq!(clean(bad), None, "{bad:?}");
        }
        assert_eq!(clean("  SAMSUNG   SSD\0").as_deref(), Some("SAMSUNG SSD"));
        assert_eq!(clean("0").as_deref(), Some("0"));
        assert_eq!(clean("কক").as_deref(), Some("কক"));
        assert_eq!(clean("লেনোভো").as_deref(), Some("লেনোভো"));
    }
}
