use super::firmware::Firmware;
use super::win::registry;
use crate::model::{CpuInfo, Reading};
use crate::parse::{clean, cpu_name};
use raw_cpuid::CpuId;
use windows::Win32::System::Power::{CallNtPowerInformation, PROCESSOR_POWER_INFORMATION, ProcessorInformation};
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::{IsProcessorFeaturePresent, PROCESSOR_FEATURE_ID};

const KEY: &str = r"HARDWARE\DESCRIPTION\System\CentralProcessor\0";
const CPUID: &str = "CPUID";
const TOPOLOGY: &str = "Windows processor topology";

#[derive(Default)]
struct Topology {
    cores: u32,
    threads: u32,
    l1_data: u32,
    l1_instruction: u32,
    l2: u32,
    l3: u32,
}

fn topology() -> Option<Topology> {
    let mut size = 0u32;
    let mut out = Topology::default();
    // SAFETY: records are variable sized; `Size` of each record is used to reach the next and is bounds checked.
    unsafe {
        let _ = GetLogicalProcessorInformationEx(RelationAll, None, &mut size);
        let mut buffer = vec![0u64; (size as usize).div_ceil(8)];
        let base = buffer.as_mut_ptr().cast::<u8>();
        GetLogicalProcessorInformationEx(RelationAll, Some(base.cast()), &mut size).ok()?;
        let mut at = 0usize;
        while at + 8 <= size as usize {
            let item = &*base.add(at).cast::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX>();
            if item.Size == 0 {
                break;
            }
            if item.Relationship == RelationProcessorCore {
                out.cores += 1;
                let p = &item.Anonymous.Processor;
                let groups = std::slice::from_raw_parts(p.GroupMask.as_ptr(), p.GroupCount.max(1).into());
                out.threads += groups.iter().map(|g| g.Mask.count_ones()).sum::<u32>();
            } else if item.Relationship == RelationCache {
                let c = &item.Anonymous.Cache;
                let kb = c.CacheSize / 1024;
                match c.Level {
                    1 if c.Type == CacheData => out.l1_data += kb,
                    1 if c.Type == CacheInstruction => out.l1_instruction += kb,
                    2 => out.l2 += kb,
                    3 => out.l3 += kb,
                    _ => {}
                }
            }
            at += item.Size as usize;
        }
    }
    (out.cores > 0).then_some(out)
}

pub fn base_mhz() -> Option<u32> {
    registry::number(KEY, "~MHz").filter(|&m| m > 0)
}

fn max_mhz(threads: u32) -> Option<u32> {
    let mut info = vec![PROCESSOR_POWER_INFORMATION::default(); threads.max(1) as usize];
    let bytes = size_of_val(info.as_slice()) as u32;
    // SAFETY: one record per logical processor, as documented.
    let status =
        unsafe { CallNtPowerInformation(ProcessorInformation, None, 0, Some(info.as_mut_ptr().cast()), bytes) };
    status.ok().ok()?;
    info.iter().map(|p| p.MaxMhz).max().filter(|&m| m > 0)
}

pub fn architecture() -> Option<&'static str> {
    let mut info = SYSTEM_INFO::default();
    // SAFETY: writes to a live local.
    unsafe {
        GetNativeSystemInfo(&mut info);
        Some(match info.Anonymous.Anonymous.wProcessorArchitecture {
            PROCESSOR_ARCHITECTURE_AMD64 => "x64",
            PROCESSOR_ARCHITECTURE_ARM64 => "ARM64",
            PROCESSOR_ARCHITECTURE_INTEL => "x86",
            _ => return None,
        })
    }
}

