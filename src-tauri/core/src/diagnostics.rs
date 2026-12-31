//! Turns collected facts into diagnostic results. Pure: the same input always gives the same output.
//!
//! Two principles: missing evidence is never a pass, and a finding states only what the evidence shows.
//! Thresholds are documented in docs/DIAGNOSTIC_RULES.md. Keep both in sync.

use crate::model::*;

pub const DRIVE_WEAR_WARNING: u32 = 80;
pub const DRIVE_WEAR_CRITICAL: u32 = 100;
pub const HDD_HOURS_WARNING: u64 = 40_000;
pub const SSD_TEMPERATURE_WARNING: i32 = 70;
pub const HDD_TEMPERATURE_WARNING: i32 = 55;
pub const GPU_TEMPERATURE_WARNING: f64 = 90.0;
pub const CPU_TEMPERATURE_WARNING: f64 = 95.0;
pub const BATTERY_WARNING: f64 = 80.0;
pub const BATTERY_CRITICAL: f64 = 60.0;
pub const SHUTDOWN_WARNING: u32 = 3;
const FREE_SPACE_WARNING: f64 = 0.10;
const USAGE_WARNING: f64 = 90.0;

struct Builder {
    at: String,
    out: Vec<DiagnosticResult>,
}

impl Builder {
    fn add(&mut self, id: impl Into<String>, category: DiagnosticCategory, title: impl Into<String>, finding: Finding) {
        self.out.push(DiagnosticResult {
            id: id.into(),
            category,
            title: title.into(),
            status: finding.status,
            summary: finding.summary,
            facts: finding.facts,
            limitations: finding.limitations.into(),
            at: self.at.clone(),
        });
    }
}

struct Finding {
    status: Status,
    summary: String,
    facts: Vec<Fact>,
    limitations: &'static str,
}

impl Finding {
    fn new(status: Status, summary: impl Into<String>, limitations: &'static str) -> Self {
        Self { status, summary: summary.into(), facts: vec![], limitations }
    }
    /// A result for data that could not be read.
    fn absent<T>(reading: &Reading<T>, limitations: &'static str) -> Self {
        let status = match reading {
            Reading::NotSupported { .. } => Status::Unsupported,
            Reading::NeedsAdmin { .. } => Status::NotTested,
            _ => Status::Unknown,
        };
        Self::new(status, reading.reason().unwrap_or_default(), limitations)
    }
    fn fact<T>(mut self, label: &str, reading: &Reading<T>, format: impl Fn(&T) -> String) -> Self {
        if let Some(v) = reading.get() {
            self.facts.push(Fact { label: label.into(), value: format(v) });
        }
        self
    }
}

pub fn evaluate(inventory: &Inventory, live: Option<&LiveSample>) -> Vec<DiagnosticResult> {
    let mut b = Builder { at: crate::now(), out: vec![] };
    cpu(&mut b, inventory, live);
    gpu(&mut b, inventory, live);
    memory(&mut b, inventory, live);
    storage(&mut b, inventory);
    battery(&mut b, inventory);
    system(&mut b, inventory);
    b.out
}

