//! Drives and volumes. Devices are opened for queries only; nothing here can write to a drive.

use super::win::{Device, is_access_denied, wide};
use crate::model::{Drive, DriveHealth, Partition, Reading, StorageInfo, Volume};
use crate::parse::{ata, clean, drive, nvme, u32_at, u64_at};
use windows::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE};
use windows::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
};
use windows::core::HSTRING;

const STORAGE_QUERY_PROPERTY: u32 = 0x002D_1400;
const STORAGE_GET_DEVICE_NUMBER: u32 = 0x002D_1080;
const DISK_GET_DRIVE_GEOMETRY_EX: u32 = 0x0007_00A0;
const DISK_GET_DRIVE_LAYOUT_EX: u32 = 0x0007_0050;
const SMART_SEND_DRIVE_COMMAND: u32 = 0x0007_C084;
const SMART_RCV_DRIVE_DATA: u32 = 0x0007_C088;
const SOURCE: &str = "Windows storage driver";
const MAX_DRIVES: u32 = 64;

pub fn collect() -> StorageInfo {
    let drives = (0..MAX_DRIVES).filter_map(drive_info).collect();
    StorageInfo { drives, volumes: volumes() }
}

fn property(device: &Device, id: u32, capacity: usize) -> Option<Vec<u8>> {
    let mut query = [0u8; 12];
    query[..4].copy_from_slice(&id.to_le_bytes());
    device.control(STORAGE_QUERY_PROPERTY, &query, capacity).ok()
}

fn drive_info(index: u32) -> Option<Drive> {
    let path = format!(r"\\.\PhysicalDrive{index}");
    let device = Device::open(&path, 0).ok()?;
    let descriptor = property(&device, 0, 4096)?;
    let capacity =
        device.control(DISK_GET_DRIVE_GEOMETRY_EX, &[], 256).ok().and_then(|g| u64_at(&g, 24)).filter(|&c| c > 0);
    let removable = descriptor.get(10).is_some_and(|&b| b != 0);
    if removable && capacity.is_none() {
        return None; // An empty card reader slot.
    }
    let text = |offset: usize| {
        let at = u32_at(&descriptor, offset).filter(|&o| o > 0)? as usize;
        let bytes = descriptor.get(at..)?.split(|&b| b == 0).next()?;
        clean(&String::from_utf8_lossy(bytes))
    };
    let bus = u32_at(&descriptor, 28)?;
    let seek_penalty = property(&device, 7, 64).and_then(|d| d.get(8).map(|&b| b != 0));
    let model = match (text(12), text(16)) {
        // ATA drivers put the word "ATA" or the start of the model in the vendor field.
        (Some(v), Some(p)) if bus == 7 && !p.starts_with(&v) => Some(format!("{v} {p}")),
        (_, p) => p,
    };
    let kind = drive::kind(bus, seek_penalty);
    let missing = "The drive does not report this.";
    Some(Drive {
        index,
        vendor: Reading::from_option(
            model.as_deref().and_then(drive::vendor).map(Into::into),
            "Model name",
            "The manufacturer cannot be derived from the model name.",
        ),
        model: Reading::from_option(model, SOURCE, missing),
        capacity_bytes: Reading::from_option(capacity, SOURCE, missing),
        kind: Reading::from_option(kind, SOURCE, "The controller hides whether this is an SSD or a hard disk."),
        interface: Reading::ok(drive::interface(bus).into(), SOURCE),
        firmware: Reading::from_option(text(20), SOURCE, missing),
        serial: Reading::from_option(text(24), SOURCE, missing),
        partitions: Reading::from_option(partitions(&device), SOURCE, "The partition table could not be read."),
        health: health(&device, &path, index, bus),
    })
}

fn partitions(device: &Device) -> Option<Vec<Partition>> {
    let layout = device.control(DISK_GET_DRIVE_LAYOUT_EX, &[], 48 + 144 * 128).ok()?;
    let gpt = u32_at(&layout, 0)? == 1;
    let count = u32_at(&layout, 4)? as usize;
    let entries = layout.get(48..)?.as_chunks::<144>().0.iter().take(count);
    Some(
        entries
            .filter_map(|e| {
                let size_bytes = u64_at(e, 16).filter(|&s| s > 0)?;
                let number = u32_at(e, 24)?;
                let kind = if gpt { drive::gpt_type(e[32..48].try_into().ok()?) } else { drive::mbr_type(e[32]) };
                (gpt || number > 0).then(|| Partition { number, size_bytes, kind: kind.into() })
            })
            .collect(),
    )
}

fn health(device: &Device, path: &str, index: u32, bus: u32) -> Reading<DriveHealth> {
    match bus {
        17 => nvme_health(device, path),
        3 | 11 => ata_health(path, index),
        7 => Reading::unsupported("USB adapters usually do not pass on health data."),
        8 => Reading::unsupported(
            "The RAID controller hides the health data of its drives. Switch the storage mode to AHCI or use the manufacturer's tool.",
        ),
        12 | 13 | 19 => Reading::unsupported("This type of storage has no health data that Windows can read."),
        14..=16 => Reading::unsupported("Virtual drives have no health data."),
        _ => Reading::unsupported("Health data is not available through this interface."),
    }
}

