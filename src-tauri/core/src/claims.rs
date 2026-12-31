//! Compares what the seller said with what the computer reports. A difference is stated only when both sides name
//! the same kind of detail; everything else is "unknown".

use crate::assessment::largest_ssd;
use crate::model::*;

/// Drives of one advertised size differ: 512, 500 and 480 GB are sold as the same class.
const SIZE_TOLERANCE: f64 = 0.9;

pub fn check(inv: &Inventory, claims: &Claims) -> Vec<ClaimCheck> {
    let mut out = vec![];
    let mut add = |part: UpgradePart, claimed: String, found: Option<String>, result: ClaimResult| {
        out.push(ClaimCheck { part, claimed, found: found.unwrap_or_else(|| "Unavailable".into()), result });
    };
    let said = claims.processor.trim();
    if !said.is_empty() {
        let cpu = inv.cpu.get();
        let model = cpu.and_then(|c| c.model.get());
        let generation = cpu.and_then(|c| c.generation.get()).map_or("", String::as_str);
        let result = model.map_or(ClaimResult::Unknown, |m| processor(said, m, generation));
        add(UpgradePart::Processor, said.into(), model.cloned(), result);
    }
    if let Some(gb) = claims.memory_gb.filter(|gb| *gb > 0) {
        let found = inv.memory.get().and_then(|m| m.installed_bytes.val()).map(|b| b as f64 / (1u64 << 30) as f64);
        let result = compare(found.map(|f| f.round() >= f64::from(gb)));
        add(UpgradePart::Memory, format!("{gb} GB"), found.map(|f| format!("{f:.0} GB")), result);
    }
    if let Some(gb) = claims.ssd_gb.filter(|gb| *gb > 0) {
        let found = largest_ssd(inv);
        let result = compare(found.map(|f| f as f64 >= f64::from(gb) * SIZE_TOLERANCE));
        let found = found.map(|f| if f == 0 { "No SSD".into() } else { format!("{f} GB") });
        add(UpgradePart::Storage, format!("{gb} GB"), found, result);
    }
    let said = claims.graphics.trim();
    if !said.is_empty() {
        let models = inv.gpus.get().filter(|g| !g.is_empty());
        let result = models.map_or(ClaimResult::Unknown, |all| {
            let results: Vec<_> = all.iter().map(|g| graphics(said, &g.model)).collect();
            // A laptop often has two graphics processors, and the seller names one of them.
            [ClaimResult::Matches, ClaimResult::Unknown, ClaimResult::Differs]
                .into_iter()
                .find(|r| results.contains(r))
                .unwrap_or(ClaimResult::Unknown)
        });
        let found = models.map(|all| all.iter().map(|g| g.model.as_str()).collect::<Vec<_>>().join(", "));
        add(UpgradePart::Graphics, said.into(), found, result);
    }
    out
}

fn compare(enough: Option<bool>) -> ClaimResult {
    match enough {
        None => ClaimResult::Unknown,
        Some(true) => ClaimResult::Matches,
        Some(false) => ClaimResult::Differs,
    }
}

/// What a processor name states: "i5", "1145g7", 11.
#[derive(Debug, Default, PartialEq)]
struct Cpu {
    tier: Option<String>,
    number: Option<String>,
    generation: Option<u32>,
}

fn words(text: &str) -> Vec<String> {
    let text = text.to_lowercase().replace("(r)", " ").replace("(tm)", " ");
    text.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect()
}

fn leading_number(word: &str) -> Option<(u32, &str)> {
    let end = word.find(|c: char| !c.is_ascii_digit()).unwrap_or(word.len());
    Some((word.get(..end)?.parse().ok()?, &word[end..]))
}

fn describe(text: &str) -> Cpu {
    let words = words(text);
    let mut out = Cpu::default();
    for (i, w) in words.iter().enumerate() {
        let next = words.get(i + 1).map_or("", String::as_str);
        if matches!(w.as_str(), "i3" | "i5" | "i7" | "i9" | "celeron" | "pentium" | "athlon") {
            out.tier = Some(w.clone());
        } else if matches!(w.as_str(), "ryzen" | "ultra") && next.len() == 1 && next.as_bytes()[0].is_ascii_digit() {
            out.tier = Some(format!("{w} {next}"));
        } else if let Some((n, rest)) = leading_number(w) {
            let ordinal = matches!(rest, "st" | "nd" | "rd" | "th");
            if (1..=20).contains(&n) && (ordinal || rest == "gen" || rest.is_empty() && next.starts_with("gen")) {
                out.generation = Some(n);
            } else if n >= 100 && !rest.ends_with("hz") && !rest.ends_with('b') && out.number.is_none() {
                out.number = Some(w.clone());
            }
        } else if w.len() >= 5 && w[1..].bytes().all(|b| b.is_ascii_digit()) && out.number.is_none() {
            // N4020, N5095
            out.number = Some(w.clone());
        }
    }
    out
}

fn processor(claimed: &str, model: &str, generation: &str) -> ClaimResult {
    let (said, mut real) = (describe(claimed), describe(model));
    // "11th generation". A series such as "Ryzen 5000 series" is not a generation number.
    real.generation = describe(generation).generation.or(real.generation);
    let tier = said.tier.zip(real.tier).map(|(a, b)| a == b);
    let generation = said.generation.zip(real.generation).map(|(a, b)| a == b);
    // Sellers often leave out the letters at the end: "8250" for "8250U".
    let number = said.number.zip(real.number).map(|(a, b)| b.starts_with(&a));
    all_agree([tier, generation, number])
}

