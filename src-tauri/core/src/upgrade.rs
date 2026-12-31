//! Upgrade advice. A statement about compatibility needs evidence from this computer or a cited source in
//! `data/platforms.json`; everything else is answered with "unknown" and what to check.

use crate::model::*;
use serde::Deserialize;

const GIB: u64 = 1 << 30;

#[derive(Debug, Deserialize)]
struct Platform {
    socket: String,
    /// Distinguishes incompatible variants of one socket name; empty when there is only one.
    generations: Vec<u32>,
    processors: String,
    limits: String,
    source: String,
    url: String,
    checked: String,
}

fn platforms() -> Vec<Platform> {
    // Checked by a test, so a mistake cannot reach a release.
    serde_json::from_str(include_str!("../data/platforms.json")).unwrap_or_default()
}

#[cfg(test)]
pub(crate) fn platform_texts() -> Vec<String> {
    platforms().into_iter().flat_map(|p| [p.processors, p.limits]).collect()
}

pub fn advise(inventory: &Inventory) -> Vec<UpgradeAdvice> {
    let form = inventory.system.get().and_then(|s| s.form_factor.val());
    let mut out =
        vec![memory(inventory, form), storage(inventory, form), graphics(inventory, form), processor(inventory, form)];
    out.extend(battery(inventory));
    out
}

fn advice(part: UpgradePart, outlook: Outlook, summary: impl Into<String>) -> UpgradeAdvice {
    UpgradeAdvice { part, outlook, summary: summary.into(), evidence: vec![], cautions: vec![] }
}

impl UpgradeAdvice {
    fn fact(mut self, text: impl Into<String>, source: &str) -> Self {
        self.evidence.push(Evidence { text: text.into(), source: source.into(), url: None });
        self
    }
    fn caution(mut self, text: &str) -> Self {
        self.cautions.push(text.into());
        self
    }
}

fn is_portable(form: Option<FormFactor>) -> bool {
    matches!(form, Some(FormFactor::Laptop | FormFactor::Tablet))
}

fn is_soldered(module: &MemoryModule) -> bool {
    module.form_factor.get().is_some_and(|f| f.contains("soldered"))
        || module.memory_type.get().is_some_and(|t| t.starts_with("LPDDR"))
}

fn memory(inv: &Inventory, form: Option<FormFactor>) -> UpgradeAdvice {
    use Outlook::*;
    use UpgradePart::Memory;
    const FIRMWARE: &str = "Firmware (SMBIOS)";
    let info = inv.memory.get();
    let Some((info, modules)) =
        info.and_then(|m| m.modules.get().map(|modules| (m, modules))).filter(|(_, m)| !m.is_empty())
    else {
        return advice(Memory, Unknown, "The firmware does not describe the memory modules.")
            .caution("Look up the exact model on the manufacturer's website, or open the computer.");
    };
    let gib = |bytes: u64| format!("{} GB", bytes / GIB);
    let kind = modules.iter().find_map(|m| m.memory_type.get()).cloned();
    let slot_form = modules.iter().filter(|m| !is_soldered(m)).find_map(|m| m.form_factor.get());
    let wanted = [kind.clone(), slot_form.cloned()].into_iter().flatten().collect::<Vec<_>>().join(" ");
    let soldered = modules.iter().filter(|m| is_soldered(m)).count();
    let free = match (info.slots_total.val(), info.slots_populated.val()) {
        (Some(total), Some(used)) => Some(total.saturating_sub(used)),
        _ => None,
    };
    let installed = info.installed_bytes.val();
    let at_limit = matches!((installed, info.max_capacity_bytes.val()), (Some(i), Some(max)) if i >= max);

    let mut result = if soldered == modules.len() && free.unwrap_or(0) == 0 {
        advice(Memory, NotPossible, "All memory is soldered to the motherboard, so it cannot be extended.")
    } else if at_limit {
        advice(Memory, Limited, "The computer already has the largest amount of memory that its firmware states.")
    } else if let Some(free @ 1..) = free {
        advice(Memory, Possible, format!("{free} memory slot(s) are free. A suitable module is of the type {wanted}."))
    } else if free == Some(0) {
        let text =
            format!("No memory slot is free. More memory means replacing a module with a larger one ({wanted}).");
        advice(Memory, Limited, text)
    } else {
        advice(Memory, Unknown, "The firmware does not state how many memory slots there are.")
    };
    for m in modules {
        let details = [m.memory_type.get().cloned(), m.form_factor.get().cloned(), m.capacity_bytes.val().map(gib)];
        let details = details.into_iter().flatten().collect::<Vec<_>>().join(", ");
        result = result.fact(format!("{}: {details}", m.slot), FIRMWARE);
    }
    if let Some(max) = info.max_capacity_bytes.val() {
        result = result.fact(format!("Largest supported amount: {}", gib(max)), FIRMWARE);
    }
    if result.outlook == NotPossible {
        return result;
    }
    if modules.len() == 1 && soldered == 0 {
        result =
            result.caution("Only one module is installed. A second, equal module usually makes memory access faster.");
    }
    result = result
        .caution("Confirm the slot count and the largest amount in the manual. Firmware tables are sometimes wrong.")
        .caution("Mixed modules run at the speed of the slowest one. The same part number is the safest choice.");
    if is_portable(form) {
        result = result.caution("Opening a laptop can end its warranty.");
    }
    result
}

