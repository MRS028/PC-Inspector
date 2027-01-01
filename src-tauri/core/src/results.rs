//! Puts every measured or recorded value next to the value that a healthy computer should reach, so that a buyer sees
//! a comparison without entering anything. The limits are documented in docs/ASSESSMENT_METHODOLOGY.md.
//!
//! A value that could not be read has no verdict: it is never shown as good.

use crate::diagnostics::{
    BATTERY_CRITICAL, BATTERY_WARNING, DRIVE_WEAR_CRITICAL, DRIVE_WEAR_WARNING, HDD_HOURS_WARNING,
    HDD_TEMPERATURE_WARNING, SHUTDOWN_WARNING, SSD_TEMPERATURE_WARNING,
};
use crate::model::*;

/// Lowest share of its speed that a processor should hold under constant load.
pub const HELD: f64 = 85.0;
/// Lowest share of the peak of one memory module that reading should reach.
const MEMORY_SHARE: f64 = 0.4;

/// Ids of the results that come from a speed test.
pub const LOAD: &str = "cpu.held";
pub const MEMORY: &str = "memory.read";
pub const FILES: &str = "storage.read";
pub const ACCESS: &str = "storage.random_read";

/// Lowest normal speed for large files in MB/s and for small accesses per second. Half or less of what usual models
/// of the kind reach in the same test, so that a slower power plan does not look like a fault.
fn drive_speed(kind: DriveKind) -> Option<(f64, f64)> {
    match kind {
        DriveKind::NvmeSsd => Some((1000.0, 2500.0)),
        DriveKind::SataSsd | DriveKind::Ssd => Some((250.0, 2500.0)),
        DriveKind::Hdd => Some((60.0, 40.0)),
        DriveKind::Usb | DriveKind::MemoryCard | DriveKind::Virtual | DriveKind::Other => None,
    }
}

struct Results(Vec<TestResult>);

impl Results {
    fn add(&mut self, id: &str, title: impl Into<String>, found: Option<(String, Status)>, expected: String) {
        let (found, status) = found.unwrap_or(("Unavailable".into(), Status::Unknown));
        self.0.push(TestResult { id: id.into(), title: title.into(), found, expected, status });
    }
    /// Results of a speed test. Without a run they are open, not unknown.
    fn speed(
        &mut self,
        id: &str,
        title: &str,
        run: Option<&BenchmarkRun>,
        metric: &str,
        least: Option<f64>,
        unit: &str,
    ) {
        let value = run.and_then(|r| r.metrics.iter().find(|m| m.id == metric)).map(|m| m.value);
        let text = |v: f64| if unit == "%" { format!("{v:.0}%") } else { format!("{v:.0} {unit}") };
        let found = match (value, least) {
            (None, _) => ("Not tested".into(), Status::NotTested),
            (Some(v), None) => (text(v), Status::Unknown),
            (Some(v), Some(least)) => (text(v), if v < least { Status::Warning } else { Status::Passed }),
        };
        let expected = least.map_or("Not known".into(), |l| format!("{} or more", text(l)));
        self.add(id, title, Some(found), expected);
    }
}

fn limit(bad: bool) -> Status {
    if bad { Status::Warning } else { Status::Passed }
}

pub fn compare(inv: &Inventory, benchmarks: &[BenchmarkRun]) -> Vec<TestResult> {
    let mut out = Results(vec![]);
    for (i, b) in inv.batteries.get().into_iter().flatten().enumerate() {
        let found = b.health_percent.val().map(|h| {
            let status = if h < BATTERY_CRITICAL { Status::Critical } else { limit(h < BATTERY_WARNING) };
            (format!("{h:.0}%"), status)
        });
        out.add(
            &format!("battery.{i}.capacity"),
            "Battery capacity left",
            found,
            format!("{BATTERY_WARNING:.0}% or more"),
        );
    }
    for d in inv.storage.get().into_iter().flat_map(|s| &s.drives) {
        if !matches!(d.kind.val(), Some(DriveKind::Usb | DriveKind::MemoryCard | DriveKind::Virtual)) {
            drive(&mut out, d);
        }
    }
    speeds(&mut out, inv, benchmarks);
    if let Some(e) = inv.events.get() {
        let days = e.window_days;
        let count = |n: Option<u32>, most: u32| n.map(|n| (n.to_string(), limit(n > most)));
        let none = || "0".to_owned();
        let title = |what: &str| format!("{what} in {days} days");
        out.add("events.hardware", title("Hardware errors"), count(e.hardware_errors.val(), 0), none());
        out.add("events.disk", title("Drive errors"), count(e.disk_errors.val(), 0), none());
        let most = SHUTDOWN_WARNING - 1;
        let found = count(e.unexpected_shutdowns.val(), most);
        out.add("events.shutdowns", title("Unexpected shutdowns"), found, format!("{most} or fewer"));
    }
    if let Some(list) = inv.problem_devices.get() {
        // Code 22 is a deliberate choice of the user.
        let n = list.iter().filter(|d| d.code != 22).count();
        out.add("system.devices", "Devices with a problem", Some((n.to_string(), limit(n > 0))), "0".into());
    }
    out.0
}

