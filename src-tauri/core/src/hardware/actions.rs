//! Windows tools started at the user's request.

use crate::{CoreError, Result};
use std::path::Path;

#[cfg(windows)]
mod imp {
    use super::*;
    use std::os::windows::process::CommandExt;
    use std::path::PathBuf;
    use windows::Win32::System::SystemInformation::GetSystemDirectoryW;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::{HSTRING, PCWSTR, w};

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    /// Tools are started by full path so that a planted file elsewhere cannot run instead.
    fn system_tool(name: &str) -> PathBuf {
        let mut buffer = [0u16; 260];
        // SAFETY: the wrapper passes the buffer length.
        let n = unsafe { GetSystemDirectoryW(Some(&mut buffer)) } as usize;
        PathBuf::from(String::from_utf16_lossy(&buffer[..n.min(buffer.len())])).join(name)
    }

    fn shell(verb: PCWSTR, file: &Path) -> Result<()> {
        // SAFETY: valid strings.
        let code = unsafe {
            ShellExecuteW(None, verb, &HSTRING::from(file.as_os_str()), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL)
        }
        .0 as isize;
        match code {
            c if c > 32 => Ok(()),
            5 => Err(CoreError::Cancelled), // The user declined the prompt.
            c => Err(CoreError::Internal(format!("Windows could not start {} (code {c}).", file.display()))),
        }
    }

    pub fn restart_elevated() -> Result<()> {
        shell(w!("runas"), &std::env::current_exe()?)
    }

    pub fn memory_diagnostic() -> Result<()> {
        shell(w!("open"), &system_tool("mdsched.exe"))
    }

    pub fn battery_report(target: &Path) -> Result<()> {
        let output = std::process::Command::new(system_tool("powercfg.exe"))
            .arg("/batteryreport")
            .arg("/output")
            .arg(target)
            .creation_flags(CREATE_NO_WINDOW)
            .output()?;
        if !output.status.success() || !target.exists() {
            return Err(CoreError::Unsupported(
                "Windows could not create a battery report. It needs a battery.".into(),
            ));
        }
        shell(w!("open"), target)
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;

    fn no() -> Result<()> {
        Err(CoreError::Unsupported("This action is only available on Windows.".into()))
    }
    pub fn restart_elevated() -> Result<()> {
        no()
    }
    pub fn memory_diagnostic() -> Result<()> {
        no()
    }
    pub fn battery_report(_: &Path) -> Result<()> {
        no()
    }
}

/// Starts a second copy with administrator rights. Windows asks the user first.
pub fn restart_elevated() -> Result<()> {
    imp::restart_elevated()
}

/// Opens Windows Memory Diagnostic, which itself asks before restarting.
pub fn memory_diagnostic() -> Result<()> {
    imp::memory_diagnostic()
}

/// Lets Windows write its battery history to `target` and opens it.
pub fn battery_report(target: &Path) -> Result<()> {
    if !target.extension().is_some_and(|e| e.eq_ignore_ascii_case("html")) {
        return Err(CoreError::InvalidInput("The battery report must be saved as an .html file.".into()));
    }
    imp::battery_report(target)
}
