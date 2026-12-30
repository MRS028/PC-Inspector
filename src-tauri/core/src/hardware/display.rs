use super::win::{registry, wide};
use crate::model::{DisplayInfo, Reading};
use crate::parse::{clean, edid};
use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, WIN32_ERROR};

const SOURCE: &str = "Windows display configuration";

type Config = (Vec<DISPLAYCONFIG_PATH_INFO>, Vec<DISPLAYCONFIG_MODE_INFO>);

fn active() -> Result<Config, WIN32_ERROR> {
    // The layout can change between the two calls, in which case Windows asks for a larger buffer.
    for _ in 0..4 {
        let (mut paths, mut modes) = (0u32, 0u32);
        // SAFETY: the arrays have the lengths that are passed.
        unsafe {
            GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut paths, &mut modes)
                .ok()
                .map_err(|_| WIN32_ERROR(1))?;
            let mut p = vec![DISPLAYCONFIG_PATH_INFO::default(); paths as usize];
            let mut m = vec![DISPLAYCONFIG_MODE_INFO::default(); modes as usize];
            match QueryDisplayConfig(
                QDC_ONLY_ACTIVE_PATHS,
                &mut paths,
                p.as_mut_ptr(),
                &mut modes,
                m.as_mut_ptr(),
                None,
            ) {
                WIN32_ERROR(0) => {
                    p.truncate(paths as usize);
                    m.truncate(modes as usize);
                    return Ok((p, m));
                }
                ERROR_INSUFFICIENT_BUFFER => continue,
                e => return Err(e),
            }
        }
    }
    Err(ERROR_INSUFFICIENT_BUFFER)
}

pub fn collect() -> Reading<Vec<DisplayInfo>> {
    match active() {
        Ok((paths, modes)) => Reading::ok(paths.iter().map(|p| display(p, &modes)).collect(), SOURCE),
        Err(e) => Reading::missing(format!("Windows did not return the display configuration (error {}).", e.0)),
    }
}

fn header<T>(kind: DISPLAYCONFIG_DEVICE_INFO_TYPE, path: &DISPLAYCONFIG_PATH_INFO) -> DISPLAYCONFIG_DEVICE_INFO_HEADER {
    DISPLAYCONFIG_DEVICE_INFO_HEADER {
        r#type: kind,
        size: size_of::<T>() as u32,
        adapterId: path.targetInfo.adapterId,
        id: path.targetInfo.id,
    }
}

fn display(path: &DISPLAYCONFIG_PATH_INFO, modes: &[DISPLAYCONFIG_MODE_INFO]) -> DisplayInfo {
    let mut target = DISPLAYCONFIG_TARGET_DEVICE_NAME {
        header: header::<DISPLAYCONFIG_TARGET_DEVICE_NAME>(DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, path),
        ..Default::default()
    };
    let mut color = DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO {
        header: header::<DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO>(
            DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO,
            path,
        ),
        ..Default::default()
    };
    // SAFETY: each packet starts with a header that states its type and size.
    let (named, colored) = unsafe {
        (DisplayConfigGetDeviceInfo(&mut target.header) == 0, DisplayConfigGetDeviceInfo(&mut color.header) == 0)
    };
    let edid = named.then(|| wide(&target.monitorDevicePath)).and_then(|p| read_edid(&p));
    let source_mode = {
        // SAFETY: plain integers share the union.
        let index = unsafe { path.sourceInfo.Anonymous.modeInfoIdx } as usize;
        modes.get(index).filter(|m| m.infoType == DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE).map(|m| {
            // SAFETY: the member is selected by `infoType`.
            let s = unsafe { m.Anonymous.sourceMode };
            (s.width, s.height)
        })
    };
    let rate = path.targetInfo.refreshRate;
    let hz = (rate.Denominator > 0 && rate.Numerator > 0)
        .then(|| (f64::from(rate.Numerator) / f64::from(rate.Denominator) * 100.0).round() / 100.0);
    let (connection, internal) = connection(path.targetInfo.outputTechnology.0);
    let friendly = named.then(|| clean(&wide(&target.monitorFriendlyDeviceName))).flatten();
    let e = edid.as_ref();
    let no_edid = "The display does not identify itself (no EDID entry).";
    // SAFETY: the flags are plain bits: 0 supported, 1 enabled.
    let bits = unsafe { color.Anonymous.value };
    let color_missing = "Windows does not report color information for this display.";
    DisplayInfo {
        name: Reading::from_option(friendly.or_else(|| e.and_then(|e| e.name.clone())), "EDID", no_edid),
        manufacturer: Reading::from_option(
            e.map(|e| edid::vendor_name(&e.vendor_id).map_or_else(|| format!("PNP id {}", e.vendor_id), Into::into)),
            "EDID",
            no_edid,
        ),
        serial: Reading::from_option(e.and_then(|e| e.serial.clone()), "EDID", "The display reports no serial number."),
        manufacture_year: Reading::from_option(e.and_then(|e| e.year), "EDID", no_edid),
        internal: Reading::ok(internal, SOURCE),
        width: Reading::from_option(source_mode.map(|m| m.0), SOURCE, "The active mode is unknown."),
        height: Reading::from_option(source_mode.map(|m| m.1), SOURCE, "The active mode is unknown."),
        native_width: Reading::from_option(e.and_then(|e| e.native).map(|n| n.0), "EDID", no_edid),
        native_height: Reading::from_option(e.and_then(|e| e.native).map(|n| n.1), "EDID", no_edid),
        refresh_hz: Reading::from_option(hz, SOURCE, "The refresh rate is unknown."),
        diagonal_inches: Reading::from_option(
            e.and_then(|e| e.diagonal_inches),
            "EDID",
            "The display does not report its size.",
        ),
        bits_per_channel: Reading::from_option(
            (colored && color.bitsPerColorChannel > 0).then_some(color.bitsPerColorChannel),
            SOURCE,
            color_missing,
        ),
        hdr_supported: Reading::from_option(colored.then_some(bits & 1 != 0), SOURCE, color_missing),
        hdr_enabled: Reading::from_option(colored.then_some(bits & 2 != 0), SOURCE, color_missing),
        connection: Reading::from_option(connection.map(Into::into), SOURCE, "The type of connection is unknown."),
    }
}

/// `\\?\DISPLAY#DEL41D9#5&1234&0&UID4352#{guid}` names the registry key that holds the EDID.
fn read_edid(path: &str) -> Option<edid::Edid> {
    let mut parts = path.trim_start_matches(r"\\?\").split('#');
    let (bus, id, instance) = (parts.next()?, parts.next()?, parts.next()?);
    let key = format!(r"SYSTEM\CurrentControlSet\Enum\{bus}\{id}\{instance}\Device Parameters");
    edid::parse(&registry::bytes(&key, "EDID")?)
}

fn connection(technology: i32) -> (Option<&'static str>, bool) {
    match technology {
        0 => (Some("VGA"), false),
        1..=3 => (Some("Analog video"), false),
        4 => (Some("DVI"), false),
        5 => (Some("HDMI"), false),
        6 => (Some("Built-in (LVDS)"), true),
        10 => (Some("DisplayPort"), false),
        11 => (Some("Built-in (eDP)"), true),
        15 => (Some("Miracast"), false),
        16 | 17 => (Some("Indirect (USB or virtual)"), false),
        18 => (Some("DisplayPort over USB4"), false),
        i32::MIN => (Some("Built-in"), true),
        _ => (None, false),
    }
}