fn drive(out: &mut Results, d: &Drive) {
    let name = d.model.get().cloned().unwrap_or_else(|| format!("Drive {}", d.index));
    let Some(h) = d.health.get() else {
        out.add(&format!("storage.{}.health", d.index), format!("Drive health: {name}"), None, "No damage".into());
        return;
    };
    let hdd = d.kind.val() == Some(DriveKind::Hdd);
    let failing = h.self_assessment_ok.val() == Some(false) || h.warnings.get().is_some_and(|w| !w.is_empty());
    let unreadable = h.uncorrectable_sectors.val().unwrap_or(0);
    let counters = [&h.media_errors, &h.reallocated_sectors, &h.pending_sectors];
    let damage = counters.iter().filter_map(|r| r.val()).sum::<u64>() + unreadable;
    let found = if failing {
        Some(("Failure predicted".into(), Status::Critical))
    } else if damage > 0 {
        let status = if unreadable > 0 { Status::Critical } else { Status::Warning };
        Some((format!("{damage} error(s)"), status))
    } else if h.media_errors.get().is_some()
        || h.reallocated_sectors.get().is_some() && h.pending_sectors.get().is_some()
    {
        Some(("No damage".into(), Status::Passed))
    } else {
        None
    };
    out.add(&format!("storage.{}.health", d.index), format!("Drive health: {name}"), found, "No damage".into());
    if let Some(p) = h.percentage_used.val() {
        let status = if p >= DRIVE_WEAR_CRITICAL { Status::Critical } else { limit(p >= DRIVE_WEAR_WARNING) };
        let title = format!("Drive life used: {name}");
        out.add(
            &format!("storage.{}.life", d.index),
            title,
            Some((format!("{p}%"), status)),
            format!("Below {DRIVE_WEAR_WARNING}%"),
        );
    }
    if let Some(hours) = h.power_on_hours.val().filter(|_| hdd) {
        out.add(
            &format!("storage.{}.hours", d.index),
            format!("Drive running time: {name}"),
            Some((format!("{hours} hours"), limit(hours >= HDD_HOURS_WARNING))),
            format!("Below {HDD_HOURS_WARNING} hours"),
        );
    }
    if let Some(t) = h.temperature_c.val() {
        let hot = if hdd { HDD_TEMPERATURE_WARNING } else { SSD_TEMPERATURE_WARNING };
        out.add(
            &format!("storage.{}.temperature", d.index),
            format!("Drive temperature: {name}"),
            Some((format!("{t} °C"), limit(t >= hot))),
            format!("Below {hot} °C"),
        );
    }
}

fn speeds(out: &mut Results, inv: &Inventory, benchmarks: &[BenchmarkRun]) {
    let run = |kind| benchmarks.iter().find(|b| b.kind == kind);
    out.speed(LOAD, "Processor speed kept under load", run(BenchmarkKind::CpuMulti), "held", Some(HELD), "%");
    // One module moves 8 bytes per transfer. More modules are faster, so this is the least that can be expected.
    let speed = inv.memory.get().and_then(|m| m.modules.get()).and_then(|all| {
        all.iter().filter_map(|m| m.configured_mts.val()).min().map(|mts| f64::from(mts) * 8.0 * MEMORY_SHARE)
    });
    out.speed(MEMORY, "Memory reading speed", run(BenchmarkKind::Memory), "memory_read", speed, "MB/s");
    let sequential = run(BenchmarkKind::StorageSequential);
    let random = run(BenchmarkKind::StorageRandom);
    let least = |run: Option<&BenchmarkRun>| drive_speed(tested_drive(inv, run)?);
    out.speed(FILES, "Drive speed, large files", sequential, "storage_read", least(sequential).map(|l| l.0), "MB/s");
    out.speed(ACCESS, "Drive speed, small files", random, "storage_random_read", least(random).map(|l| l.1), "IOPS");
}

