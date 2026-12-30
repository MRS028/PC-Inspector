//! Works on one new temporary file only. Existing files are never opened, and nothing is written outside the file.

use super::{BenchmarkConfig, BenchmarkStep, Context, GIB, MIB, Xorshift, metric};
use crate::error::{CoreError, Result};
use crate::model::Metric;
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const BLOCK: usize = MIB as usize;
const PAGE: usize = 4096;
/// Always left free on the drive.
const RESERVE: u64 = 2 * GIB;

/// The test file. Windows deletes it when the handle closes, even after a crash.
struct TestFile {
    file: Option<File>,
    path: PathBuf,
}

impl TestFile {
    fn create(dir: &Path, bytes: u64) -> Result<Self> {
        if !dir.is_dir() {
            return Err(CoreError::NotFound("The folder for the test file does not exist.".into()));
        }
        if let Some(free) = crate::hardware::free_space(dir)
            && free < bytes + RESERVE
        {
            return Err(CoreError::InvalidInput(format!(
                "Only {:.1} GiB is free on this drive. The test needs {:.1} GiB, because 2 GiB always stay free.",
                free as f64 / GIB as f64,
                (bytes + RESERVE) as f64 / GIB as f64
            )));
        }
        let path = dir.join(format!("pc-inspect-{}.tmp", uuid::Uuid::new_v4()));
        let mut options = OpenOptions::new();
        // `create_new` fails if the file exists, so no existing file can be overwritten.
        options.read(true).write(true).create_new(true);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            use windows::Win32::Storage::FileSystem as fs;
            let flags = fs::FILE_FLAG_NO_BUFFERING | fs::FILE_FLAG_WRITE_THROUGH | fs::FILE_FLAG_DELETE_ON_CLOSE;
            options.share_mode(0).custom_flags(flags.0);
        }
        let file = options.open(&path)?;
        Ok(Self { file: Some(file), path })
    }
    fn file(&mut self) -> Result<&mut File> {
        self.file.as_mut().ok_or_else(|| CoreError::Internal("The test file is closed.".into()))
    }
    /// Writes the whole file once and returns megabytes per second.
    fn fill(&mut self, cx: &Context, bytes: u64) -> Result<f64> {
        let mut buffer = Aligned::new(BLOCK);
        let blocks = bytes / BLOCK as u64;
        let mut random = Xorshift(0x9e37_79b9_7f4a_7c15);
        let mut busy = Duration::ZERO;
        cx.progress(BenchmarkStep::StorageWrite, 0.0);
        for block in 0..blocks {
            cx.check()?;
            // Fresh random data, because some controllers compress or deduplicate.
            for word in buffer.get().as_chunks_mut::<8>().0 {
                word.copy_from_slice(&random.next().to_le_bytes());
            }
            let start = Instant::now();
            self.file()?.write_all(buffer.get())?;
            busy += start.elapsed();
            if block % 16 == 0 {
                cx.progress(BenchmarkStep::StorageWrite, block as f64 / blocks as f64);
            }
        }
        let start = Instant::now();
        self.file()?.sync_all()?;
        Ok(bytes as f64 / 1e6 / (busy + start.elapsed()).as_secs_f64())
    }
}

impl Drop for TestFile {
    fn drop(&mut self) {
        drop(self.file.take());
        if let Err(error) = std::fs::remove_file(&self.path)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            tracing::warn!(kind = ?error.kind(), "test file could not be removed");
        }
    }
}

/// Unbuffered access needs memory aligned to the sector size.
struct Aligned {
    data: Vec<u8>,
    offset: usize,
    len: usize,
}

impl Aligned {
    fn new(len: usize) -> Self {
        let data = vec![0; len + PAGE];
        let offset = data.as_ptr().align_offset(PAGE);
        Self { data, offset, len }
    }
    fn get(&mut self) -> &mut [u8] {
        &mut self.data[self.offset..self.offset + self.len]
    }
}

fn prepare(config: &BenchmarkConfig) -> Result<(TestFile, u64, String)> {
    let dir = config.storage_dir.clone().unwrap_or_else(std::env::temp_dir);
    let bytes = u64::from(config.storage_mib) * MIB;
    // Only the drive is recorded. The folder can contain the name of the user.
    let drive = dir
        .components()
        .next()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .filter(|c| c.ends_with(':'))
        .map_or(String::new(), |c| format!(" on {c}"));
    let caching = if cfg!(windows) { "" } else { ", cached by the system" };
    let text = format!("{} MiB file{drive}, {} s per test{caching}", config.storage_mib, config.seconds);
    Ok((TestFile::create(&dir, bytes)?, bytes, text))
}

pub fn sequential(cx: &mut Context, config: &BenchmarkConfig) -> Result<(String, Vec<Metric>)> {
    let (mut test, bytes, text) = prepare(config)?;
    let write = test.fill(cx, bytes)?;
    cx.finished += 1;
    let mut buffer = Aligned::new(BLOCK);
    let mut at = bytes;
    let read = cx.measure(BenchmarkStep::StorageRead, config.length(), || {
        if at >= bytes {
            test.file()?.seek(SeekFrom::Start(0))?;
            at = 0;
        }
        test.file()?.read_exact(buffer.get())?;
        at += BLOCK as u64;
        Ok(BLOCK as f64 / 1e6)
    })?;
    Ok((
        text,
        vec![
            metric("storage_read", "Sequential read", read, "MB/s", true),
            metric("storage_write", "Sequential write", write, "MB/s", true),
        ],
    ))
}

pub fn random(cx: &mut Context, config: &BenchmarkConfig) -> Result<(String, Vec<Metric>)> {
    let (mut test, bytes, text) = prepare(config)?;
    test.fill(cx, bytes)?;
    cx.finished += 1;
    let mut buffer = Aligned::new(PAGE);
    let mut random = Xorshift(0x2545_f491_4f6c_dd1d);
    let pages = bytes / PAGE as u64;
    let read = cx.measure(BenchmarkStep::StorageRandomRead, config.length(), || {
        test.file()?.seek(SeekFrom::Start(random.next() % pages * PAGE as u64))?;
        test.file()?.read_exact(buffer.get())?;
        Ok(1.0)
    })?;
    cx.finished += 1;
    let write = cx.measure(BenchmarkStep::StorageRandomWrite, config.length(), || {
        let value = random.next();
        buffer.get()[..8].copy_from_slice(&value.to_le_bytes());
        test.file()?.seek(SeekFrom::Start(value % pages * PAGE as u64))?;
        test.file()?.write_all(buffer.get())?;
        Ok(1.0)
    })?;
    Ok((
        text,
        vec![
            metric("storage_random_read", "Random read, 4 KiB", read, "IOPS", true),
            metric("storage_random_write", "Random write, 4 KiB", write, "IOPS", true),
        ],
    ))
}
