//! Small safe wrappers around the Win32 calls shared by the collectors.

use std::ffi::c_void;
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::Properties::*;
use windows::Win32::Foundation::*;
use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
use windows::Win32::System::Registry::{HKEY, HKEY_LOCAL_MACHINE, RRF_RT_ANY, RegGetValueW};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::core::{GUID, HSTRING, Owned, PCSTR, PCWSTR, Result};

pub fn wide(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end])
}

/// Reads a null terminated UTF-16 string owned by a Windows structure.
///
/// # Safety
/// `text` must be null or point to a terminated string that stays valid during the call.
pub unsafe fn from_ptr(text: PCWSTR) -> String {
    if text.is_null() { String::new() } else { unsafe { text.to_string() }.unwrap_or_default() }
}

pub fn is_elevated() -> bool {
    let mut raw = HANDLE::default();
    let mut info = TOKEN_ELEVATION::default();
    let mut size = size_of::<TOKEN_ELEVATION>() as u32;
    // SAFETY: the output pointers refer to live locals of the stated size.
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut raw).is_err() {
            return false;
        }
        let token = Owned::new(raw);
        GetTokenInformation(*token, TokenElevation, Some((&raw mut info).cast()), size, &mut size).is_ok()
            && info.TokenIsElevated != 0
    }
}

