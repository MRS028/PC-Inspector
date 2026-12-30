//! SMBIOS (DMTF DSP0134) decoding of the raw table returned by `GetSystemFirmwareTable("RSMB")`.

use super::{clean, u16_at, u32_at, u64_at};
use crate::model::FormFactor;

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Smbios {
    pub bios_vendor: Option<String>,
    pub bios_version: Option<String>,
    pub bios_date: Option<String>,
    pub system_manufacturer: Option<String>,
    pub system_product: Option<String>,
    pub system_version: Option<String>,
    pub system_serial: Option<String>,
    pub system_family: Option<String>,
    pub board_manufacturer: Option<String>,
    pub board_product: Option<String>,
    pub board_version: Option<String>,
    pub board_serial: Option<String>,
    pub form_factor: Option<FormFactor>,
    pub cpu_socket: Option<String>,
    pub slots: Vec<Slot>,
    pub max_memory_bytes: Option<u64>,
    pub memory_slots: Option<u32>,
    pub modules: Vec<Module>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Slot {
    pub name: String,
    pub kind: String,
    pub in_use: Option<bool>,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Module {
    pub slot: String,
    pub bytes: Option<u64>,
    pub manufacturer: Option<String>,
    pub part_number: Option<String>,
    pub serial: Option<String>,
    pub memory_type: Option<&'static str>,
    pub form_factor: Option<&'static str>,
    pub rated_mts: Option<u32>,
    pub configured_mts: Option<u32>,
}

struct Entry<'a> {
    kind: u8,
    /// Formatted area including the four byte header, so offsets match the specification.
    data: &'a [u8],
    strings: Vec<&'a [u8]>,
}

impl Entry<'_> {
    fn text(&self, offset: usize) -> Option<String> {
        let index = usize::from(*self.data.get(offset)?).checked_sub(1)?;
        clean(&String::from_utf8_lossy(self.strings.get(index)?))
    }
    fn u8(&self, offset: usize) -> Option<u8> {
        self.data.get(offset).copied()
    }
}

/// `raw` starts with the `RawSMBIOSData` header: 4 version bytes and the table length.
pub fn parse(raw: &[u8]) -> Option<Smbios> {
    let length = u32_at(raw, 4)? as usize;
    let table = raw.get(8..)?;
    let entries = entries(&table[..length.min(table.len())]);
    if entries.is_empty() {
        return None;
    }
    let mut out = Smbios::default();
    let mut system_arrays = Vec::new();
    for e in &entries {
        match e.kind {
            0 => {
                out.bios_vendor = e.text(0x04);
                out.bios_version = e.text(0x05);
                out.bios_date = e.text(0x08).map(|d| iso_date(&d).unwrap_or(d));
            }
            1 => {
                out.system_manufacturer = e.text(0x04);
                out.system_product = e.text(0x05);
                out.system_version = e.text(0x06);
                out.system_serial = e.text(0x07);
                out.system_family = e.text(0x1A);
            }
            2 if out.board_product.is_none() => {
                out.board_manufacturer = e.text(0x04);
                out.board_product = e.text(0x05);
                out.board_version = e.text(0x06);
                out.board_serial = e.text(0x07);
            }
            3 if out.form_factor.is_none() => out.form_factor = e.u8(0x05).and_then(form_factor),
            // Processor type 3 is a central processor.
            4 if out.cpu_socket.is_none() && e.u8(0x05) == Some(3) => {
                out.cpu_socket = e.u8(0x19).and_then(socket).map(String::from).or_else(|| e.text(0x04));
            }
            9 => out.slots.extend(slot(e)),
            // Only arrays used as system memory; firmware also lists flash and cache arrays.
            16 if e.u8(0x05) == Some(3) => {
                system_arrays.push(u16_at(e.data, 2)?);
                let kb = u32_at(e.data, 0x07);
                let bytes = match kb {
                    Some(0x8000_0000) => u64_at(e.data, 0x0F),
                    Some(kb) if kb > 0 => Some(u64::from(kb) * 1024),
                    _ => None,
                };
                if let Some(bytes) = bytes {
                    out.max_memory_bytes = Some(out.max_memory_bytes.unwrap_or(0).saturating_add(bytes));
                }
                if let Some(n) = u16_at(e.data, 0x0D) {
                    out.memory_slots = Some(out.memory_slots.unwrap_or(0) + u32::from(n));
                }
            }
            _ => {}
        }
    }
    let modules = entries
        .iter()
        .filter(|e| {
            e.kind == 17 && u16_at(e.data, 4).is_some_and(|h| system_arrays.is_empty() || system_arrays.contains(&h))
        })
        .filter_map(module);
    out.modules = modules.collect();
    Some(out)
}