/// The kind of the drive that held the test file, from the letter that the run recorded. Before a test it is the
/// drive of Windows, where the test will run.
fn tested_drive(inv: &Inventory, run: Option<&BenchmarkRun>) -> Option<DriveKind> {
    let letter = match run {
        Some(run) => run.config.split_once(" on ")?.1.get(..2)?,
        None => "C:",
    };
    let storage = inv.storage.get()?;
    let index = storage.volumes.iter().find(|v| v.mount.starts_with(letter))?.drive_index.val()?;
    storage.drives.iter().find(|d| d.index == index)?.kind.val()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::{desktop, laptop, minimal};

    fn bench(kind: BenchmarkKind, config: &str, metric: &str, value: f64) -> BenchmarkRun {
        BenchmarkRun {
            id: String::new(),
            at: String::new(),
            suite_version: 1,
            kind,
            config: config.into(),
            metrics: vec![Metric {
                id: metric.into(),
                label: String::new(),
                value,
                unit: String::new(),
                higher_is_better: true,
            }],
            elapsed_ms: 1,
            temperature_start_c: None,
            temperature_end_c: None,
            cpu_model: None,
        }
    }
    fn of<'a>(all: &'a [TestResult], id: &str) -> &'a TestResult {
        all.iter().find(|r| r.id == id).unwrap_or_else(|| panic!("no result {id}"))
    }

    #[test]
    fn recorded_values_stand_next_to_their_limits() {
        let all = compare(&laptop(), &[]);
        let life = of(&all, "storage.0.life");
        assert_eq!((life.found.as_str(), life.expected.as_str(), life.status), ("14%", "Below 80%", Status::Passed));
        assert_eq!(of(&all, "battery.0.capacity").status, Status::Warning);
        assert_eq!(of(&all, "events.shutdowns").status, Status::Passed);
        let desk = compare(&desktop(), &[]);
        assert_eq!(of(&desk, "events.hardware").status, Status::Warning);
        assert!(desk.iter().all(|r| !r.id.starts_with("battery.")));
    }

    #[test]
    fn speeds_are_judged_by_the_kind_of_the_tested_drive() {
        let speed = |value, config: &str| {
            let run = bench(BenchmarkKind::StorageSequential, config, "storage_read", value);
            of(&compare(&laptop(), &[run]), FILES).clone()
        };
        let good = speed(2400.0, "512 MiB file on C:, 3 s per test");
        assert_eq!((good.found.as_str(), good.status), ("2400 MB/s", Status::Passed));
        assert_eq!(good.expected, "1000 MB/s or more");
        assert_eq!(speed(300.0, "512 MiB file on C:, 3 s per test").status, Status::Warning);
        // A drive that is not known is not judged.
        assert_eq!(speed(300.0, "512 MiB file on X:, 3 s per test").status, Status::Unknown);
        assert_eq!(speed(300.0, "512 MiB file, 3 s per test").status, Status::Unknown);
    }

    #[test]
    fn load_and_memory() {
        let runs = [
            bench(BenchmarkKind::CpuMulti, "", "held", 71.0),
            bench(BenchmarkKind::Memory, "", "memory_read", 30_000.0),
        ];
        let all = compare(&laptop(), &runs);
        assert_eq!(of(&all, LOAD).status, Status::Warning);
        assert_eq!(of(&all, MEMORY).status, Status::Passed);
        assert_eq!(of(&all, MEMORY).expected, "10240 MB/s or more");
        // A short run does not say whether the speed is held.
        let short = [bench(BenchmarkKind::CpuMulti, "", "cpu_multi", 5.0)];
        assert_eq!(of(&compare(&laptop(), &short), LOAD).status, Status::NotTested);
    }

    #[test]
    fn nothing_known_is_never_good() {
        assert!(compare(&minimal(), &[]).iter().all(|r| r.status != Status::Passed));
    }
}
