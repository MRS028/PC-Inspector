//! Derives product family and generation from the processor's brand string. Returns `None` unless the naming
//! scheme is unambiguous.

/// `("Core i5", "11th generation")`, `("Ryzen 7", "Ryzen 5000 series")`.
pub fn classify(brand: &str) -> (Option<String>, Option<String>) {
    let text = brand.replace("(R)", "").replace("(TM)", "").replace("(tm)", "");
    let words: Vec<&str> = text.split_whitespace().collect();
    intel_core(&words).or_else(|| core_ultra(&words)).or_else(|| ryzen(&words)).unwrap_or_else(|| (other(&words), None))
}

fn intel_core(words: &[&str]) -> Option<(Option<String>, Option<String>)> {
    let at = words.iter().position(|w| *w == "Core")?;
    let model = *words.get(at + 1)?;
    // "Core 5 120U" and similar: no generation in the name.
    if matches!(model, "3" | "5" | "7") {
        return Some((Some(format!("Core {model}")), None));
    }
    let (tier, number) = model.split_once('-').or_else(|| Some((model, *words.get(at + 2)?)))?;
    if !matches!(tier, "i3" | "i5" | "i7" | "i9") {
        return None;
    }
    let digits: String = number.chars().take_while(char::is_ascii_digit).collect();
    let suffix = &number[digits.len()..];
    let generation = match (digits.len(), digits.get(..2).and_then(|d| d.parse::<u32>().ok())) {
        // i7-920, i5-750, i5-520M
        (3, _) => Some(1),
        (5, Some(n)) if (10..=14).contains(&n) => Some(n),
        // Ice Lake and Tiger Lake: i7-1065G7, i5-1135G7. Alder Lake and later: i5-1235U, i7-1365U.
        (4, Some(n)) if (10..=14).contains(&n) && (suffix.starts_with('G') || n >= 12) => Some(n),
        (4, Some(n)) if n >= 20 => Some(n / 10),
        _ => None,
    };
    let ordinal = |n: u32| match n {
        1 => "1st".to_owned(),
        2 => "2nd".into(),
        3 => "3rd".into(),
        n => format!("{n}th"),
    };
    Some((Some(format!("Core {tier}")), generation.map(|n| format!("{} generation", ordinal(n)))))
}

fn core_ultra(words: &[&str]) -> Option<(Option<String>, Option<String>)> {
    let at = words.iter().position(|w| *w == "Ultra")?;
    let tier = *words.get(at + 1)?;
    let digits: String = words.get(at + 2)?.chars().take_while(char::is_ascii_digit).collect();
    let series = match (digits.len(), digits.chars().next()) {
        (3, Some(c @ '1'..='3')) => Some(format!("Core Ultra Series {c}")),
        _ => None,
    };
    Some((Some(format!("Core Ultra {tier}")), series))
}

fn ryzen(words: &[&str]) -> Option<(Option<String>, Option<String>)> {
    let at = words.iter().position(|w| *w == "Ryzen")?;
    let next = *words.get(at + 1)?;
    if next == "AI" || next == "Threadripper" {
        return Some((Some(format!("Ryzen {next}")), None));
    }
    let skip = usize::from(words.get(at + 2) == Some(&"PRO"));
    let digits: String = words.get(at + 2 + skip)?.chars().take_while(char::is_ascii_digit).collect();
    let series = (digits.len() == 4).then(|| format!("Ryzen {}000 series", &digits[..1]));
    Some((Some(format!("Ryzen {next}")), series))
}

fn other(words: &[&str]) -> Option<String> {
    ["Xeon", "Pentium", "Celeron", "Atom", "Athlon", "EPYC", "Snapdragon"]
        .into_iter()
        .find(|f| words.contains(f))
        .map(String::from)
}

#[cfg(test)]
mod tests {
    use super::classify;

    #[test]
    fn naming_schemes() {
        for (brand, family, generation) in [
            ("11th Gen Intel(R) Core(TM) i5-1135G7 @ 2.40GHz", "Core i5", "11th generation"),
            ("Intel(R) Core(TM) i7-8650U CPU @ 1.90GHz", "Core i7", "8th generation"),
            ("Intel(R) Core(TM) i5-2520M CPU @ 2.50GHz", "Core i5", "2nd generation"),
            ("Intel(R) Core(TM) i7-1065G7 CPU @ 1.30GHz", "Core i7", "10th generation"),
            ("Intel(R) Core(TM) i7-10750H CPU @ 2.60GHz", "Core i7", "10th generation"),
            ("12th Gen Intel(R) Core(TM) i5-1235U", "Core i5", "12th generation"),
            ("Intel(R) Core(TM) i7 CPU         920  @ 2.67GHz", "Core i7", ""),
            ("Intel(R) Core(TM) Ultra 7 155H", "Core Ultra 7", "Core Ultra Series 1"),
            ("AMD Ryzen 7 5800X 8-Core Processor", "Ryzen 7", "Ryzen 5000 series"),
            ("AMD Ryzen 5 PRO 4650U with Radeon Graphics", "Ryzen 5", "Ryzen 4000 series"),
            ("AMD Ryzen AI 9 HX 370 w/ Radeon 890M", "Ryzen AI", ""),
            ("Intel(R) Xeon(R) CPU E5-2670 0 @ 2.60GHz", "Xeon", ""),
            ("Intel(R) Celeron(R) N4020 CPU @ 1.10GHz", "Celeron", ""),
        ] {
            let (f, g) = classify(brand);
            assert_eq!(f.as_deref().unwrap_or(""), family, "{brand}");
            assert_eq!(g.as_deref().unwrap_or(""), generation, "{brand}");
        }
        assert_eq!(classify("Some new processor"), (None, None));
        assert_eq!(classify("Intel Core i5"), (None, None));
    }
}
