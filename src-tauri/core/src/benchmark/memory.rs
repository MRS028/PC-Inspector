use super::{BenchmarkConfig, BenchmarkStep, Context, MIB, Xorshift, metric};
use crate::error::{CoreError, Result};
use crate::model::Metric;
use std::hint::black_box;
use std::time::Instant;

/// One entry per cache line, so that every step of the chain reaches a different line.
#[repr(align(64))]
#[derive(Clone, Copy)]
struct Line {
    next: usize,
    _rest: [u64; 7],
}

pub fn run(cx: &mut Context, config: &BenchmarkConfig) -> Result<(String, Vec<Metric>)> {
    let bytes = u64::from(config.memory_mib) * MIB;
    if let Some(free) = free_memory()
        && free < bytes * 2
    {
        return Err(CoreError::InvalidInput(format!(
            "Only {} MiB of memory is free. Close other programs or lower the memory limit.",
            free / MIB
        )));
    }
    // A few threads fill the memory channels; more would only compete with each other.
    let threads = super::logical_processors().min(8);
    let words = (bytes / 2 / 8) as usize;
    let mut a = allocate(words, 1u64)?;
    let mut b = allocate(words, 2u64)?;
    let part = words.div_ceil(threads);
    let megabytes = (words * 8) as f64 / 1e6;
    let seconds = config.length();

    let write = cx.measure(BenchmarkStep::MemoryWrite, seconds, || {
        std::thread::scope(|s| {
            for chunk in a.chunks_mut(part) {
                s.spawn(move || black_box(chunk).fill(black_box(3)));
            }
        });
        Ok(megabytes)
    })?;
    cx.finished += 1;
    let read = cx.measure(BenchmarkStep::MemoryRead, seconds, || {
        std::thread::scope(|s| {
            for chunk in a.chunks(part) {
                s.spawn(move || black_box(chunk.iter().fold(0u64, |sum, n| sum.wrapping_add(*n))));
            }
        });
        Ok(megabytes)
    })?;
    cx.finished += 1;
    let copy = cx.measure(BenchmarkStep::MemoryCopy, seconds, || {
        std::thread::scope(|s| {
            for (from, to) in a.chunks(part).zip(b.chunks_mut(part)) {
                s.spawn(move || black_box(to).copy_from_slice(black_box(from)));
            }
        });
        Ok(megabytes)
    })?;
    cx.finished += 1;
    drop((a, b));

    let chain = chain((bytes / 64) as usize)?;
    let mut at = 0;
    const HOPS: usize = 200_000;
    let start = Instant::now();
    let per_second = cx.measure(BenchmarkStep::MemoryLatency, seconds, || {
        for _ in 0..HOPS {
            at = chain[at].next;
        }
        black_box(at);
        Ok(HOPS as f64)
    })?;
    debug_assert!(start.elapsed() >= seconds);

    Ok((
        format!("{} MiB, {threads} thread(s), {} s per test", config.memory_mib, config.seconds),
        vec![
            metric("memory_read", "Read", read, "MB/s", true),
            metric("memory_write", "Write", write, "MB/s", true),
            metric("memory_copy", "Copy", copy, "MB/s", true),
            metric("memory_latency", "Latency", 1e9 / per_second, "ns", false),
        ],
    ))
}

/// Reports a failed allocation instead of ending the program.
fn allocate<T: Clone>(len: usize, value: T) -> Result<Vec<T>> {
    let mut v = Vec::new();
    v.try_reserve_exact(len).map_err(|_| CoreError::InvalidInput("Not enough free memory for this test.".into()))?;
    v.resize(len, value);
    Ok(v)
}

/// A single random cycle through all lines (Sattolo's algorithm), which hardware prefetching cannot follow.
fn chain(lines: usize) -> Result<Vec<Line>> {
    let mut chain = allocate(lines, Line { next: 0, _rest: [0; 7] })?;
    for (i, line) in chain.iter_mut().enumerate() {
        line.next = i;
    }
    let mut random = Xorshift(0x2545_f491_4f6c_dd1d);
    for i in (1..lines).rev() {
        let j = (random.next() % i as u64) as usize;
        let (x, y) = (chain[i].next, chain[j].next);
        chain[i].next = y;
        chain[j].next = x;
    }
    Ok(chain)
}

#[cfg(windows)]
fn free_memory() -> Option<u64> {
    crate::hardware::free_memory()
}
#[cfg(not(windows))]
fn free_memory() -> Option<u64> {
    None
}

#[cfg(test)]
mod tests {
    #[test]
    fn chain_visits_every_line_once() {
        let chain = super::chain(1000).unwrap();
        let (mut at, mut hops) = (chain[0].next, 1);
        while at != 0 {
            at = chain[at].next;
            hops += 1;
        }
        assert_eq!(hops, 1000);
    }
}
