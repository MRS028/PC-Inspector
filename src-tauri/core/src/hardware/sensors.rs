//! Live values. Everything here is cheap enough to run every second.

use super::cpu_temperature::CpuTemperature;
use super::pdh::{Counter, Query};
use super::{battery, cpu, gpu, memory, operating_system};
use crate::model::{GpuLive, LiveSample, Reading, ThermalZone};
use std::collections::HashMap;
use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::Threading::GetSystemTimes;

const COUNTER: &str = "Windows performance counter";
const FIRST: &str = "Needs a second sample.";

struct Counters {
    query: Query,
    performance: Option<Counter>,
    limit: Option<Counter>,
    zones: Option<Counter>,
    gpu_engine: Option<Counter>,
    gpu_memory: Option<Counter>,
}

struct Live {
    counters: Option<Counters>,
    base_mhz: Option<u32>,
    kernel: Option<gpu::Kernel>,
    adapters: Vec<gpu::Adapter>,
}

// SAFETY: contains only counter handles, function pointers and plain data; access is serialised by the caller's mutex.
unsafe impl Send for Live {}

/// Keeps the state that rates need between two samples. Created on first use.
#[derive(Default)]
pub struct Monitor {
    live: Option<Live>,
    times: Option<(u64, u64)>,
    temperature: CpuTemperature,
}

impl Live {
    fn start() -> Self {
        let counters = Query::new().map(|query| {
            let c = Counters {
                performance: query.add(r"\Processor Information(_Total)\% Processor Performance"),
                limit: query.add(r"\Processor Information(_Total)\% Performance Limit"),
                zones: query.add(r"\Thermal Zone Information(*)\Temperature"),
                gpu_engine: query.add(r"\GPU Engine(*)\Utilization Percentage"),
                gpu_memory: query.add(r"\GPU Adapter Memory(*)\Dedicated Usage"),
                query,
            };
            c.query.collect();
            c
        });
        Self {
            counters,
            base_mhz: cpu::base_mhz(),
            kernel: gpu::Kernel::load(),
            adapters: gpu::adapters().unwrap_or_default(),
        }
    }
}

/// Idle and total processor time in 100 ns units.
fn system_times() -> Option<(u64, u64)> {
    let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
    // SAFETY: writes to live locals.
    unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.ok()?;
    let n = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
    // Kernel time includes idle time.
    Some((n(idle), n(kernel) + n(user)))
}

/// Sums each engine over all processes and returns the busiest engine per adapter, as Task Manager does.
fn gpu_load(samples: Vec<(String, f64)>) -> HashMap<String, f64> {
    let mut engines: HashMap<(String, String), f64> = HashMap::new();
    for (name, value) in samples {
        // pid_1234_luid_0x00000000_0x0000D1F8_phys_0_eng_3_engtype_3D
        let Some(at) = name.find("luid_") else { continue };
        let Some((luid, engine)) = name[at..].split_once("_phys_") else { continue };
        *engines.entry((luid.to_uppercase(), engine.to_owned())).or_default() += value;
    }
    let mut out: HashMap<String, f64> = HashMap::new();
    for ((luid, _), value) in engines {
        let max = out.entry(luid).or_default();
        *max = max.max(value.min(100.0));
    }
    out
}

