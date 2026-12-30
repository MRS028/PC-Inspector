//! EDID 1.3 / 1.4 base block.

use super::{clean, u16_at, u32_at};

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Edid {
    /// Three letter PNP id, for example `DEL`.
    pub vendor_id: String,
    pub name: Option<String>,
    pub serial: Option<String>,
    pub year: Option<u32>,
    pub native: Option<(u32, u32)>,
    pub diagonal_inches: Option<f64>,
}

pub fn parse(data: &[u8]) -> Option<Edid> {
    let block = data.get(..128)?;
    if block[..8] != [0, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0]
        || block.iter().fold(0u8, |a, b| a.wrapping_add(*b)) != 0
    {
        return None;
    }
    let id = u16::from_be_bytes([block[8], block[9]]);
    let letter = |shift: u16| char::from(b'@' + ((id >> shift) & 0x1F) as u8);
    let mut out = Edid {
        vendor_id: [letter(10), letter(5), letter(0)].iter().collect(),
        serial: u32_at(block, 12).filter(|&s| s != 0 && s != 0x0101_0101).map(|s| s.to_string()),
        year: Some(1990 + u32::from(block[17])).filter(|&y| y > 1995),
        ..Default::default()
    };
    // Zero in either byte means a projector or an aspect ratio, not a size.
    let mut size_mm = match (block[21], block[22]) {
        (0, _) | (_, 0) => None,
        (w, h) => Some((f64::from(w) * 10.0, f64::from(h) * 10.0)),
    };
    let mut text = None;
    for (i, d) in block[54..126].as_chunks::<18>().0.iter().enumerate() {
        if u16_at(d, 0) != Some(0) {
            if i == 0 {
                out.native = Some((
                    u32::from(d[2]) | (u32::from(d[4] >> 4) << 8),
                    u32::from(d[5]) | (u32::from(d[7] >> 4) << 8),
                ));
                let w = u32::from(d[12]) | (u32::from(d[14] >> 4) << 8);
                let h = u32::from(d[13]) | (u32::from(d[14] & 0x0F) << 8);
                // Some monitors store the aspect ratio (16 x 9) here.
                if w > 60 && h > 30 {
                    size_mm = Some((f64::from(w), f64::from(h)));
                }
            }
            continue;
        }
        let value = clean(&String::from_utf8_lossy(d[5..].split(|&b| b == b'\n').next().unwrap_or_default()));
        match d[3] {
            0xFC => out.name = value,
            0xFF => out.serial = value.or(out.serial.take()),
            // Laptop panels put their model number in the unspecified text; the last one is the most specific.
            0xFE => text = value.or(text),
            _ => {}
        }
    }
    out.name = out.name.or(text);
    out.diagonal_inches = size_mm.map(|(w, h)| ((w * w + h * h).sqrt() / 25.4 * 10.0).round() / 10.0);
    Some(out)
}

/// Common PNP ids. Unknown ids are shown as they are.
pub fn vendor_name(id: &str) -> Option<&'static str> {
    Some(match id {
        "ACR" => "Acer",
        "AOC" => "AOC",
        "APP" => "Apple",
        "AUO" => "AU Optronics",
        "AUS" => "ASUS",
        "BNQ" => "BenQ",
        "BOE" => "BOE",
        "CMN" => "Chimei Innolux",
        "CMO" => "Chi Mei Optoelectronics",
        "CSO" => "CSOT",
        "DEL" => "Dell",
        "GBT" => "Gigabyte",
        "GSM" => "LG",
        "HPN" | "HWP" => "HP",
        "IVM" => "Iiyama",
        "IVO" => "InfoVision",
        "LEN" => "Lenovo",
        "LGD" => "LG Display",
        "LPL" => "LG Philips",
        "MSI" => "MSI",
        "NEC" => "NEC",
        "PHL" => "Philips",
        "SAM" => "Samsung",
        "SDC" => "Samsung Display",
        "SEC" => "Seiko Epson",
        "SHP" => "Sharp",
        "SNY" => "Sony",
        "TMX" => "Tianma",
        "VSC" => "ViewSonic",
        "XMI" => "Xiaomi",
        _ => return None,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn sample() -> Vec<u8> {
        let mut e = vec![0u8; 128];
        e[..8].copy_from_slice(&[0, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0]);
        e[8..10].copy_from_slice(&[0x10, 0xAC]); // DEL
        e[17] = 32; // 2022
        e[21] = 60;
        e[22] = 34;
        // 2560 x 1440, 597 x 336 mm
        e[54..72]
            .copy_from_slice(&[0x56, 0x5E, 0x00, 0xA0, 0xA0, 0xA0, 0x29, 0x50, 0, 0, 0, 0, 0x55, 0x50, 0x21, 0, 0, 0]);
        e[75] = 0xFC;
        e[77..90].copy_from_slice(b"DELL S2721DGF");
        let sum = e.iter().fold(0u8, |a, b| a.wrapping_add(*b));
        e[127] = 0u8.wrapping_sub(sum);
        e
    }

    #[test]
    fn decodes_monitor() {
        let e = parse(&sample()).unwrap();
        assert_eq!(e.vendor_id, "DEL");
        assert_eq!(vendor_name(&e.vendor_id), Some("Dell"));
        assert_eq!(e.name.as_deref(), Some("DELL S2721DGF"));
        assert_eq!(e.native, Some((2560, 1440)));
        assert_eq!(e.diagonal_inches, Some(27.0));
        assert_eq!(e.year, Some(2022));
        assert_eq!(e.serial, None);
    }

    #[test]
    fn rejects_bad_checksum_and_short_data() {
        let mut e = sample();
        e[20] ^= 1;
        assert_eq!(parse(&e), None);
        assert_eq!(parse(&e[..60]), None);
    }
}