fn storage(inv: &Inventory, form: Option<FormFactor>) -> UpgradeAdvice {
    use Outlook::*;
    use UpgradePart::Storage;
    let drives: Vec<&Drive> = inv
        .storage
        .get()
        .map(|s| s.drives.iter().filter(|d| !matches!(d.kind.val(), Some(DriveKind::Usb | DriveKind::MemoryCard))))
        .into_iter()
        .flatten()
        .collect();
    // Socket 1 is made for wireless cards.
    let m2: Vec<&ExpansionSlot> = inv
        .board
        .get()
        .and_then(|b| b.expansion_slots.get())
        .into_iter()
        .flatten()
        .filter(|s| s.kind.starts_with("M.2 socket 2") || s.kind.starts_with("M.2 socket 3"))
        .collect();
    let free = m2.iter().filter(|s| s.in_use.val() == Some(false)).count();
    let hard_disks = drives.iter().filter(|d| d.kind.val() == Some(DriveKind::Hdd)).count();
    let only_hard_disks = hard_disks > 0 && hard_disks == drives.len();

    let mut result = if free > 0 {
        advice(Storage, Possible, format!("The firmware lists {free} free M.2 slot(s) for an SSD."))
    } else if only_hard_disks {
        let text =
            "All drives are hard disks. Replacing one with a SATA SSD is the change that is felt most in daily use.";
        advice(Storage, Possible, text)
    } else if drives.is_empty() {
        advice(Storage, Unknown, "No internal drive could be read.")
    } else {
        advice(Storage, Limited, "No free slot is reported. A larger drive can take the place of a present one.")
    };
    for d in &drives {
        let name = d.model.get().map_or("Unnamed drive", |m| m.as_str());
        let interface = d.interface.get().map_or("interface not reported", |i| i.as_str());
        result = result.fact(format!("{name}: {interface}"), "Windows storage driver");
    }
    for s in &m2 {
        let state = match s.in_use.val() {
            Some(true) => "in use",
            Some(false) => "free",
            None => "state not reported",
        };
        result = result.fact(format!("{}: {}, {state}", s.name, s.kind), "Firmware (SMBIOS)");
    }
    result = result
        .caution("Check the length (for example 2280) and the interface (NVMe or SATA) of an M.2 slot in the manual.")
        .caution("Soldered drives exist in thin laptops and cannot be recognised by software.");
    if !is_portable(form) {
        result = result.caution("Free SATA ports and drive bays are not visible to software. Look inside the case.");
    }
    result
}

