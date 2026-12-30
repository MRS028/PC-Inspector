//! Evidence of past problems from the Windows System event log. Only counts and one test result are read.

use crate::model::{EventSummary, MemoryTest, ProblemDevice, Reading};
use windows::Win32::System::EventLog::*;
use windows::core::{HSTRING, Owned};

const DAYS: u32 = 30;
const SOURCE: &str = "Windows System event log";

fn query(filter: &str) -> Option<Owned<EVT_HANDLE>> {
    let flags = EvtQueryChannelPath.0 | EvtQueryReverseDirection.0;
    // SAFETY: valid strings; the handle is owned by the result.
    unsafe { Some(Owned::new(EvtQuery(None, &HSTRING::from("System"), &HSTRING::from(filter), flags).ok()?)) }
}

/// Handles are passed as integers by this interface and closed by the wrapper.
fn next(results: &EVT_HANDLE) -> Vec<Owned<EVT_HANDLE>> {
    let mut batch = [0isize; 64];
    let mut returned = 0u32;
    // SAFETY: at most `batch.len()` handles are written, and each is owned exactly once.
    unsafe {
        if EvtNext(*results, &mut batch, 2000, 0, &mut returned).is_err() {
            return vec![];
        }
        batch[..returned as usize].iter().map(|&h| Owned::new(EVT_HANDLE(h))).collect()
    }
}

fn count(condition: &str) -> Reading<u32> {
    let window = u64::from(DAYS) * 24 * 3600 * 1000;
    let filter = format!("*[System[{condition} and TimeCreated[timediff(@SystemTime) <= {window}]]]");
    let Some(results) = query(&filter) else {
        return Reading::missing("The Windows event log could not be read.");
    };
    let mut total = 0u32;
    loop {
        let n = next(&results).len() as u32;
        total += n;
        if n == 0 || total >= 10_000 {
            return Reading::ok(total, SOURCE);
        }
    }
}

fn xml(event: &EVT_HANDLE) -> Option<String> {
    let (mut used, mut properties) = (0u32, 0u32);
    let mut buffer = vec![0u16; 16 * 1024];
    let size = (buffer.len() * 2) as u32;
    // SAFETY: the size is given in bytes and matches the buffer.
    unsafe {
        EvtRender(
            None,
            *event,
            EvtRenderEventXml.0,
            size,
            Some(buffer.as_mut_ptr().cast()),
            &mut used,
            &mut properties,
        )
        .ok()?;
    }
    Some(super::win::wide(&buffer))
}

fn memory_test() -> Reading<MemoryTest> {
    // 1101 and 1201: no errors. 1102 and 1202: errors found.
    let filter = "*[System[Provider[@Name='Microsoft-Windows-MemoryDiagnostics-Results'] and \
                  (EventID=1101 or EventID=1201 or EventID=1102 or EventID=1202)]]";
    let none = "Windows Memory Diagnostic has no stored result.";
    let Some(results) = query(filter) else {
        return Reading::missing(none);
    };
    let latest = next(&results).first().and_then(|e| xml(e)).and_then(|x| parse_memory_test(&x));
    Reading::from_option(latest, SOURCE, none)
}

fn parse_memory_test(xml: &str) -> Option<MemoryTest> {
    let between = |start: &str, end: &str| {
        let rest = &xml[xml.find(start)? + start.len()..];
        Some(&rest[..rest.find(end)?])
    };
    let id = between("<EventID", "</EventID>")?.rsplit('>').next()?;
    let at = between("SystemTime=", ">")?.trim_matches(['\'', '"', '/', ' ']);
    Some(MemoryTest { at: at.into(), errors_found: matches!(id, "1102" | "1202") })
}

pub fn collect() -> EventSummary {
    EventSummary {
        window_days: DAYS,
        // Level 4 is informational; only corrected or fatal hardware errors count.
        hardware_errors: count("Provider[@Name='Microsoft-Windows-WHEA-Logger'] and (Level=1 or Level=2 or Level=3)"),
        // 7 bad block, 11 controller error, 51 paging error, 153 retried request, 157 surprise removal is left out.
        disk_errors: count("Provider[@Name='disk'] and (EventID=7 or EventID=11 or EventID=51 or EventID=153)"),
        unexpected_shutdowns: count("Provider[@Name='Microsoft-Windows-Kernel-Power'] and EventID=41"),
        memory_test: memory_test(),
    }
}

/// Devices that Device Manager marks with a warning sign.
pub fn problem_devices() -> Reading<Vec<ProblemDevice>> {
    let devices = match super::win::pnp_devices(None) {
        Ok(d) => d,
        Err(e) => return Reading::missing(format!("The device list could not be read: {}", e.message())),
    };
    let list = devices
        .into_iter()
        .filter_map(|d| {
            let code = d.problem?;
            // 45: not connected at the moment. 22: switched off on purpose.
            (code != 45).then(|| ProblemDevice {
                name: if d.name.is_empty() { "Unknown device".into() } else { d.name },
                code,
                meaning: meaning(code).into(),
            })
        })
        .collect();
    Reading::ok(list, "Device Manager")
}

fn meaning(code: u32) -> &'static str {
    match code {
        1 | 18 | 28 => "No working driver is installed.",
        10 => "The device cannot start.",
        12 => "The device has a resource conflict.",
        14 => "Windows must be restarted.",
        22 => "The device is switched off in Device Manager.",
        24 => "The device is not present or not working.",
        31 | 32 | 37 | 39 => "The driver could not be loaded.",
        43 => "The device reported a problem and was stopped.",
        52 => "The driver's digital signature could not be verified.",
        _ => "Device Manager reports a problem.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_test_xml() {
        let x = "<Event><System><EventID Qualifiers='0'>1202</EventID><TimeCreated SystemTime='2026-01-02T03:04:05.1Z'/></System></Event>";
        assert_eq!(parse_memory_test(x), Some(MemoryTest { at: "2026-01-02T03:04:05.1Z".into(), errors_found: true }));
        assert_eq!(parse_memory_test("<Event/>"), None);
    }
}