/// Resolves a function that may be missing on older Windows builds. `T` must be the matching function pointer type.
///
/// # Safety
/// `T` must be an `extern "system"` function pointer with the documented signature of `name`.
pub unsafe fn system_function<T: Copy>(dll: &str, name: PCSTR) -> Option<T> {
    const { assert!(size_of::<T>() == size_of::<usize>()) };
    // SAFETY: system DLLs stay loaded for the life of the process.
    unsafe {
        let module = LoadLibraryExW(&HSTRING::from(dll), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        let function = GetProcAddress(module, name)?;
        Some(std::mem::transmute_copy(&function))
    }
}

pub mod registry {
    use super::*;

    fn raw(root: HKEY, key: &str, name: &str) -> Option<Vec<u8>> {
        let (key, name) = (HSTRING::from(key), HSTRING::from(name));
        let mut size = 0u32;
        // SAFETY: the first call only asks for the size; the second writes at most `size` bytes.
        unsafe {
            RegGetValueW(root, &key, &name, RRF_RT_ANY, None, None, Some(&mut size)).ok().ok()?;
            let mut data = vec![0u8; size as usize];
            RegGetValueW(root, &key, &name, RRF_RT_ANY, None, Some(data.as_mut_ptr().cast()), Some(&mut size))
                .ok()
                .ok()?;
            data.truncate(size as usize);
            Some(data)
        }
    }
    pub fn bytes(key: &str, name: &str) -> Option<Vec<u8>> {
        raw(HKEY_LOCAL_MACHINE, key, name)
    }
    pub fn text(key: &str, name: &str) -> Option<String> {
        let units: Vec<u16> =
            bytes(key, name)?.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        crate::parse::clean(&wide(&units))
    }
    pub fn number(key: &str, name: &str) -> Option<u32> {
        Some(u32::from_le_bytes(bytes(key, name)?.try_into().ok()?))
    }
}

pub struct Device(Owned<HANDLE>);

impl Device {
    /// `access` 0 allows queries that need no rights on the device.
    pub fn open(path: &str, access: u32) -> Result<Self> {
        // SAFETY: plain call with a valid string; the handle is owned by the result.
        unsafe {
            let handle = CreateFileW(
                &HSTRING::from(path),
                access,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_FLAGS_AND_ATTRIBUTES(0),
                None,
            )?;
            Ok(Self(Owned::new(handle)))
        }
    }

    /// Returns the bytes the driver wrote, at most `capacity`.
    pub fn control(&self, code: u32, input: &[u8], capacity: usize) -> Result<Vec<u8>> {
        let mut out = vec![0u8; capacity];
        let mut returned = 0u32;
        let input_ptr = (!input.is_empty()).then_some(input.as_ptr().cast::<c_void>());
        // SAFETY: both buffers are live and their exact sizes are passed.
        unsafe {
            DeviceIoControl(
                *self.0,
                code,
                input_ptr,
                input.len() as u32,
                Some(out.as_mut_ptr().cast()),
                capacity as u32,
                Some(&mut returned),
                None,
            )?;
        }
        out.truncate(returned as usize);
        Ok(out)
    }
}

pub fn is_access_denied(error: &windows::core::Error) -> bool {
    error.code() == ERROR_ACCESS_DENIED.to_hresult() || error.code() == ERROR_PRIVILEGE_NOT_HELD.to_hresult()
}

/// One present device as Device Manager shows it.
#[derive(Debug, Default, Clone)]
pub struct PnpDevice {
    pub instance: String,
    pub name: String,
    pub description: String,
    pub manufacturer: Option<String>,
    pub hardware_ids: Vec<String>,
    pub driver_version: Option<String>,
    pub driver_date: Option<String>,
    pub problem: Option<u32>,
}

struct DeviceSet(HDEVINFO);

impl Drop for DeviceSet {
    fn drop(&mut self) {
        // SAFETY: the handle came from SetupDiGetClassDevsW and is destroyed once.
        let _ = unsafe { SetupDiDestroyDeviceInfoList(self.0) };
    }
}

/// Devices of one setup class, or all present devices.
pub fn pnp_devices(class: Option<&GUID>) -> Result<Vec<PnpDevice>> {
    let flags = if class.is_some() { DIGCF_PRESENT } else { DIGCF_PRESENT | DIGCF_ALLCLASSES };
    let mut out = Vec::new();
    // SAFETY: structures carry their size, and the set outlives every use of its members.
    unsafe {
        let set = DeviceSet(SetupDiGetClassDevsW(class.map(|c| c as *const _), PCWSTR::null(), None, flags)?);
        for index in 0.. {
            let mut data = SP_DEVINFO_DATA { cbSize: size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
            if SetupDiEnumDeviceInfo(set.0, index, &mut data).is_err() {
                break;
            }
            let text = |key: &DEVPROPKEY| property(&set, &data, key).map(|b| units(&b)).map(|u| wide(&u));
            let mut id = [0u16; 512];
            let _ = SetupDiGetDeviceInstanceIdW(set.0, &data, Some(&mut id), None);
            let description = text(&DEVPKEY_Device_DeviceDesc).unwrap_or_default();
            let (mut status, mut problem) = (CM_DEVNODE_STATUS_FLAGS(0), CM_PROB(0));
            let known = CM_Get_DevNode_Status(&mut status, &mut problem, data.DevInst, 0) == CR_SUCCESS;
            out.push(PnpDevice {
                instance: wide(&id),
                name: text(&DEVPKEY_Device_FriendlyName)
                    .filter(|n| !n.is_empty())
                    .unwrap_or_else(|| description.clone()),
                description,
                manufacturer: text(&DEVPKEY_Device_Manufacturer).and_then(|m| crate::parse::clean(&m)),
                hardware_ids: property(&set, &data, &DEVPKEY_Device_HardwareIds)
                    .map(|b| {
                        units(&b).split(|&c| c == 0).filter(|s| !s.is_empty()).map(String::from_utf16_lossy).collect()
                    })
                    .unwrap_or_default(),
                driver_version: text(&DEVPKEY_Device_DriverVersion),
                driver_date: property(&set, &data, &DEVPKEY_Device_DriverDate)
                    .and_then(|b| Some(filetime_date(i64::from_le_bytes(b.get(..8)?.try_into().ok()?)))),
                problem: (known && status.contains(DN_HAS_PROBLEM)).then_some(problem.0),
            });
        }
    }
    Ok(out)
}

fn units(bytes: &[u8]) -> Vec<u16> {
    bytes.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes([c[0], c[1]])).collect()
}

unsafe fn property(set: &DeviceSet, data: &SP_DEVINFO_DATA, key: &DEVPROPKEY) -> Option<Vec<u8>> {
    let mut kind = DEVPROPTYPE(0);
    let mut buffer = vec![0u8; 4096];
    let mut size = 0u32;
    // SAFETY: the wrapper passes the length of `buffer`.
    unsafe { SetupDiGetDevicePropertyW(set.0, data, key, &mut kind, Some(&mut buffer), Some(&mut size), 0) }.ok()?;
    buffer.truncate(size as usize);
    Some(buffer)
}

/// Paths of all present device interfaces, for use with `Device::open`.
pub fn interface_paths(class: &GUID) -> Result<Vec<String>> {
    let mut out = Vec::new();
    // SAFETY: the detail buffer is sized by the first call and aligned for the structure's u32 header.
    unsafe {
        let set =
            DeviceSet(SetupDiGetClassDevsW(Some(class), PCWSTR::null(), None, DIGCF_PRESENT | DIGCF_DEVICEINTERFACE)?);
        for index in 0.. {
            let mut data =
                SP_DEVICE_INTERFACE_DATA { cbSize: size_of::<SP_DEVICE_INTERFACE_DATA>() as u32, ..Default::default() };
            if SetupDiEnumDeviceInterfaces(set.0, None, class, index, &mut data).is_err() {
                break;
            }
            let mut size = 0u32;
            let _ = SetupDiGetDeviceInterfaceDetailW(set.0, &data, None, 0, Some(&mut size), None);
            let mut buffer = vec![0u64; (size as usize).div_ceil(8).max(1)];
            let detail = buffer.as_mut_ptr().cast::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>();
            (*detail).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            if SetupDiGetDeviceInterfaceDetailW(set.0, &data, Some(detail), size, None, None).is_ok() {
                out.push(from_ptr(PCWSTR((&raw const (*detail).DevicePath).cast())));
            }
        }
    }
    Ok(out)
}

fn unix_seconds(filetime: i64) -> i64 {
    filetime / 10_000_000 - 11_644_473_600
}

fn filetime_date(filetime: i64) -> String {
    chrono::DateTime::from_timestamp(unix_seconds(filetime), 0)
        .map(|d| d.format("%Y-%m-%d").to_string())
        .unwrap_or_default()
}

pub fn local_time(unix: i64) -> Option<String> {
    use chrono::TimeZone;
    Some(chrono::Local.timestamp_opt(unix, 0).single()?.to_rfc3339_opts(chrono::SecondsFormat::Secs, false))
}