fn entries(table: &[u8]) -> Vec<Entry<'_>> {
    let mut out = Vec::new();
    let mut at = 0;
    while let (Some(&kind), Some(&len)) = (table.get(at), table.get(at + 1)) {
        let end = at + usize::from(len);
        let Some(data) = table.get(at..end).filter(|d| d.len() >= 4) else { break };
        let mut strings = Vec::new();
        let mut pos = end;
        // The string set ends with an empty string. An entry without strings still has two zero bytes.
        loop {
            let rest = table.get(pos..).unwrap_or_default();
            let Some(n) = rest.iter().position(|&b| b == 0) else {
                pos = table.len();
                break;
            };
            pos += n + 1;
            if n == 0 {
                if strings.is_empty() {
                    pos += 1;
                }
                break;
            }
            strings.push(&rest[..n]);
        }
        if kind == 127 {
            break;
        }
        out.push(Entry { kind, data, strings });
        at = pos;
    }
    out
}

fn module(e: &Entry) -> Option<Module> {
    let bytes = match u16_at(e.data, 0x0C)? {
        0 => return None,
        0xFFFF => None,
        0x7FFF => u32_at(e.data, 0x1C).map(|mb| u64::from(mb & 0x7FFF_FFFF) << 20),
        size if size & 0x8000 != 0 => Some(u64::from(size & 0x7FFF) << 10),
        size => Some(u64::from(size) << 20),
    };
    let speed = |short: usize, extended: usize| match u16_at(e.data, short) {
        Some(0) | None => None,
        Some(0xFFFF) => u32_at(e.data, extended).filter(|&s| s > 0),
        Some(s) => Some(u32::from(s)),
    };
    Some(Module {
        slot: match (e.text(0x10), e.text(0x11)) {
            (Some(slot), Some(bank)) if !slot.contains(&bank) && slot.len() < 8 => format!("{slot} ({bank})"),
            (Some(slot), _) => slot,
            (None, Some(bank)) => bank,
            (None, None) => "Unnamed slot".into(),
        },
        bytes,
        manufacturer: e.text(0x17).map(memory_maker),
        part_number: e.text(0x1A),
        serial: e.text(0x18),
        memory_type: e.u8(0x12).and_then(memory_type),
        form_factor: e.u8(0x0E).and_then(module_form),
        rated_mts: speed(0x15, 0x54),
        configured_mts: speed(0x20, 0x58),
    })
}

/// Firmware often stores the JEDEC id instead of a name. Only ids that are certain are translated.
fn memory_maker(text: String) -> String {
    let hex = text.trim_start_matches("0x");
    let code = (hex.len() >= 4 && hex.chars().all(|c| c.is_ascii_hexdigit())).then(|| hex[..4].to_uppercase());
    let name = match code.as_deref() {
        Some("80CE" | "CE00" | "00CE") => "Samsung",
        Some("80AD" | "AD00" | "00AD") => "SK hynix",
        Some("802C" | "2C00" | "002C") => "Micron",
        Some("0198" | "9801") => "Kingston",
        Some("859B" | "9B05" | "059B") => "Crucial",
        Some("029E" | "9E02") => "Corsair",
        Some("04CD" | "CD04") => "G.Skill",
        Some("04CB" | "CB04") => "ADATA",
        Some(code) => return format!("JEDEC id {code}"),
        None => return text,
    };
    name.into()
}

fn slot(e: &Entry) -> Option<Slot> {
    let width = |base: u8, code: u8| match code - base {
        1 => " x1",
        2 => " x2",
        3 => " x4",
        4 => " x8",
        5 => " x16",
        _ => "",
    };
    let kind = match e.u8(0x05)? {
        0x06 => "PCI".to_owned(),
        0x14 => "M.2 socket 1-DP".into(),
        0x15 => "M.2 socket 1-SD".into(),
        0x16 => "M.2 socket 2".into(),
        0x17 => "M.2 socket 3".into(),
        0x21..=0x23 => "PCI Express Mini".into(),
        c @ 0xA5..=0xAA => format!("PCI Express{}", width(0xA5, c)),
        c @ 0xAB..=0xB0 => format!("PCI Express 2{}", width(0xAB, c)),
        c @ 0xB1..=0xB6 => format!("PCI Express 3{}", width(0xB1, c)),
        c @ 0xB8..=0xBD => format!("PCI Express 4{}", width(0xB8, c)),
        c @ 0xBE..=0xC3 => format!("PCI Express 5{}", width(0xBE, c)),
        _ => return None,
    };
    let in_use = match e.u8(0x07)? {
        3 => Some(false),
        4 => Some(true),
        5 => return None, // The slot belongs to a processor that is not installed.
        _ => None,
    };
    Some(Slot { name: e.text(0x04).unwrap_or_else(|| "Unnamed slot".into()), kind, in_use })
}