fn cpu(b: &mut Builder, inv: &Inventory, live: Option<&LiveSample>) {
    use DiagnosticCategory::Cpu;
    let limits = "Confirms what the processor reports about itself. Compare it with the seller's description.";
    let finding = match &inv.cpu {
        Reading::Available { value: c, .. } => match c.model.get() {
            Some(model) => Finding::new(Status::Passed, format!("Identified as {model}."), limits)
                .fact("Cores", &c.physical_cores, u32::to_string)
                .fact("Threads", &c.logical_processors, u32::to_string)
                .fact("Generation", &c.generation, String::clone),
            None => Finding::absent(&c.model, limits),
        },
        r => Finding::absent(r, limits),
    };
    b.add("cpu.identity", Cpu, "Processor identification", finding);

    let Some(live) = live else { return };
    let limits = "A momentary value. Repeat it with other programs closed.";
    let finding = match live.cpu_percent.val() {
        Some(p) if p >= USAGE_WARNING => {
            Finding::new(Status::Warning, format!("{p:.0}% in use. Something is keeping the processor busy."), limits)
        }
        Some(p) => Finding::new(Status::Passed, format!("{p:.0}% in use."), limits),
        None => Finding::absent(&live.cpu_percent, limits),
    };
    b.add("cpu.usage", Cpu, "Processor use", finding.fact("Clock", &live.cpu_mhz, |m| format!("{m:.0} MHz")));

    let mut finding = match live.cpu_temperature_c.val() {
        Some(t) => {
            let limits = "Measured at the current load. Some processors are designed to reach 95 °C under full load. A cooling problem shows only after several minutes of work.";
            if t >= CPU_TEMPERATURE_WARNING {
                Finding::new(
                    Status::Warning,
                    format!("{t:.0} °C is high. Check the fan, dust and thermal paste."),
                    limits,
                )
            } else {
                Finding::new(Status::Passed, format!("{t:.0} °C."), limits)
            }
            .fact("Use", &live.cpu_percent, |v| format!("{v:.0}%"))
        }
        None => Finding::absent(
            &live.cpu_temperature_c,
            "ACPI thermal zones, when listed, are placed by the manufacturer and are not the processor temperature.",
        ),
    };
    for zone in live.thermal_zones.get().into_iter().flatten() {
        finding
            .facts
            .push(Fact { label: format!("Thermal zone {}", zone.name), value: format!("{:.0} °C", zone.celsius) });
    }
    b.add("cpu.temperature", Cpu, "Processor temperature", finding);

    let limits = "Limits are normal on battery power and in power saving modes. Repeat this during a CPU benchmark on mains power.";
    let finding = match live.cpu_limit_percent.val() {
        Some(l) if l < 99.5 => Finding::new(
            Status::Warning,
            format!("The firmware or Windows currently limits the processor to {l:.0}% of its speed."),
            limits,
        ),
        Some(_) => Finding::new(Status::Passed, "No limit is active at this moment.", limits),
        None => Finding::absent(&live.cpu_limit_percent, limits),
    };
    b.add("cpu.throttling", Cpu, "Processor speed limit", finding);
}

fn gpu(b: &mut Builder, inv: &Inventory, live: Option<&LiveSample>) {
    use DiagnosticCategory::Gpu;
    let limits = "Confirms the driver and the reported model. Image errors only show under a real 3D load.";
    let Some(gpus) = inv.gpus.get() else {
        b.add("gpu.identity", Gpu, "Graphics identification", Finding::absent(&inv.gpus, limits));
        return;
    };
    if gpus.is_empty() {
        let text = "Windows found no graphics adapter with a working driver.";
        b.add("gpu.identity", Gpu, "Graphics identification", Finding::new(Status::Warning, text, limits));
    }
    for (i, g) in gpus.iter().enumerate() {
        let basic = g.model.contains("Basic Display") || g.model.contains("Basic Render");
        let finding = if basic {
            Finding::new(
                Status::Warning,
                "Windows uses its basic driver, so the real graphics card cannot be judged. Install the manufacturer's driver first.",
                limits,
            )
        } else {
            Finding::new(Status::Passed, format!("Identified as {}.", g.model), limits)
        };
        b.add(
            format!("gpu.{i}.identity"),
            Gpu,
            format!("Graphics identification: {}", g.model),
            finding
                .fact("Dedicated memory", &g.dedicated_bytes, |v| gib(*v))
                .fact("Driver version", &g.driver_version, String::clone)
                .fact("Driver date", &g.driver_date, String::clone),
        );
        let Some(now) = live.and_then(|l| l.gpus.iter().find(|x| x.id == g.id)) else { continue };
        let limits = "Measured at the current load. A cooling problem shows only after several minutes of 3D load.";
        let finding = match now.temperature_c.val() {
            Some(t) if t >= GPU_TEMPERATURE_WARNING => {
                Finding::new(Status::Warning, format!("{t:.0} °C is high. Check the fans and dust."), limits)
            }
            Some(t) => Finding::new(Status::Passed, format!("{t:.0} °C."), limits),
            None => Finding::absent(&now.temperature_c, limits),
        };
        b.add(
            format!("gpu.{i}.temperature"),
            Gpu,
            format!("Graphics temperature: {}", g.model),
            finding.fact("Use", &now.utilization_percent, |v| format!("{v:.0}%")).fact(
                "Memory in use",
                &now.dedicated_used_bytes,
                |v| gib(*v),
            ),
        );
    }
}

