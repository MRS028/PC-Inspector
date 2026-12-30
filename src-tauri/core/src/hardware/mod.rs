//! Hardware collection. Public API is the same on every platform; collectors exist for Windows only.

use crate::model::{Inventory, LiveSample, Reading};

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
pub struct Monitor;

#[cfg(not(windows))]
impl Monitor {
    pub fn sample(&mut self) -> LiveSample {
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

#[cfg(windows)]
pub fn collect() -> Inventory {
    Inventory { collected_at: crate::now(), ..Default::default() }
}

#[cfg(windows)]
#[derive(Default)]
pub struct Monitor;

#[cfg(windows)]
impl Monitor {
    pub fn sample(&mut self) -> LiveSample {
        let _: Reading<()>;
        LiveSample { at: crate::now(), ..Default::default() }
    }
}
