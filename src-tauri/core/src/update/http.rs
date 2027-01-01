//! One HTTPS download through the HTTP client of Windows, which knows the proxy and the certificates of the computer.

use crate::{CoreError, Result};
use std::sync::atomic::AtomicBool;

#[cfg(not(windows))]
pub fn get(_: &str, _: u64, _: &AtomicBool, _: &dyn Fn(u64)) -> Result<Option<Vec<u8>>> {
    Err(CoreError::Unsupported("Updates are only available on Windows.".into()))
}

/// Reads at most `limit` bytes. `progress` receives the number of bytes so far. `None` when there is no
/// such file.
#[cfg(windows)]
pub fn get(url: &str, limit: u64, cancel: &AtomicBool, progress: &dyn Fn(u64)) -> Result<Option<Vec<u8>>> {
    use std::sync::atomic::Ordering;
    use windows::Win32::Networking::WinHttp::*;
    use windows::core::{HSTRING, PCWSTR, w};

    struct Handle(*mut std::ffi::c_void);
    impl Handle {
        fn new(raw: *mut std::ffi::c_void) -> Result<Self> {
            if raw.is_null() { Err(failed(windows::core::Error::from_thread())) } else { Ok(Self(raw)) }
        }
    }
    impl Drop for Handle {
        fn drop(&mut self) {
            // SAFETY: the handle came from WinHTTP and is closed once.
            let _ = unsafe { WinHttpCloseHandle(self.0) };
        }
    }
    fn failed(error: windows::core::Error) -> CoreError {
        CoreError::Network(format!("GitHub could not be reached. Check the internet connection. ({})", error.code()))
    }

    let (host, path) = url
        .strip_prefix("https://")
        .and_then(|rest| rest.split_once('/'))
        .ok_or_else(|| CoreError::Internal("The address of the update is not valid.".into()))?;
    let mut body = Vec::new();
    // SAFETY: strings are terminated, buffers are live and passed with their size, and handles are closed in reverse
    // order. WINHTTP_FLAG_SECURE requires a valid certificate, and WinHTTP does not follow a redirect to plain HTTP.
    unsafe {
        let session = Handle::new(WinHttpOpen(
            w!("PC-Inspect"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ))?;
        WinHttpSetTimeouts(session.0, 10_000, 10_000, 30_000, 30_000).map_err(failed)?;
        let connection = Handle::new(WinHttpConnect(session.0, &HSTRING::from(host), INTERNET_DEFAULT_HTTPS_PORT, 0))?;
        let request = Handle::new(WinHttpOpenRequest(
            connection.0,
            w!("GET"),
            &HSTRING::from(format!("/{path}")),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        WinHttpSendRequest(request.0, None, None, 0, 0, 0).map_err(failed)?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut()).map_err(failed)?;
        let mut status = 0u32;
        let mut size = size_of::<u32>() as u32;
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&raw mut status).cast()),
            &mut size,
            std::ptr::null_mut(),
        )
        .map_err(failed)?;
        if status == 404 {
            return Ok(None);
        }
        if status != 200 {
            return Err(CoreError::Network(format!("GitHub did not answer as expected (status {status}).")));
        }
        let mut chunk = vec![0u8; 64 << 10];
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(CoreError::Cancelled);
            }
            let mut read = 0u32;
            WinHttpReadData(request.0, chunk.as_mut_ptr().cast(), chunk.len() as u32, &mut read).map_err(failed)?;
            if read == 0 {
                return Ok(Some(body));
            }
            body.extend_from_slice(&chunk[..read as usize]);
            if body.len() as u64 > limit {
                return Err(CoreError::Network("The download is larger than the release says.".into()));
            }
            progress(body.len() as u64);
        }
    }
}