fn memory(b: &mut Builder, inv: &Inventory, live: Option<&LiveSample>) {
    use DiagnosticCategory::Memory;
    let limits = "Based on firmware tables, which some manufacturers fill in incorrectly.";
    let finding = match &inv.memory {
        Reading::Available { value: m, .. } => memory_configuration(m, limits),
        r => Finding::absent(r, limits),
    };
    b.add("memory.configuration", Memory, "Memory configuration", finding);

    if let Some((used, total)) = live.and_then(|l| l.memory_used_bytes.val().zip(l.memory_total_bytes.val())) {
        let percent = used as f64 / total.max(1) as f64 * 100.0;
        let status = if percent >= USAGE_WARNING { Status::Warning } else { Status::Passed };
        let text = format!("{percent:.0}% of {} is in use.", gib(total));
        let limits = "Depends on the programs that are open. It says nothing about the condition of the modules.";
        b.add("memory.usage", Memory, "Memory use", Finding::new(status, text, limits));
    }

    let limits = "Only a test that runs before Windows starts can check memory cells. One pass can miss rare errors.";
    let finding = match inv.events.get().map(|e| &e.memory_test) {
        Some(Reading::Available { value: t, .. }) if t.errors_found => Finding::new(
            Status::Critical,
            format!("Windows Memory Diagnostic found memory errors on {}.", day(&t.at)),
            limits,
        ),
        Some(Reading::Available { value: t, .. }) => Finding::new(
            Status::Passed,
            format!("Windows Memory Diagnostic found no errors on {}.", day(&t.at)),
            limits,
        ),
        _ => Finding::new(
            Status::NotTested,
            "No stored result of Windows Memory Diagnostic. Start it here; the computer restarts and the test takes 10 minutes or more.",
            limits,
        ),
    };
    b.add("memory.test", Memory, "Memory test", finding);
}

fn memory_configuration(m: &MemoryInfo, limits: &'static str) -> Finding {
    let Some(modules) = m.modules.get() else {
        return Finding::absent(&m.modules, limits);
    };
    let slow = modules.iter().find_map(|d| {
        let (rated, configured) = (d.rated_mts.val()?, d.configured_mts.val()?);
        (configured + 50 < rated).then_some((rated, configured))
    });
    let hidden = m.installed_bytes.val().zip(m.usable_bytes.val()).filter(|(i, u)| (*u as f64) < *i as f64 * 0.75);
    let finding = if let Some((installed, usable)) = hidden {
        Finding::new(
            Status::Warning,
            format!(
                "{} is installed but Windows can use only {}. A module may be faulty or badly seated, or memory is reserved for graphics.",
                gib(installed),
                gib(usable)
            ),
            limits,
        )
    } else if let Some((rated, configured)) = slow {
        Finding::new(
            Status::Warning,
            format!(
                "The memory is rated for {rated} MT/s but set to {configured} MT/s. Often a memory profile (XMP or EXPO) is switched off in the firmware settings, or the processor supports no more."
            ),
            limits,
        )
    } else {
        let list: Vec<String> = modules.iter().filter_map(|d| d.capacity_bytes.val()).map(gib).collect();
        Finding::new(Status::Passed, format!("{} module(s): {}.", modules.len(), list.join(" + ")), limits)
    };
    finding.fact("Slots", &m.slots_total, u32::to_string)
}

