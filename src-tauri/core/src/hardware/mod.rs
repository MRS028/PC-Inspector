//! Hardware collection. Public API is the same on every platform; collectors exist for Windows only.

#[cfg(not(windows))]
use crate::model::LiveSample;
use crate::model::{Inventory, Reading};

#[cfg(not(windows))]
const REASON: &str = "Hardware can only be inspected on Windows.";

#[cfg(not(windows))]
pub fn collect() -> Inventory {
    fn no<T>() -> Reading<T> {
        Reading::unsupported(REASON)
    }
    Inventory {
        collected_at: crate::now(),
        elevated: false,
        system: no(),
        os: no(),
        cpu: no(),
        gpus: no(),
        memory: no(),
        board: no(),
        storage: no(),
        displays: no(),
        batteries: no(),
        network: no(),
        problem_devices: no(),
        events: no(),
    }
}

#[cfg(not(windows))]
#[derive(Default)]
pub struct Monitor(());

#[cfg(not(windows))]
impl Monitor {
    pub fn sample(&mut self, _cpu_temperature: bool) -> LiveSample {
        fn no<T>() -> Reading<T> {
            Reading::unsupported(REASON)
        }
        LiveSample {
            at: crate::now(),
            uptime_seconds: no(),
            cpu_percent: no(),
            cpu_mhz: no(),
            cpu_temperature_c: no(),
            cpu_limit_percent: no(),
            memory_used_bytes: no(),
            memory_total_bytes: no(),
            gpus: vec![],
            thermal_zones: no(),
            battery_percent: no(),
        }
    }
}

pub mod actions;
#[cfg(windows)]
mod battery;
#[cfg(windows)]
mod cpu;
#[cfg(windows)]
mod cpu_temperature;
#[cfg(windows)]
mod display;
#[cfg(windows)]
mod events;
#[cfg(windows)]
mod firmware;
#[cfg(windows)]
mod gpu;
#[cfg(windows)]
mod memory;
#[cfg(windows)]
mod motherboard;
#[cfg(windows)]
mod network;
#[cfg(windows)]
mod operating_system;
#[cfg(windows)]
mod pdh;
#[cfg(windows)]
mod sensors;
#[cfg(windows)]
mod storage;
#[cfg(windows)]
mod win;
#[cfg(windows)]
pub use sensors::Monitor;

#[cfg(windows)]
pub fn is_elevated() -> bool {
    win::is_elevated()
}
#[cfg(not(windows))]
pub fn is_elevated() -> bool {
    false
}

/// A collector on its own thread. A faulty driver can block or crash one section, never the whole inspection.
#[cfg(windows)]
struct Task<T> {
    name: &'static str,
    result: std::sync::mpsc::Receiver<Reading<T>>,
}

#[cfg(windows)]
impl<T: Send + 'static> Task<T> {
    const TIMEOUT: std::time::Duration = std::time::Duration::from_secs(25);

    fn run(name: &'static str, work: impl FnOnce() -> Reading<T> + Send + 'static) -> Self {
        let (sender, result) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let started = std::time::Instant::now();
            let _ = sender.send(work());
            tracing::debug!(collector = name, elapsed_ms = started.elapsed().as_millis() as u64, "finished");
        });
        Self { name, result }
    }

    fn wait(self) -> Reading<T> {
        use std::sync::mpsc::RecvTimeoutError;
        match self.result.recv_timeout(Self::TIMEOUT) {
            Ok(reading) => reading,
            Err(RecvTimeoutError::Timeout) => {
                tracing::error!(collector = self.name, "timed out");
                Reading::missing("A device did not answer in time.")
            }
            Err(RecvTimeoutError::Disconnected) => {
                tracing::error!(collector = self.name, "panicked");
                Reading::missing("Reading this section failed. Details are in the log file.")
            }
        }
    }
}

#[cfg(windows)]
pub fn collect() -> Inventory {
    use std::sync::Arc;
    let firmware = Arc::new(firmware::Firmware::read());
    let cpu = Task::run("cpu", {
        let f = firmware.clone();
        move || Reading::ok(cpu::collect(&f), "CPUID, Windows and firmware")
    });
    let memory = Task::run("memory", {
        let f = firmware.clone();
        move || Reading::ok(memory::collect(&f), "Windows and firmware")
    });
    let board = Task::run("motherboard", {
        let f = firmware.clone();
        move || Reading::ok(motherboard::collect(&f), "Windows and firmware")
    });
    let os = Task::run("operating_system", || Reading::ok(operating_system::collect(), "Windows"));
    let gpus = Task::run("gpu", gpu::collect);
    let storage = Task::run("storage", || Reading::ok(storage::collect(), "Windows storage driver"));
    let displays = Task::run("display", display::collect);
    let batteries = Task::run("battery", battery::collect);
    let network = Task::run("network", network::collect);
    let problem_devices = Task::run("problem_devices", events::problem_devices);
    let events = Task::run("events", || Reading::ok(events::collect(), "Windows System event log"));

    let batteries = batteries.wait();
    let has_battery = batteries.get().is_some_and(|b| !b.is_empty());
    Inventory {
        collected_at: crate::now(),
        elevated: is_elevated(),
        system: Reading::ok(firmware::system(&firmware, has_battery), "Firmware (SMBIOS)"),
        os: os.wait(),
        cpu: cpu.wait(),
        gpus: gpus.wait(),
        memory: memory.wait(),
        board: board.wait(),
        storage: storage.wait(),
        displays: displays.wait(),
        batteries,
        network: network.wait(),
        problem_devices: problem_devices.wait(),
        events: events.wait(),
    }
}

/// Physical memory that is not in use, in bytes.
#[cfg(windows)]
pub fn free_memory() -> Option<u64> {
    memory::status().map(|(_, free)| free)
}

/// Bytes the current user can still write to the volume of this folder.
#[cfg(windows)]
pub fn free_space(dir: &std::path::Path) -> Option<u64> {
    let mut free = 0;
    // SAFETY: the path outlives the call and the output is a valid 64-bit integer.
    unsafe {
        windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(
            &windows::core::HSTRING::from(dir),
            Some(&mut free),
            None,
            None,
        )
    }
    .ok()?;
    Some(free)
}
#[cfg(not(windows))]
pub fn free_space(_dir: &std::path::Path) -> Option<u64> {
    None
}
