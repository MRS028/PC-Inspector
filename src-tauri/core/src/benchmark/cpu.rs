use super::{BenchmarkStep, Context, Xorshift, metric};
use crate::error::{CoreError, Result};
use crate::model::Metric;
use std::hint::black_box;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

const SIDE: usize = 24;
type Matrix = [[f64; SIDE]; SIDE];

/// One work unit: hashing, sorting and floating-point arithmetic on data that fits into the first-level cache.
fn unit(seed: u64) -> u64 {
    let mut random = Xorshift(seed | 1);
    let mut numbers = [0u64; 1024];
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for n in &mut numbers {
        *n = random.next();
        for byte in n.to_le_bytes() {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
        }
    }
    numbers.sort_unstable();
    let (mut a, mut b): (Matrix, Matrix) = ([[0.0; SIDE]; SIDE], [[0.0; SIDE]; SIDE]);
    for (i, n) in numbers.iter().take(SIDE * SIDE).enumerate() {
        a[i / SIDE][i % SIDE] = (n % 1000) as f64 / 1000.0;
        b[i % SIDE][i / SIDE] = (n % 777) as f64 / 777.0;
    }
    let mut sum = 0.0;
    for _ in 0..4 {
        let mut c: Matrix = [[0.0; SIDE]; SIDE];
        for i in 0..SIDE {
            for k in 0..SIDE {
                for j in 0..SIDE {
                    c[i][j] += a[i][k] * b[k][j];
                }
            }
        }
        for row in &mut c {
            for value in row {
                *value = value.sqrt();
                sum += *value;
            }
        }
        a = c;
    }
    hash ^ numbers[512] ^ f64::to_bits(sum)
}

/// `threads` is `None` for every logical processor.
pub fn run(
    cx: &Context,
    step: BenchmarkStep,
    threads: Option<usize>,
    length: Duration,
) -> Result<(String, Vec<Metric>)> {
    let amount = match threads {
        Some(n) => format!("{n} thread(s)"),
        // Without the number, so that computers with different processors can be compared.
        None => "all threads".into(),
    };
    let threads = threads.unwrap_or_else(super::logical_processors);
    let stop = AtomicBool::new(false);
    let done = AtomicU64::new(0);
    // Work finished in each half: a slower second half points to heat or power limits.
    let mut half = (0, Duration::ZERO);
    let (total, elapsed) = std::thread::scope(|scope| {
        for t in 0..threads {
            let (stop, done) = (&stop, &done);
            std::thread::Builder::new()
                .spawn_scoped(scope, move || {
                    let mut seed = (t as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15);
                    while !stop.load(Ordering::Relaxed) {
                        seed = black_box(unit(black_box(seed)));
                        done.fetch_add(1, Ordering::Relaxed);
                    }
                })
                .map_err(|error| {
                    stop.store(true, Ordering::Relaxed);
                    CoreError::Io(error)
                })?;
        }
        let start = Instant::now();
        let result = loop {
            let elapsed = start.elapsed();
            if elapsed >= length {
                break Ok((done.load(Ordering::Relaxed), elapsed));
            }
            if half.0 == 0 && elapsed >= length / 2 {
                half = (done.load(Ordering::Relaxed), elapsed);
            }
            cx.progress(step, elapsed.as_secs_f64() / length.as_secs_f64());
            if let Err(error) = cx.check() {
                break Err(error);
            }
            std::thread::sleep(Duration::from_millis(100).min(length - elapsed));
        };
        stop.store(true, Ordering::Relaxed);
        result
    })?;
    let rate = |units: u64, time: Duration| units as f64 / time.as_secs_f64();
    let (id, label) = match step {
        BenchmarkStep::CpuSingle => ("cpu_single", "One thread"),
        _ => ("cpu_multi", "All threads together"),
    };
    let mut metrics = vec![metric(id, label, rate(total, elapsed), "units/s", true)];
    // Shorter runs end before heat builds up.
    if length >= Duration::from_secs(10) && half.0 > 0 {
        let held = rate(total - half.0, elapsed - half.1) / rate(half.0, half.1) * 100.0;
        metrics.push(metric("held", "Speed held in the second half", held, "%", true));
    }
    Ok((format!("{amount}, {} s", length.as_secs()), metrics))
}

#[cfg(test)]
mod tests {
    use super::unit;

    #[test]
    fn work_is_deterministic_and_depends_on_its_input() {
        assert_eq!(unit(7), unit(7));
        assert_ne!(unit(7), unit(9));
    }
}