fn storage(b: &mut Builder, inv: &Inventory) {
    use DiagnosticCategory::Storage;
    let limits = "Health counters can be reset on refurbished drives. A clean result means no recorded problem, not a guarantee.";
    let Some(storage) = inv.storage.get() else {
        b.add("storage.health", Storage, "Drive health", Finding::absent(&inv.storage, limits));
        return;
    };
    for d in &storage.drives {
        let name = d.model.get().cloned().unwrap_or_else(|| format!("Drive {}", d.index));
        b.add(format!("storage.{}.health", d.index), Storage, format!("Drive health: {name}"), drive_health(d, limits));
    }
    for v in &storage.volumes {
        let Some((free, total)) = v.free_bytes.val().zip(v.total_bytes.val()).filter(|(_, t)| *t > 0) else { continue };
        if (free as f64) < total as f64 * FREE_SPACE_WARNING {
            let text = format!("Only {} of {} is free on {}.", gib(free), gib(total), v.mount);
            let limits = "Free space is about the files on the volume, not about the health of the drive.";
            b.add(
                format!("storage.space.{}", &v.mount[..1]),
                Storage,
                format!("Free space on {}", v.mount),
                Finding::new(Status::Warning, text, limits),
            );
        }
    }
    if let Some(e) = inv.events.get() {
        let limits = "Also counts errors of drives that are no longer connected, such as USB sticks.";
        let finding = match e.disk_errors.val() {
            Some(0) => Finding::new(
                Status::Passed,
                format!("Windows recorded no drive errors in {} days.", e.window_days),
                limits,
            ),
            Some(n) => Finding::new(
                Status::Warning,
                format!("Windows recorded {n} drive error(s) in {} days.", e.window_days),
                limits,
            ),
            None => Finding::absent(&e.disk_errors, limits),
        };
        b.add("storage.events", Storage, "Recorded drive errors", finding);
    }
}

fn drive_health(d: &Drive, limits: &'static str) -> Finding {
    let Some(h) = d.health.get() else {
        return Finding::absent(&d.health, limits);
    };
    let hdd = d.kind.val() == Some(DriveKind::Hdd);
    let mut critical: Vec<String> = Vec::new();
    let mut warning: Vec<String> = Vec::new();
    if h.self_assessment_ok.val() == Some(false) {
        critical.push("the drive itself predicts a failure".into());
    }
    critical.extend(h.warnings.get().into_iter().flatten().map(|w| lower_first(w)));
    if let Some(n) = h.uncorrectable_sectors.val().filter(|&n| n > 0) {
        critical.push(format!("{n} sector(s) could not be read"));
    }
    if let Some(n) = h.media_errors.val().filter(|&n| n > 0) {
        warning.push(format!("{n} media error(s) are recorded"));
    }
    if let Some(n) = h.pending_sectors.val().filter(|&n| n > 0) {
        warning.push(format!("{n} unstable sector(s) are waiting to be replaced"));
    }
    if let Some(n) = h.reallocated_sectors.val().filter(|&n| n > 0) {
        warning.push(format!("{n} damaged sector(s) have been replaced"));
    }
    match h.percentage_used.val() {
        Some(p) if p >= DRIVE_WEAR_CRITICAL => critical.push(format!("{p}% of the rated life is used")),
        Some(p) if p >= DRIVE_WEAR_WARNING => warning.push(format!("{p}% of the rated life is used")),
        _ => {}
    }
    if let Some(n) = h.power_on_hours.val().filter(|&n| hdd && n >= HDD_HOURS_WARNING) {
        warning.push(format!("it has run for {n} hours"));
    }
    let hot = if hdd { HDD_TEMPERATURE_WARNING } else { SSD_TEMPERATURE_WARNING };
    if let Some(t) = h.temperature_c.val().filter(|&t| t >= hot) {
        warning.push(format!("it is hot ({t} °C)"));
    }
    // The drive's own verdict is not enough. A pass needs the counters that reveal damage.
    let counters = h.media_errors.get().is_some() && h.percentage_used.get().is_some()
        || h.reallocated_sectors.get().is_some() && h.pending_sectors.get().is_some();

    let finding = if !critical.is_empty() {
        critical.extend(warning);
        Finding::new(
            Status::Critical,
            format!("Back up and do not rely on this drive: {}.", critical.join(", ")),
            limits,
        )
    } else if !warning.is_empty() {
        Finding::new(Status::Warning, format!("Needs attention: {}.", warning.join(", ")), limits)
    } else if counters {
        Finding::new(Status::Passed, "No damage, wear or failure is recorded by the drive.", limits)
    } else {
        Finding::new(
            Status::Unknown,
            "The drive reports no warning, but it does not reveal the counters that would show damage.",
            limits,
        )
    };
    finding
        .fact("Drive's own verdict", &h.self_assessment_ok, |ok| {
            if *ok { "No failure predicted" } else { "Failure predicted" }.into()
        })
        .fact("Temperature", &h.temperature_c, |t| format!("{t} °C"))
        .fact("Power-on time", &h.power_on_hours, |v| format!("{v} hours"))
        .fact("Total written", &h.host_writes_bytes, |v| format!("{:.1} TB", *v as f64 / 1e12))
        .fact("Rated life used", &h.percentage_used, |v| format!("{v}%"))
        .fact("Reallocated sectors", &h.reallocated_sectors, u64::to_string)
        .fact("Pending sectors", &h.pending_sectors, u64::to_string)
}