fn form_factor(code: u8) -> Option<FormFactor> {
    Some(match code & 0x7F {
        0x03..=0x07 | 0x0F | 0x10 | 0x18 => FormFactor::Desktop,
        0x08..=0x0A | 0x0E | 0x1F => FormFactor::Laptop,
        0x0B | 0x1E | 0x20 => FormFactor::Tablet,
        0x0D => FormFactor::AllInOne,
        0x11..=0x17 | 0x19..=0x1D => FormFactor::Server,
        0x21..=0x24 => FormFactor::MiniPc,
        _ => return None,
    })
}

fn memory_type(code: u8) -> Option<&'static str> {
    Some(match code {
        0x12 => "DDR",
        0x13 => "DDR2",
        0x18 => "DDR3",
        0x1A => "DDR4",
        0x1B => "LPDDR",
        0x1C => "LPDDR2",
        0x1D => "LPDDR3",
        0x1E => "LPDDR4",
        0x20 => "HBM",
        0x21 => "HBM2",
        0x22 => "DDR5",
        0x23 => "LPDDR5",
        0x24 => "HBM3",
        _ => return None,
    })
}

fn module_form(code: u8) -> Option<&'static str> {
    Some(match code {
        0x05 => "Chip (soldered)",
        0x09 => "DIMM",
        0x0B => "Row of chips (soldered)",
        0x0D => "SODIMM",
        0x0F => "FB-DIMM",
        0x10 => "Die (soldered)",
        _ => return None,
    })
}

/// Sockets a buyer may meet in consumer systems. BGA means the processor is soldered.
fn socket(code: u8) -> Option<&'static str> {
    Some(match code {
        0x15 => "LGA775",
        0x19 => "LGA1366",
        0x1B => "AM3",
        0x1D => "LGA1156",
        0x1F => "PGA988A",
        0x21 => "PGA988B",
        0x22 => "BGA1023 (soldered)",
        0x23 => "BGA1224 (soldered)",
        // Listed as BGA1155 in the specification, but used by firmware for the LGA1155 desktop socket.
        0x24 => "LGA1155",
        0x26 => "LGA2011",
        0x27 => "FS1",
        0x28 => "FS2",
        0x29 => "FM1",
        0x2A => "FM2",
        0x2B => "LGA2011-3",
        0x2D => "LGA1150",
        0x2E => "BGA1168 (soldered)",
        0x2F => "BGA1234 (soldered)",
        0x30 => "BGA1364 (soldered)",
        0x31 => "AM4",
        0x32 => "LGA1151",
        0x33 => "BGA1356 (soldered)",
        0x34 => "BGA1440 (soldered)",
        0x35 => "BGA1515 (soldered)",
        0x39 => "LGA2066",
        0x3A => "BGA1392 (soldered)",
        0x3B => "BGA1510 (soldered)",
        0x3C => "BGA1528 (soldered)",
        0x3E => "LGA1200",
        0x40 => "LGA1700",
        0x41 => "BGA1744 (soldered)",
        0x42 => "BGA1781 (soldered)",
        0x49 => "AM5",
        _ => return None,
    })
}