fn graphics(inv: &Inventory, form: Option<FormFactor>) -> UpgradeAdvice {
    use Outlook::*;
    use UpgradePart::Graphics;
    if is_portable(form) {
        return advice(Graphics, NotPossible, "The graphics processor of a laptop is almost always soldered.")
            .fact("The computer is a laptop or tablet.", "Firmware (SMBIOS)")
            .caution(
                "An external graphics card needs a Thunderbolt, USB4 or OCuLink port. Check the ports in the manual.",
            );
    }
    if matches!(form, Some(FormFactor::AllInOne | FormFactor::MiniPc)) {
        return advice(Graphics, NotPossible, "This kind of computer normally has no room for a graphics card.")
            .fact("The computer is an all-in-one or mini PC.", "Firmware (SMBIOS)");
    }
    let slots: Vec<&ExpansionSlot> = inv
        .board
        .get()
        .and_then(|b| b.expansion_slots.get())
        .into_iter()
        .flatten()
        .filter(|s| s.kind.starts_with("PCI Express") && s.kind.ends_with("x16"))
        .collect();
    let mut result = if slots.is_empty() {
        advice(Graphics, Unknown, "The firmware lists no PCI Express x16 slot. Look inside the case.")
    } else if slots.iter().any(|s| s.in_use.val() == Some(false)) {
        advice(Graphics, Possible, "A PCI Express x16 slot is free.")
    } else {
        advice(Graphics, Possible, "The card in the PCI Express x16 slot can be replaced.")
    };
    for s in &slots {
        let state = match s.in_use.val() {
            Some(true) => "in use",
            Some(false) => "free",
            None => "state not reported",
        };
        result = result.fact(format!("{}: {}, {state}", s.name, s.kind), "Firmware (SMBIOS)");
    }
    result
        .caution("Read the label of the power supply. Its power and connectors must suit the card, and software cannot see them.")
        .caution("Measure the free length and height in the case.")
}

fn processor(inv: &Inventory, form: Option<FormFactor>) -> UpgradeAdvice {
    use Outlook::*;
    use UpgradePart::Processor;
    const FIRMWARE: &str = "Firmware (SMBIOS)";
    let cpu = inv.cpu.get();
    let socket = cpu.and_then(|c| c.socket.get());
    let generation = cpu.and_then(|c| c.generation.get()).and_then(|g| {
        g.chars().skip_while(|c| !c.is_ascii_digit()).take_while(char::is_ascii_digit).collect::<String>().parse().ok()
    });
    if let Some(socket) = socket.filter(|s| s.contains("soldered") || s.starts_with("BGA") || s.starts_with("FCBGA")) {
        return advice(Processor, NotPossible, "The processor is soldered to the motherboard.")
            .fact(format!("Socket: {socket}"), FIRMWARE);
    }
    if is_portable(form) {
        let result = advice(Processor, Unknown, "Almost all current laptop processors are soldered.");
        return match socket {
            Some(s) => result.fact(format!("Socket name in the firmware: {s}"), FIRMWARE),
            None => result,
        }
        .caution("Treat the processor as not replaceable unless the service manual says otherwise.");
    }
    let Some(socket) = socket else {
        return advice(Processor, Unknown, "The firmware does not name the processor socket.");
    };
    let normal = socket.to_uppercase().replace([' ', '-', '_'], "");
    let known = platforms().into_iter().find(|p| {
        normal.contains(&p.socket)
            && (p.generations.is_empty() || generation.is_some_and(|g: u32| p.generations.contains(&g)))
    });
    let Some(p) = known else {
        return advice(Processor, Unknown, "The bundled database has no verified information about this socket.")
            .fact(format!("Socket: {socket}"), FIRMWARE)
            .caution("Look for the processor support list of the motherboard on the manufacturer's website.");
    };
    let mut result = advice(Processor, Limited, format!("The socket {} is made for {}.", p.socket, p.processors))
        .fact(format!("Socket: {socket}"), FIRMWARE);
    result.evidence.push(Evidence {
        text: p.limits,
        source: format!("{}, checked {}", p.source, p.checked),
        url: Some(p.url),
    });
    if let Some(board) = inv.board.get().and_then(|b| b.product.get()) {
        let bios = inv.board.get().and_then(|b| b.bios_version.get());
        let text = format!("Motherboard: {board}{}", bios.map_or(String::new(), |b| format!(", BIOS {b}")));
        result = result.fact(text, FIRMWARE);
    }
    result
        .caution("Only the processor support list of the motherboard manufacturer is decisive, including the BIOS version it names.")
        .caution("The cooler and the power supply must suit the new processor.")
}