pub fn collect(firmware: &Firmware) -> CpuInfo {
    let cpuid = CpuId::new();
    let brand = cpuid
        .get_processor_brand_string()
        .and_then(|b| clean(b.as_str()))
        .or_else(|| registry::text(KEY, "ProcessorNameString"));
    let (family, generation) = brand.as_deref().map(cpu_name::classify).unwrap_or_default();
    let vendor = cpuid.get_vendor_info().map(|v| match v.as_str() {
        "GenuineIntel" => "Intel".to_owned(),
        "AuthenticAMD" => "AMD".to_owned(),
        other => other.to_owned(),
    });
    let topology = topology();
    let field = |f: fn(&Topology) -> u32, missing: &str| {
        Reading::from_option(topology.as_ref().map(f).filter(|&v| v > 0), TOPOLOGY, missing)
    };
    let threads = topology.as_ref().map_or(1, |t| t.threads);
    let features = cpuid.get_feature_info();
    let frequency = cpuid.get_processor_frequency_info();
    let turbo = frequency.as_ref().map(|f| u32::from(f.processor_max_frequency())).filter(|&m| m > 0);
    let base = frequency.as_ref().map(|f| u32::from(f.processor_base_frequency())).filter(|&m| m > 0);
    let hypervisor = features.as_ref().is_some_and(|f| f.has_hypervisor());
    let hardware_virtualization = features
        .as_ref()
        .map(|f| f.has_vmx() || cpuid.get_extended_processor_and_feature_identifiers().is_some_and(|e| e.has_svm()));
    // SAFETY: no pointers involved. 21 is PF_VIRT_FIRMWARE_ENABLED.
    let firmware_virtualization = unsafe { IsProcessorFeaturePresent(PROCESSOR_FEATURE_ID(21)) }.as_bool();

    CpuInfo {
        vendor: Reading::from_option(vendor, CPUID, "The processor does not identify its manufacturer."),
        model: Reading::from_option(brand, CPUID, "The processor does not report a model name."),
        family: Reading::from_option(family, "Model name", "The model name does not follow a known pattern."),
        generation: Reading::from_option(
            generation,
            "Model name",
            "The generation cannot be derived reliably from the model name.",
        ),
        architecture: Reading::from_option(
            architecture().map(String::from),
            "Windows system information",
            "Unknown architecture.",
        ),
        signature: Reading::from_option(
            features
                .as_ref()
                .map(|f| format!("Family {}, model {}, stepping {}", f.family_id(), f.model_id(), f.stepping_id())),
            CPUID,
            "CPUID is not available.",
        ),
        socket: firmware.text(|s| s.cpu_socket.clone()),
        physical_cores: field(|t| t.cores, "Windows did not return the processor topology."),
        logical_processors: field(|t| t.threads, "Windows did not return the processor topology."),
        base_mhz: match base {
            Some(m) => Reading::ok(m, CPUID),
            None => Reading::from_option(base_mhz(), "Windows registry", "The base clock is not reported."),
        },
        max_mhz: match (turbo, max_mhz(threads)) {
            (Some(m), _) => Reading::ok(m, CPUID),
            // Without turbo information Windows returns the nominal clock, which would be misleading.
            (None, Some(m)) if base_mhz().is_some_and(|b| m > b + 50) => Reading::ok(m, "Windows power information"),
            _ => Reading::missing("This processor does not report its maximum turbo clock."),
        },
        l1_data_kb: field(|t| t.l1_data, "Cache information is not reported."),
        l1_instruction_kb: field(|t| t.l1_instruction, "Cache information is not reported."),
        l2_kb: field(|t| t.l2, "Cache information is not reported."),
        l3_kb: field(|t| t.l3, "This processor reports no level 3 cache."),
        tdp_watts: Reading::unsupported("Windows and the processor do not expose the rated power."),
        virtualization_supported: match hardware_virtualization {
            Some(true) => Reading::ok(true, CPUID),
            _ if hypervisor => Reading::missing("A running hypervisor hides this feature."),
            Some(false) => Reading::ok(false, CPUID),
            None => Reading::missing("CPUID is not available."),
        },
        virtualization_enabled: if firmware_virtualization || hypervisor {
            Reading::ok(true, "Windows processor features")
        } else {
            Reading::ok(false, "Windows processor features")
        },
        instruction_sets: Reading::from_option(instruction_sets(&cpuid), CPUID, "CPUID is not available."),
    }
}

fn instruction_sets(cpuid: &CpuId<raw_cpuid::CpuIdReaderNative>) -> Option<Vec<String>> {
    let f = cpuid.get_feature_info()?;
    let e = cpuid.get_extended_feature_info();
    let ext = |check: fn(&raw_cpuid::ExtendedFeatures) -> bool| e.as_ref().is_some_and(check);
    Some(
        [
            ("SSE2", f.has_sse2()),
            ("SSE4.1", f.has_sse41()),
            ("SSE4.2", f.has_sse42()),
            ("AES", f.has_aesni()),
            ("FMA3", f.has_fma()),
            ("AVX", f.has_avx()),
            ("AVX2", ext(|e| e.has_avx2())),
            ("AVX-512F", ext(|e| e.has_avx512f())),
            ("SHA", ext(|e| e.has_sha())),
        ]
        .into_iter()
        .filter(|(_, present)| *present)
        .map(|(name, _)| name.to_owned())
        .collect(),
    )
}
