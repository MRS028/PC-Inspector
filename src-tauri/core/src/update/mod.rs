//! Updates from the public GitHub releases. The only part of the program that uses the network.
//!
//! An update is the portable package, for an installed program too: it holds the same program file, and is a small
//! part of the size of the installer, which carries WebView2. Nothing about the computer is sent.

mod http;

use crate::model::model;
use crate::{APP_VERSION, CoreError, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
#[cfg(test)]
use ts_rs::TS;

/// Made by the Release workflow as its last file. This address has no hourly limit, unlike the GitHub API, where
/// everybody behind one address of a mobile provider shares it.
const LATEST: &str = "https://github.com/MRS028/PC-Inspector/releases/latest/download/update.json";
const DOWNLOADS: &str = "https://github.com/MRS028/PC-Inspector/releases/download";
const PROGRAM: &str = "PC Inspect.exe";
const LICENCES: &str = "THIRD-PARTY-LICENSES.txt";
const MAX_DESCRIPTION: u64 = 1 << 20;
const MAX_PACKAGE: u64 = 256 << 20;
const MAX_FILE: u64 = 512 << 20;

model! {
    pub struct UpdateInfo {
        pub version: String,
        pub published_at: String,
        pub notes: String,
        pub size_bytes: u64,
    }
}

/// A newer release, as its `update.json` describes it.
#[derive(Debug, Clone, Deserialize)]
pub struct Release {
    #[serde(flatten)]
    pub info: UpdateInfo,
    sha256: String,
}

impl Release {
    fn url(&self) -> String {
        let version = &self.info.version;
        format!("{DOWNLOADS}/v{version}/PC-Inspect-{version}-x64-portable.zip")
    }
}

/// Asks GitHub for the newest release. `None` when there is nothing newer.
pub fn check() -> Result<Option<Release>> {
    match http::get(LATEST, MAX_DESCRIPTION, &AtomicBool::new(false), &|_| {})? {
        Some(json) => newer(&json, APP_VERSION),
        // The files of the release are still being built, or it is older than this feature.
        None => Ok(None),
    }
}

/// Downloads the package and checks it against the checksum of the release. `progress` receives percent.
pub fn download(release: &Release, cancel: &AtomicBool, progress: &dyn Fn(u8)) -> Result<Vec<u8>> {
    let size = release.info.size_bytes;
    let package = http::get(&release.url(), size, cancel, &|received| {
        progress((received * 100 / size.max(1)).min(100) as u8);
    })?
    .ok_or_else(|| CoreError::Network("The file of the new version is not available. Try again later.".into()))?;
    verify(&package, &release.sha256)?;
    Ok(package)
}

fn verify(package: &[u8], sha256: &str) -> Result<()> {
    let found: String = Sha256::digest(package).iter().map(|b| format!("{b:02x}")).collect();
    if found != sha256 {
        return Err(CoreError::Network(
            "The download does not match the checksum of the release, so it was not installed. Try again later.".into(),
        ));
    }
    Ok(())
}

/// Exactly three numbers, so a version is also safe as a part of an address.
fn version(text: &str) -> Option<[u64; 3]> {
    let number = |p: &str| p.bytes().all(|b| b.is_ascii_digit()).then(|| p.parse().ok()).flatten();
    text.split('.').map(number).collect::<Option<Vec<u64>>>()?.try_into().ok()
}

fn newer(json: &[u8], current: &str) -> Result<Option<Release>> {
    let invalid = || CoreError::Network("The answer about the newest version could not be read.".into());
    let release: Release = serde_json::from_slice(json).map_err(|_| invalid())?;
    let found = version(&release.info.version).ok_or_else(invalid)?;
    if release.sha256.len() != 64 || release.info.size_bytes > MAX_PACKAGE {
        return Err(invalid());
    }
    Ok((Some(found) > version(current)).then_some(release))
}

fn beside(file: &Path, suffix: &str) -> PathBuf {
    let mut name = file.as_os_str().to_owned();
    name.push(suffix);
    name.into()
}

/// Puts the program from `package` in the place of `program`, which may be running. The next start uses it.
pub fn install(package: &[u8], program: &Path) -> Result<()> {
    let mut archive = zip::ZipArchive::new(Cursor::new(package)).map_err(unreadable)?;
    let new = unpack(&mut archive, PROGRAM)?;
    if !new.starts_with(b"MZ") {
        return Err(CoreError::Internal("The update does not contain a Windows program.".into()));
    }
    let blocked = |error: std::io::Error| {
        CoreError::Internal(format!(
            "PC Inspect could not replace its own program file, so the present version stays. {error}"
        ))
    };
    let (fresh, old) = (beside(program, ".new"), beside(program, ".old"));
    // Complete on the disk before the present file is touched. Windows lets a running program be renamed.
    let replaced = write_synced(&fresh, &new).and_then(|()| std::fs::rename(program, &old)).and_then(|()| {
        std::fs::rename(&fresh, program).inspect_err(|_| {
            let _ = std::fs::rename(&old, program);
        })
    });
    if let Err(error) = replaced {
        let _ = std::fs::remove_file(&fresh);
        return Err(blocked(error));
    }
    // The program works without this file, so a failure here is no reason to go back.
    let licences = program.with_file_name(LICENCES);
    if licences.exists() {
        let written = unpack(&mut archive, LICENCES).and_then(|text| Ok(std::fs::write(&licences, text)?));
        if let Err(error) = written {
            tracing::warn!(%error, "licence file not updated");
        }
    }
    Ok(())
}

fn write_synced(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut file = std::fs::File::create(path)?;
    std::io::Write::write_all(&mut file, bytes)?;
    file.sync_all()
}

fn unreadable(error: zip::result::ZipError) -> CoreError {
    CoreError::Internal(format!("The update package could not be read: {error}"))
}

fn unpack(archive: &mut zip::ZipArchive<Cursor<&[u8]>>, name: &str) -> Result<Vec<u8>> {
    let mut out = vec![];
    archive.by_name(name).map_err(unreadable)?.take(MAX_FILE).read_to_end(&mut out)?;
    Ok(out)
}

/// Removes the replaced program after an update. Waits for it in the background, because it may still be closing.
pub fn finish(program: PathBuf) {
    let old = beside(&program, ".old");
    if !old.exists() {
        return;
    }
    std::thread::spawn(move || {
        #[cfg(windows)]
        registered::update_version(&program);
        for _ in 0..20 {
            if std::fs::remove_file(&old).is_ok() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
        tracing::warn!("the replaced program could not be removed yet");
    });
}

/// The entry of the installer in the list of installed programs.
#[cfg(windows)]
mod registered {
    use std::path::Path;
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegGetValueW, RegSetKeyValueW};
    use windows::core::{PCWSTR, w};

    const ENTRY: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\PC Inspect");

    /// Shows the new version there. A portable copy elsewhere leaves the entry of the installed one alone.
    pub fn update_version(program: &Path) {
        let mut buffer = [0u16; 1024];
        let mut size = size_of_val(&buffer) as u32;
        // SAFETY: the size of the live buffer is passed in bytes.
        let read = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                ENTRY,
                w!("InstallLocation"),
                RRF_RT_REG_SZ,
                None,
                Some(buffer.as_mut_ptr().cast()),
                Some(&mut size),
            )
        };
        let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
        let location = String::from_utf16_lossy(&buffer[..end]);
        if read.is_err() || program.parent() != Some(Path::new(location.trim_matches('"'))) {
            return;
        }
        let version: Vec<u16> = crate::APP_VERSION.encode_utf16().chain([0]).collect();
        // SAFETY: the length of the terminated string is passed in bytes.
        let written = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                ENTRY,
                w!("DisplayVersion"),
                REG_SZ.0,
                Some(version.as_ptr().cast()),
                size_of_val(&version[..]) as u32,
            )
        };
        if written.is_err() {
            tracing::warn!("the version in the list of installed programs was not updated");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn release(version: &str, size: u64, sha256: &str) -> Vec<u8> {
        let notes = "### Added";
        serde_json::json!({
            "version": version, "published_at": "2027-01-01T00:00:00Z", "notes": notes, "size_bytes": size,
            "sha256": sha256,
        })
        .to_string()
        .into_bytes()
    }

    #[test]
    fn offers_only_newer_versions() {
        let found = |v| newer(&release(v, 1000, &"ab".repeat(32)), "0.9.0").unwrap().map(|r| r.url());
        for (v, offered) in [("0.10.0", true), ("1.0.0", true), ("0.9.0", false), ("0.8.9", false)] {
            let url = format!("{DOWNLOADS}/v{v}/PC-Inspect-{v}-x64-portable.zip");
            assert_eq!(found(v), offered.then_some(url));
        }
    }

    #[test]
    fn refuses_a_description_it_cannot_trust() {
        let sum = "ab".repeat(32);
        for v in ["1.0", "1.0.0-beta", "v1.0.0", "1.0.0/../../x", "+1.0.0", "", "1..0"] {
            assert!(newer(&release(v, 1000, &sum), "0.9.0").is_err(), "{v}");
        }
        assert!(newer(&release("1.0.0", 1000, "ab"), "0.9.0").is_err());
        assert!(newer(&release("1.0.0", MAX_PACKAGE + 1, &sum), "0.9.0").is_err());
        // The sign-in page of a public Wi-Fi.
        assert!(newer(b"<html>Sign in</html>", "0.9.0").is_err());
    }

    #[test]
    fn compares_the_checksum() {
        let sum = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert!(verify(b"abc", sum).is_ok());
        assert!(verify(b"abd", sum).is_err());
    }

    fn package(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(vec![]));
        for (name, bytes) in files {
            zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    #[test]
    fn replaces_the_program_and_keeps_the_old_one_until_the_next_start() {
        let dir = tempfile::tempdir().unwrap();
        // An installed program has another name than the one in the package.
        let program = dir.path().join("pc-inspect.exe");
        std::fs::write(&program, "MZ old").unwrap();
        std::fs::write(dir.path().join(LICENCES), "old").unwrap();
        install(&package(&[(PROGRAM, b"MZ new"), (LICENCES, b"new"), ("PORTABLE.txt", b"x")]), &program).unwrap();
        let read = |name: &str| std::fs::read_to_string(dir.path().join(name)).unwrap();
        assert_eq!(read("pc-inspect.exe"), "MZ new");
        assert_eq!(read(LICENCES), "new");
        assert_eq!(read("pc-inspect.exe.old"), "MZ old");
        assert!(!dir.path().join("pc-inspect.exe.new").exists());
        assert!(!dir.path().join("PORTABLE.txt").exists());
        finish(program.clone());
        for _ in 0..50 {
            if !beside(&program, ".old").exists() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        panic!("the old program is still there");
    }

    #[test]
    fn leaves_the_program_alone_when_the_package_is_wrong() {
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join("pc-inspect.exe");
        std::fs::write(&program, "MZ old").unwrap();
        let wrong = [package(&[("other.exe", b"MZ")]), package(&[(PROGRAM, b"text")]), b"no zip".to_vec()];
        for package in wrong {
            assert!(install(&package, &program).is_err());
            assert_eq!(std::fs::read_to_string(&program).unwrap(), "MZ old");
            assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
        }
    }
}