fn battery(b: &mut Builder, inv: &Inventory) {
    use DiagnosticCategory::Battery;
    let limits = "Capacity is the battery controller's own estimate. Swelling and sudden shutdowns can only be found by inspection and use.";
    let form = inv.system.get().and_then(|s| s.form_factor.val());
    let Some(batteries) = inv.batteries.get() else {
        b.add("battery.capacity", Battery, "Battery capacity", Finding::absent(&inv.batteries, limits));
        return;
    };
    if batteries.is_empty() {
        let finding = if matches!(form, Some(FormFactor::Laptop | FormFactor::Tablet)) {
            Finding::new(
                Status::Warning,
                "This is a portable computer, but no battery is detected. It may be missing, dead or disconnected.",
                limits,
            )
        } else {
            Finding::new(Status::Unsupported, "No battery is installed.", limits)
        };
        b.add("battery.capacity", Battery, "Battery capacity", finding);
    }
    for (i, x) in batteries.iter().enumerate() {
        let finding = match x.health_percent.val() {
            Some(h) if h < BATTERY_CRITICAL => Finding::new(
                Status::Critical,
                format!("{h:.0}% of the original capacity is left. Plan for a replacement."),
                limits,
            ),
            Some(h) if h < BATTERY_WARNING => Finding::new(
                Status::Warning,
                format!("{h:.0}% of the original capacity is left. Running time is noticeably shorter than when new."),
                limits,
            ),
            Some(h) => Finding::new(Status::Passed, format!("{h:.0}% of the original capacity is left."), limits),
            None => Finding::absent(&x.health_percent, limits),
        };
        let wh = |v: &u32| format!("{:.1} Wh", f64::from(*v) / 1000.0);
        b.add(
            format!("battery.{i}.capacity"),
            Battery,
            "Battery capacity",
            finding
                .fact("Design capacity", &x.design_mwh, wh)
                .fact("Full charge capacity", &x.full_charge_mwh, wh)
                .fact("Charge cycles", &x.cycle_count, u32::to_string),
        );
        let limits = "Connect and disconnect the charger, then read again to confirm that charging works.";
        let finding = match x.state.val() {
            Some(BatteryState::Critical) => Finding::new(Status::Warning, "The battery is almost empty.", limits),
            Some(BatteryState::Charging) => Finding::new(Status::Passed, "The battery is charging.", limits),
            Some(BatteryState::Discharging) => {
                Finding::new(Status::NotTested, "Running on battery. Connect the charger to test charging.", limits)
            }
            Some(BatteryState::Idle) => Finding::new(
                Status::NotTested,
                "Neither charging nor discharging. The battery is full or charging is paused.",
                limits,
            ),
            None => Finding::absent(&x.state, limits),
        };
        b.add(
            format!("battery.{i}.charging"),
            Battery,
            "Charging",
            finding.fact("Charge", &x.charge_percent, |c| format!("{c:.0}%")),
        );
    }
}