/// SMBIOS dates are MM/DD/YYYY, with two digit years in very old firmware.
fn iso_date(text: &str) -> Option<String> {
    let mut parts = text.split('/').map(|p| p.trim().parse::<u32>());
    let (m, d, y) = (parts.next()?.ok()?, parts.next()?.ok()?, parts.next()?.ok()?);
    let y = if y < 100 { 1900 + y } else { y };
    ((1..=12).contains(&m) && (1..=31).contains(&d) && (1980..=2100).contains(&y))
        .then(|| format!("{y:04}-{m:02}-{d:02}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(kind: u8, handle: u16, body: &[(usize, &[u8])], len: usize, strings: &[&str]) -> Vec<u8> {
        let mut v = vec![0u8; len];
        v[0] = kind;
        v[1] = len as u8;
        v[2..4].copy_from_slice(&handle.to_le_bytes());
        for (at, bytes) in body {
            v[*at..at + bytes.len()].copy_from_slice(bytes);
        }
        for s in strings {
            v.extend(s.as_bytes());
            v.push(0);
        }
        v.push(0);
        if strings.is_empty() {
            v.push(0);
        }
        v
    }

    fn raw(entries: &[Vec<u8>]) -> Vec<u8> {
        let table = entries.concat();
        let mut v = vec![0, 3, 2, 0];
        v.extend((table.len() as u32).to_le_bytes());
        v.extend(table);
        v
    }

    fn sample() -> Vec<u8> {
        raw(&[
            entry(0, 0, &[(4, &[1, 2]), (8, &[3])], 0x18, &["LENOVO", "N34ET60W (1.60 )", "11/02/2023"]),
            entry(1, 1, &[(4, &[1, 2, 3, 4]), (0x1A, &[3])], 0x1B, &["LENOVO", "20W0", "ThinkPad T14 Gen 2i", "PF2X"]),
            entry(3, 3, &[(5, &[0x8A])], 0x15, &[]),
            entry(4, 4, &[(4, &[1, 3]), (0x19, &[0x31])], 0x30, &["U3E1"]),
            entry(9, 9, &[(4, &[1, 0x17, 0, 3])], 0x11, &["M2B"]),
            entry(9, 10, &[(4, &[1, 0xBD, 0, 4])], 0x11, &["PCIEX16"]),
            // Flash array that must be ignored, together with its device.
            entry(16, 40, &[(5, &[4]), (7, &8192u32.to_le_bytes()), (0xD, &1u16.to_le_bytes())], 0x17, &[]),
            entry(17, 41, &[(4, &40u16.to_le_bytes()), (0xC, &8u16.to_le_bytes())], 0x5C, &[]),
            entry(
                16,
                50,
                &[
                    (5, &[3]),
                    (7, &0x8000_0000u32.to_le_bytes()),
                    (0xD, &2u16.to_le_bytes()),
                    (0xF, &(128u64 << 30).to_le_bytes()),
                ],
                0x17,
                &[],
            ),
            entry(
                17,
                51,
                &[
                    (4, &50u16.to_le_bytes()),
                    (0xC, &0x7FFFu16.to_le_bytes()),
                    (0xE, &[0x0D]),
                    (0x10, &[1, 2, 0x22]),
                    (0x15, &0xFFFFu16.to_le_bytes()),
                    (0x17, &[3, 4, 0, 5]),
                    (0x1C, &32768u32.to_le_bytes()),
                    (0x20, &4800u16.to_le_bytes()),
                    (0x54, &70000u32.to_le_bytes()),
                ],
                0x5C,
                &["DIMM A", "BANK 0", "80CE000080CE", "1234", "M425R4GA3BB0-CQKOL"],
            ),
            entry(17, 52, &[(4, &50u16.to_le_bytes()), (0x10, &[1])], 0x5C, &["DIMM B"]),
            entry(127, 99, &[], 4, &[]),
        ])
    }

    #[test]
    fn decodes_a_complete_table() {
        let s = parse(&sample()).unwrap();
        assert_eq!(s.system_product.as_deref(), Some("20W0"));
        assert_eq!(s.system_family.as_deref(), Some("ThinkPad T14 Gen 2i"));
        assert_eq!(s.bios_date.as_deref(), Some("2023-11-02"));
        assert_eq!(s.form_factor, Some(FormFactor::Laptop));
        assert_eq!(s.cpu_socket.as_deref(), Some("AM4"));
        assert_eq!(s.max_memory_bytes, Some(128 << 30));
        assert_eq!(s.memory_slots, Some(2));
        assert_eq!(
            s.slots,
            [
                Slot { name: "M2B".into(), kind: "M.2 socket 3".into(), in_use: Some(false) },
                Slot { name: "PCIEX16".into(), kind: "PCI Express 4 x16".into(), in_use: Some(true) },
            ]
        );
        assert_eq!(s.modules.len(), 1, "empty slots and flash are not modules");
        let m = &s.modules[0];
        assert_eq!(m.bytes, Some(32 << 30));
        assert_eq!((m.memory_type, m.form_factor), (Some("DDR5"), Some("SODIMM")));
        assert_eq!((m.rated_mts, m.configured_mts), (Some(70000), Some(4800)));
        assert_eq!(m.manufacturer.as_deref(), Some("Samsung"));
        assert_eq!(m.slot, "DIMM A (BANK 0)");
    }

    #[test]
    fn truncated_tables_never_panic() {
        let full = sample();
        for n in 0..full.len() {
            let _ = parse(&full[..n]);
        }
        assert_eq!(parse(&[]), None);
        assert_eq!(parse(&[0xFF; 64]), None);
    }

    #[test]
    fn dates() {
        assert_eq!(iso_date("03/22/2023").as_deref(), Some("2023-03-22"));
        assert_eq!(iso_date("12/01/98").as_deref(), Some("1998-12-01"));
        assert_eq!(iso_date("13/45/2023"), None);
    }
}
