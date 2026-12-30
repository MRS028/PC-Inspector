//! Performance counters, addressed by their English names on every display language.

use super::win::from_ptr;
use windows::Win32::System::Performance::*;
use windows::core::{HSTRING, PCWSTR};

pub struct Query(PDH_HQUERY);
#[derive(Clone, Copy)]
pub struct Counter(PDH_HCOUNTER);

// SAFETY: PDH handles are not tied to a thread, and `Monitor` is only used behind a mutex.
unsafe impl Send for Query {}
unsafe impl Send for Counter {}

const OK: u32 = 0;
/// 0x8000 (PDH_FMT_NOCAP100) allows values above 100, which the boost clock counter needs. Missing in the generated bindings.
const FORMAT: PDH_FMT = PDH_FMT(PDH_FMT_DOUBLE.0 | 0x8000);
const MORE_DATA: u32 = 0x8000_07D2;

impl Query {
    pub fn new() -> Option<Self> {
        let mut handle = PDH_HQUERY::default();
        // SAFETY: the output pointer refers to a live local.
        (unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &mut handle) } == OK).then_some(Self(handle))
    }

    pub fn add(&self, path: &str) -> Option<Counter> {
        let mut counter = PDH_HCOUNTER::default();
        // SAFETY: valid query handle and output pointer.
        (unsafe { PdhAddEnglishCounterW(self.0, &HSTRING::from(path), 0, &mut counter) } == OK)
            .then_some(Counter(counter))
    }

    pub fn collect(&self) -> bool {
        // SAFETY: valid query handle.
        unsafe { PdhCollectQueryData(self.0) == OK }
    }
}

impl Drop for Query {
    fn drop(&mut self) {
        // SAFETY: closed once; its counters are never used afterwards because `Monitor` owns both.
        unsafe { PdhCloseQuery(self.0) };
    }
}

impl Counter {
    pub fn value(self) -> Option<f64> {
        let mut value = PDH_FMT_COUNTERVALUE::default();
        // SAFETY: the union member read matches the requested format.
        unsafe {
            (PdhGetFormattedCounterValue(self.0, FORMAT, None, &mut value) == OK && value.CStatus <= 1)
                .then_some(value.Anonymous.doubleValue)
        }
    }

    /// All instances of a wildcard counter.
    pub fn values(self) -> Vec<(String, f64)> {
        let (mut size, mut count) = (0u32, 0u32);
        // SAFETY: the buffer is allocated with the size PDH asked for. Names point into the same buffer.
        unsafe {
            if PdhGetFormattedCounterArrayW(self.0, FORMAT, &mut size, &mut count, None) != MORE_DATA {
                return vec![];
            }
            let mut buffer = vec![0u64; (size as usize).div_ceil(8)];
            let items = buffer.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
            if PdhGetFormattedCounterArrayW(self.0, FORMAT, &mut size, &mut count, Some(items)) != OK {
                return vec![];
            }
            std::slice::from_raw_parts(items, count as usize)
                .iter()
                .filter(|i| i.FmtValue.CStatus <= 1)
                .map(|i| (from_ptr(PCWSTR(i.szName.0)), i.FmtValue.Anonymous.doubleValue))
                .collect()
        }
    }
}