impl Monitor {
    /// `cpu_temperature` is the user's permission to ask the PawnIO driver.
    pub fn sample(&mut self, cpu_temperature: bool) -> LiveSample {
        let first = self.live.is_none();
        let live = self.live.get_or_insert_with(Live::start);
        let now = system_times();
        let cpu_percent = match (self.times, now) {
            (Some((idle0, total0)), Some((idle1, total1))) if total1 > total0 => {
                let busy = 1.0 - (idle1 - idle0) as f64 / (total1 - total0) as f64;
                Reading::ok((busy * 1000.0).round().clamp(0.0, 1000.0) / 10.0, "Windows processor times")
            }
            (_, Some(_)) => Reading::missing(FIRST),
            _ => Reading::missing("Windows did not return processor times."),
        };
        self.times = now.or(self.times);

        let counters = live.counters.as_ref().filter(|c| !first && c.query.collect());
        let value = |pick: fn(&Counters) -> Option<Counter>| counters.and_then(pick).and_then(Counter::value);
        let missing = if first { FIRST } else { "This performance counter is not available on this computer." };
        let mhz = value(|c| c.performance)
            .filter(|p| *p > 0.0)
            .zip(live.base_mhz)
            .map(|(p, b)| (p / 100.0 * f64::from(b)).round());
        let engine = counters.and_then(|c| c.gpu_engine).map(Counter::values).unwrap_or_default();
        let load = (!engine.is_empty()).then(|| gpu_load(engine));
        let used = counters.and_then(|c| c.gpu_memory).map(Counter::values).unwrap_or_default();
        let gpus = live
            .adapters
            .iter()
            .map(|a| {
                let id = a.id();
                let key = id.to_uppercase();
                let data = live.kernel.as_ref().map(|k| k.read(a.luid)).unwrap_or_default();
                let driver = |v: Option<f64>| {
                    Reading::from_option(v, "Graphics kernel driver", "The graphics driver does not report this value.")
                };
                let memory: f64 = used.iter().filter(|(n, _)| n.to_uppercase().starts_with(&key)).map(|(_, v)| v).sum();
                GpuLive {
                    model: a.model(),
                    utilization_percent: Reading::from_option(
                        // An idle adapter may have no engine instance at all.
                        load.as_ref().map(|l| (l.get(&key).copied().unwrap_or(0.0) * 10.0).round() / 10.0),
                        COUNTER,
                        missing,
                    ),
                    temperature_c: driver(data.temperature_c),
                    core_mhz: driver(data.core_mhz),
                    memory_mhz: driver(data.memory_mhz),
                    dedicated_used_bytes: Reading::from_option(
                        (!used.is_empty()).then_some(memory as u64),
                        COUNTER,
                        missing,
                    ),
                    id,
                }
            })
            .collect();
        let zones: Vec<ThermalZone> = counters
            .and_then(|c| c.zones)
            .map(Counter::values)
            .unwrap_or_default()
            .into_iter()
            .map(|(name, kelvin)| ThermalZone { name: name.replace(r"\_TZ.", ""), celsius: (kelvin - 273.15).round() })
            .filter(|z| (1.0..=130.0).contains(&z.celsius))
            .collect();
        let memory = memory::status();
        LiveSample {
            at: chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, false),
            uptime_seconds: Reading::ok(operating_system::uptime_seconds(), "Windows"),
            cpu_percent,
            cpu_mhz: Reading::from_option(mhz, "Windows performance counter x base clock", missing),
            cpu_temperature_c: self.temperature.read(cpu_temperature),
            cpu_limit_percent: Reading::from_option(
                value(|c| c.limit).filter(|v| (1.0..=100.0).contains(v)),
                COUNTER,
                missing,
            ),
            memory_used_bytes: Reading::from_option(
                memory.map(|(t, a)| t - a),
                "Windows",
                "Windows did not return memory usage.",
            ),
            memory_total_bytes: Reading::from_option(
                memory.map(|m| m.0),
                "Windows",
                "Windows did not return memory usage.",
            ),
            gpus,
            thermal_zones: Reading::from_option(
                (!zones.is_empty()).then_some(zones),
                "ACPI thermal zone",
                "The firmware exposes no usable thermal zone.",
            ),
            battery_percent: Reading::from_option(
                battery::charge_percent(),
                "Windows power status",
                "No battery is present.",
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::gpu_load;

    #[test]
    fn busiest_engine_wins_across_processes() {
        let load = gpu_load(vec![
            ("pid_1_luid_0x0_0xA_phys_0_eng_0_engtype_3D".into(), 20.0),
            ("pid_2_luid_0x0_0xA_phys_0_eng_0_engtype_3D".into(), 15.0),
            ("pid_1_luid_0x0_0xA_phys_0_eng_1_engtype_Copy".into(), 5.0),
            ("garbage".into(), 99.0),
        ]);
        assert_eq!(load.get("LUID_0X0_0XA"), Some(&35.0));
        assert_eq!(load.len(), 1);
    }
}