fn all_agree<const N: usize>(parts: [Option<bool>; N]) -> ClaimResult {
    if parts.contains(&Some(false)) {
        ClaimResult::Differs
    } else if parts.contains(&Some(true)) {
        ClaimResult::Matches
    } else {
        ClaimResult::Unknown
    }
}

/// "RTX 3050 Ti 4GB" gives the number 3050 and the variant "ti".
fn graphics(claimed: &str, model: &str) -> ClaimResult {
    let read = |text: &str| {
        // "RTX3050Ti" is written without spaces as often as with them.
        let mut spaced = String::new();
        let mut last: Option<char> = None;
        for c in text.to_lowercase().chars() {
            if last.is_some_and(|l| l.is_ascii_digit() != c.is_ascii_digit()) {
                spaced.push(' ');
            }
            spaced.push(c);
            last = Some(c);
        }
        let words = words(&spaced);
        let number = words.iter().enumerate().find_map(|(i, w)| {
            let memory = words.get(i + 1).is_some_and(|n| n == "gb" || n == "mb");
            (w.len() >= 3 && w.bytes().all(|b| b.is_ascii_digit()) && !memory).then(|| w.clone())
        });
        let variant: Vec<_> = ["ti", "super", "xt"].into_iter().filter(|v| words.iter().any(|w| w == v)).collect();
        (number, variant)
    };
    let ((said, said_variant), (real, real_variant)) = (read(claimed), read(model));
    match (said, real) {
        (Some(a), Some(b)) => compare(Some(a == b && said_variant == real_variant)),
        // A card with a number was promised, and this is one without, such as "Intel UHD Graphics".
        (Some(_), None) => ClaimResult::Differs,
        (None, _) if words(claimed).iter().all(|w| words(model).contains(w)) => ClaimResult::Matches,
        (None, _) => ClaimResult::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::ClaimResult::*;
    use super::*;
    use crate::fixtures;

    #[test]
    fn processors_as_sellers_write_them() {
        let intel = ("11th Gen Intel(R) Core(TM) i5-1145G7 @ 2.60GHz", "11th generation");
        for (said, expected) in [
            ("i5 11th gen", Matches),
            ("Core i5", Matches),
            ("intel i5-1145G7", Matches),
            ("i5 1145", Matches),
            ("11 gen", Matches),
            ("i7 11th gen", Differs),
            ("i5 12th generation", Differs),
            ("i5-1135G7", Differs),
            ("fast processor", Unknown),
            ("Intel", Unknown),
            ("2.60GHz", Unknown),
        ] {
            assert_eq!(processor(said, intel.0, intel.1), expected, "{said}");
        }
        let amd = ("AMD Ryzen 5 5500U with Radeon Graphics", "Ryzen 5000 series");
        for (said, expected) in
            [("ryzen 5 5500u", Matches), ("Ryzen 7", Differs), ("Ryzen 5 5600H", Differs), ("Ryzen 5 5th gen", Matches)]
        {
            assert_eq!(processor(said, amd.0, amd.1), expected, "{said}");
        }
        assert_eq!(processor("Celeron N4020", "Intel(R) Celeron(R) N4020 CPU @ 1.10GHz", ""), Matches);
        assert_eq!(processor("i3", "Intel(R) Celeron(R) N4020 CPU @ 1.10GHz", ""), Differs);
    }

    #[test]
    fn graphics_as_sellers_write_them() {
        let card = "NVIDIA GeForce RTX 3050 Ti Laptop GPU";
        for (said, expected) in [
            ("RTX 3050 Ti", Matches),
            ("rtx3050ti 4GB", Matches),
            ("RTX 3050", Differs),
            ("GTX 1650", Differs),
            ("nvidia", Matches),
            ("4GB dedicated", Unknown),
        ] {
            assert_eq!(graphics(said, card), expected, "{said}");
        }
        assert_eq!(graphics("GTX 1650", "Intel(R) UHD Graphics"), Differs);
        assert_eq!(graphics("Iris Xe", "Intel(R) Iris(R) Xe Graphics"), Matches);
    }

    #[test]
    fn sizes_and_missing_values() {
        let claims = |memory, ssd| Claims { memory_gb: Some(memory), ssd_gb: Some(ssd), ..Default::default() };
        let of = |inv: &Inventory, c: &Claims| check(inv, c).iter().map(|x| x.result).collect::<Vec<_>>();
        // The laptop has 16 GB and a 512 GB SSD.
        assert_eq!(of(&fixtures::laptop(), &claims(16, 512)), [Matches, Matches]);
        assert_eq!(of(&fixtures::laptop(), &claims(32, 1000)), [Differs, Differs]);
        let all = Claims { processor: "i5".into(), graphics: "GTX 1650".into(), ..claims(8, 256) };
        assert_eq!(of(&fixtures::minimal(), &all), [Unknown; 4], "nothing known is never a difference");
        assert!(check(&fixtures::laptop(), &Claims::default()).is_empty());
    }
}