fn system(b: &mut Builder, inv: &Inventory) {
    use DiagnosticCategory::System;
    if let Some(e) = inv.events.get() {
        let limits = "Covers this installation of Windows only. A fresh installation has no history.";
        let finding = match e.hardware_errors.val() {
            Some(0) => Finding::new(
                Status::Passed,
                format!("Windows recorded no hardware errors in {} days.", e.window_days),
                limits,
            ),
            Some(n) => Finding::new(
                Status::Warning,
                format!(
                    "Windows recorded {n} hardware error(s) in {} days. Causes include unstable overclocking, memory, the processor and the motherboard.",
                    e.window_days
                ),
                limits,
            ),
            None => Finding::absent(&e.hardware_errors, limits),
        };
        b.add("system.hardware_errors", System, "Recorded hardware errors", finding);
        let finding = match e.unexpected_shutdowns.val() {
            Some(n) if n >= SHUTDOWN_WARNING => Finding::new(
                Status::Warning,
                format!("The computer lost power or froze {n} times in {} days.", e.window_days),
                "Power cuts and holding the power button look the same as a fault.",
            ),
            Some(n) => {
                Finding::new(Status::Passed, format!("{n} unexpected shutdown(s) in {} days.", e.window_days), limits)
            }
            None => Finding::absent(&e.unexpected_shutdowns, limits),
        };
        b.add("system.shutdowns", System, "Unexpected shutdowns", finding);
    }
    let limits = "Finds devices that Windows sees. A part that is completely dead or unplugged is not listed at all.";
    let finding = match &inv.problem_devices {
        Reading::Available { value: list, .. } => {
            // Code 22 is a deliberate choice of the user.
            let problems = list.iter().filter(|d| d.code != 22).count();
            let mut f = if problems == 0 {
                Finding::new(Status::Passed, "Device Manager reports no problem.", limits)
            } else {
                Finding::new(
                    Status::Warning,
                    format!("Device Manager reports a problem with {problems} device(s)."),
                    limits,
                )
            };
            f.facts = list
                .iter()
                .map(|d| Fact { label: d.name.clone(), value: format!("{} (code {})", d.meaning, d.code) })
                .collect();
            f
        }
        r => Finding::absent(r, limits),
    };
    b.add("system.devices", System, "Devices and drivers", finding);

    let Some(board) = inv.board.get() else { return };
    let limits = "Describes the current settings. They can usually be changed in the firmware setup.";
    let (tpm, secure) = (board.tpm_version.get().map(String::as_str), board.secure_boot.val());
    let finding = match (tpm, secure) {
        (Some("2.0"), Some(true)) => Finding::new(Status::Passed, "TPM 2.0 is present and Secure Boot is on.", limits),
        (Some("2.0"), Some(false)) => {
            Finding::new(Status::Warning, "TPM 2.0 is present, but Secure Boot is off.", limits)
        }
        (Some(v), _) if v != "2.0" => {
            Finding::new(Status::Warning, format!("TPM {v} is present. Windows 11 requires TPM 2.0."), limits)
        }
        (None, _) if matches!(board.tpm_version, Reading::NotSupported { .. }) => {
            Finding::new(Status::Warning, "No TPM is active. Windows 11 requires TPM 2.0.", limits)
        }
        _ => Finding::new(Status::Unknown, "The security features could not be read completely.", limits),
    };
    b.add("system.security", System, "TPM and Secure Boot", finding);
}