fn nvme_health(device: &Device, path: &str) -> Reading<DriveHealth> {
    // STORAGE_PROPERTY_QUERY (8 bytes) followed by STORAGE_PROTOCOL_SPECIFIC_DATA (40 bytes).
    let mut query = vec![0u8; 8 + 40 + 512];
    for (i, value) in [50u32, 0, 3, 2, 2, 0, 40, 512].into_iter().enumerate() {
        query[i * 4..i * 4 + 4].copy_from_slice(&value.to_le_bytes());
    }
    let request = |d: &Device| d.control(STORAGE_QUERY_PROPERTY, &query, query.len());
    let result = request(device).or_else(|e| {
        // Some drivers insist on read access.
        if is_access_denied(&e) { request(&Device::open(path, GENERIC_READ.0)?) } else { Err(e) }
    });
    match result {
        Ok(out) => {
            let offset = u32_at(&out, 8 + 16).unwrap_or(40) as usize;
            match out.get(8 + offset..).and_then(nvme::parse) {
                Some(health) => Reading::ok(health, "NVMe health log"),
                None => Reading::missing("The drive returned an empty health log."),
            }
        }
        Err(e) if is_access_denied(&e) => {
            Reading::needs_admin("Windows allows this drive's health data for administrators only.")
        }
        Err(_) => Reading::unsupported("The storage driver does not pass on the NVMe health log."),
    }
}

/// SENDCMDINPARAMS for a SMART command.
fn smart_command(index: u32, feature: u8) -> Vec<u8> {
    let mut c = vec![0u8; 33];
    c[..4].copy_from_slice(&512u32.to_le_bytes());
    // Features, sector count, sector number, cylinder low and high (SMART signature), drive, command.
    c[4..11].copy_from_slice(&[feature, 1, 1, 0x4F, 0xC2, 0xA0, 0xB0]);
    c[12] = index as u8;
    c
}

fn ata_health(path: &str, index: u32) -> Reading<DriveHealth> {
    let device = match Device::open(path, GENERIC_READ.0 | GENERIC_WRITE.0) {
        Ok(d) => d,
        Err(e) if is_access_denied(&e) => {
            return Reading::needs_admin("Windows allows SATA drive health data for administrators only.");
        }
        Err(e) => return Reading::missing(format!("The drive could not be opened: {}", e.message())),
    };
    let sector = |feature: u8| {
        let out = device.control(SMART_RCV_DRIVE_DATA, &smart_command(index, feature), 16 + 512).ok()?;
        Some(out.get(16..)?.to_vec())
    };
    let verdict = || {
        // The drive answers in the cylinder registers: unchanged when healthy, F4/2C when a threshold was exceeded.
        let out = device.control(SMART_SEND_DRIVE_COMMAND, &smart_command(index, 0xDA), 16 + 512).ok()?;
        match (out.get(16 + 3)?, out.get(16 + 4)?) {
            (0x4F, 0xC2) => Some(true),
            (0xF4, 0x2C) => Some(false),
            _ => None,
        }
    };
    match sector(0xD0).and_then(|values| ata::parse(&values, sector(0xD1).as_deref(), verdict())) {
        Some(health) => Reading::ok(health, "ATA SMART"),
        None => Reading::unsupported("The drive or its driver does not return SMART data."),
    }
}

fn volumes() -> Vec<Volume> {
    // SAFETY: no arguments.
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|i| mask & (1 << i) != 0)
        .filter_map(|i| {
            let letter = char::from(b'A' + i);
            let mount = HSTRING::from(format!("{letter}:\\"));
            // SAFETY: valid string. 2 is removable and 3 is fixed; network and optical drives are left out.
            matches!(unsafe { GetDriveTypeW(&mount) }, 2 | 3).then(|| volume(letter, &mount)).flatten()
        })
        .collect()
}

fn volume(letter: char, mount: &HSTRING) -> Option<Volume> {
    let (mut label, mut system) = ([0u16; 256], [0u16; 64]);
    let (mut total, mut free) = (0u64, 0u64);
    // SAFETY: the wrappers pass the buffer lengths.
    let (named, sized) = unsafe {
        (
            GetVolumeInformationW(mount, Some(&mut label), None, None, None, Some(&mut system)).is_ok(),
            GetDiskFreeSpaceExW(mount, None, Some(&mut total), Some(&mut free)).is_ok(),
        )
    };
    let number = Device::open(&format!(r"\\.\{letter}:"), 0)
        .and_then(|d| d.control(STORAGE_GET_DEVICE_NUMBER, &[], 12))
        .ok()
        .and_then(|n| u32_at(&n, 4));
    if !named && !sized && number.is_none() {
        return None; // No medium.
    }
    let locked = "The volume is locked, encrypted or not formatted.";
    let source = "Windows file system";
    Some(Volume {
        mount: format!("{letter}:\\"),
        label: Reading::from_option(
            named.then(|| wide(&label)).filter(|l| !l.is_empty()),
            source,
            "The volume has no label.",
        ),
        file_system: Reading::from_option(named.then(|| wide(&system)), source, locked),
        total_bytes: Reading::from_option(sized.then_some(total), source, locked),
        free_bytes: Reading::from_option(sized.then_some(free), source, locked),
        drive_index: Reading::from_option(number, source, "The volume is not on a single physical drive."),
    })
}