fn battery(inv: &Inventory) -> Option<UpgradeAdvice> {
    let health = inv.batteries.get()?.iter().filter_map(|b| b.health_percent.val()).reduce(f64::min)?;
    (health < crate::diagnostics::BATTERY_WARNING).then(|| {
        let text =
            format!("The battery holds {health:.0}% of its original charge. A new battery restores the running time.");
        advice(UpgradePart::Battery, Outlook::Limited, text)
            .fact(format!("Capacity left: {health:.1}%"), "Battery")
            .caution("Check the price of a genuine battery and whether it is glued in before you agree on a price.")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;

    fn of(inv: &Inventory, part: UpgradePart) -> UpgradeAdvice {
        advise(inv).into_iter().find(|a| a.part == part).unwrap()
    }
    fn with_cpu(socket: &str, generation: &str) -> Inventory {
        let mut inv = fixtures::desktop();
        let Reading::Available { value, .. } = &mut inv.cpu else { panic!() };
        value.socket = Reading::ok(socket.into(), "test");
        value.generation = Reading::ok(generation.into(), "test");
        inv
    }

    #[test]
    fn database_is_complete() {
        let all = platforms();
        assert_eq!(all.len(), 7);
        for p in all {
            assert!(p.url.starts_with("https://") && !p.source.is_empty() && !p.limits.is_empty(), "{p:?}");
            assert_eq!(p.checked.len(), 10);
        }
    }

    #[test]
    fn desktop_has_room() {
        let inv = fixtures::desktop();
        let memory = of(&inv, UpgradePart::Memory);
        assert_eq!(memory.outlook, Outlook::Possible);
        assert!(memory.summary.contains("2 memory slot(s)") && memory.summary.contains("DDR4 DIMM"));
        assert!(of(&inv, UpgradePart::Storage).summary.contains("1 free M.2"));
        assert_eq!(of(&inv, UpgradePart::Graphics).outlook, Outlook::Possible);
        let cpu = of(&inv, UpgradePart::Processor);
        assert!(cpu.evidence.iter().any(|e| e.url.is_some()), "compatibility must cite a source");
        assert_eq!(cpu.outlook, Outlook::Limited, "the socket alone never proves compatibility");
    }

    #[test]
    fn laptop_limits() {
        let inv = fixtures::laptop();
        // One soldered bank and one occupied slot.
        assert_eq!(of(&inv, UpgradePart::Memory).outlook, Outlook::Limited);
        assert_eq!(of(&inv, UpgradePart::Graphics).outlook, Outlook::NotPossible);
        assert_eq!(of(&inv, UpgradePart::Processor).outlook, Outlook::Unknown);
        assert!(advise(&inv).iter().any(|a| a.part == UpgradePart::Battery));
    }

    #[test]
    fn soldered_memory_cannot_be_extended() {
        let mut inv = fixtures::laptop();
        let Reading::Available { value: info, .. } = &mut inv.memory else { panic!() };
        let Reading::Available { value: modules, .. } = &mut info.modules else { panic!() };
        for m in modules {
            m.memory_type = Reading::ok("LPDDR5".into(), "test");
        }
        assert_eq!(of(&inv, UpgradePart::Memory).outlook, Outlook::NotPossible);
    }

    #[test]
    fn same_socket_name_with_incompatible_variants() {
        let old = of(&with_cpu("LGA1151", "7th generation"), UpgradePart::Processor);
        let new = of(&with_cpu("LGA 1151", "9th generation"), UpgradePart::Processor);
        assert!(old.summary.contains("6th and 7th"), "{}", old.summary);
        assert!(new.summary.contains("8th and 9th"), "{}", new.summary);
        for unknown in [with_cpu("LGA1151", "Unclear"), with_cpu("LGA2066", "7th"), with_cpu("CPU 1", "12th")] {
            assert_eq!(of(&unknown, UpgradePart::Processor).outlook, Outlook::Unknown);
        }
    }

    #[test]
    fn nothing_known_gives_no_claims() {
        for a in advise(&fixtures::minimal()) {
            assert_eq!(a.outlook, Outlook::Unknown, "{a:?}");
        }
    }
}