/// 1024-based, as memory is sold and as Windows shows volumes.
pub fn gib(bytes: u64) -> String {
    let gb = bytes as f64 / (1u64 << 30) as f64;
    match gb {
        g if g < 1.0 => format!("{:.0} MB", g * 1024.0),
        g if g < 10.0 && g.fract() > 0.05 => format!("{g:.1} GB"),
        g => format!("{g:.0} GB"),
    }
}

fn lower_first(text: &str) -> String {
    let mut c = text.chars();
    c.next().map_or_else(String::new, |f| f.to_lowercase().chain(c).collect())
}

fn day(iso: &str) -> &str {
    iso.get(..10).unwrap_or(iso)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::{desktop, laptop, minimal};

    fn status(results: &[DiagnosticResult], id: &str) -> Status {
        results.iter().find(|r| r.id == id).unwrap_or_else(|| panic!("no {id}")).status
    }

    #[test]
    fn laptop_findings() {
        let r = evaluate(&laptop(), None);
        assert_eq!(status(&r, "storage.0.health"), Status::Passed);
        assert_eq!(status(&r, "battery.0.capacity"), Status::Warning);
        assert_eq!(status(&r, "battery.0.charging"), Status::NotTested);
        assert_eq!(status(&r, "memory.test"), Status::NotTested);
        assert_eq!(status(&r, "system.security"), Status::Passed);
    }

    #[test]
    fn self_verdict_alone_does_not_hide_damage() {
        let inv = desktop();
        let drive = &inv.storage.get().unwrap().drives[1];
        assert_eq!(drive.health.get().unwrap().self_assessment_ok.val(), Some(true));
        let r = evaluate(&inv, None);
        assert_eq!(status(&r, "storage.1.health"), Status::Critical);
        assert_eq!(status(&r, "memory.configuration"), Status::Warning);
        assert_eq!(status(&r, "system.devices"), Status::Warning);
        assert_eq!(status(&r, "battery.capacity"), Status::Unsupported);
    }

    #[test]
    fn missing_data_is_never_a_pass() {
        let r = evaluate(&minimal(), Some(&LiveSample::default()));
        assert!(!r.is_empty());
        assert!(r.iter().all(|x| x.status != Status::Passed), "{r:#?}");
    }

    #[test]
    fn processor_temperature_is_judged_only_when_read() {
        let judge = |reading| {
            let live = LiveSample { cpu_temperature_c: reading, ..Default::default() };
            status(&evaluate(&laptop(), Some(&live)), "cpu.temperature")
        };
        assert_eq!(judge(Reading::ok(94.0, "t")), Status::Passed);
        assert_eq!(judge(Reading::ok(CPU_TEMPERATURE_WARNING, "t")), Status::Warning);
        // Switched off or no driver: does not count as a check that was left out.
        assert_eq!(judge(Reading::unsupported("t")), Status::Unsupported);
        assert_eq!(judge(Reading::needs_admin("t")), Status::NotTested);
    }

    #[test]
    fn verdict_without_counters_is_unknown() {
        let mut inv = laptop();
        let Reading::Available { value: s, .. } = &mut inv.storage else { unreachable!() };
        s.drives[0].health =
            Reading::ok(DriveHealth { self_assessment_ok: Reading::ok(true, "t"), ..Default::default() }, "t");
        assert_eq!(status(&evaluate(&inv, None), "storage.0.health"), Status::Unknown);
    }

    #[test]
    fn laptop_without_battery_is_suspicious() {
        let mut inv = laptop();
        inv.batteries = Reading::ok(vec![], "t");
        assert_eq!(status(&evaluate(&inv, None), "battery.capacity"), Status::Warning);
    }

    #[test]
    fn needs_admin_is_not_tested() {
        let mut inv = laptop();
        let Reading::Available { value: s, .. } = &mut inv.storage else { unreachable!() };
        s.drives[0].health = Reading::needs_admin("x");
        assert_eq!(status(&evaluate(&inv, None), "storage.0.health"), Status::NotTested);
    }
}
