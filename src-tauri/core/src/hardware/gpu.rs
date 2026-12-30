use super::win::{self, PnpDevice};
use crate::model::{GpuInfo, GpuKind, Reading};
use windows::Wdk::Graphics::Direct3D::*;
use windows::Win32::Foundation::{LUID, NTSTATUS};
use windows::Win32::Graphics::DXCore::{IDXCoreAdapter, IDXCoreAdapterFactory, IsIntegrated};
use windows::Win32::Graphics::Dxgi::*;
use windows::core::{GUID, HRESULT, Interface, s};

const DISPLAY_CLASS: GUID = GUID::from_u128(0x4d36e968_e325_11ce_bfc1_08002be10318);

pub struct Adapter {
    pub luid: LUID,
    desc: DXGI_ADAPTER_DESC1,
}

impl Adapter {
    /// Matches the instance names of the GPU performance counters.
    pub fn id(&self) -> String {
        format!("luid_0x{:08X}_0x{:08X}", self.luid.HighPart, self.luid.LowPart)
    }
    pub fn model(&self) -> String {
        crate::parse::clean(&win::wide(&self.desc.Description)).unwrap_or_else(|| "Unnamed graphics adapter".into())
    }
}

/// Hardware adapters only; the Microsoft software renderer is left out.
pub fn adapters() -> windows::core::Result<Vec<Adapter>> {
    let mut out: Vec<Adapter> = Vec::new();
    // SAFETY: COM objects are reference counted by the wrapper types.
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1()?;
        for i in 0.. {
            let Ok(adapter) = factory.EnumAdapters1(i) else { break };
            let desc = adapter.GetDesc1()?;
            let software = desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0;
            let known = out.iter().any(|a| a.luid == desc.AdapterLuid);
            if !software && !known && !(desc.VendorId == 0x1414 && desc.DeviceId == 0x8C) {
                out.push(Adapter { luid: desc.AdapterLuid, desc });
            }
        }
    }
    Ok(out)
}

/// DXCore exists since Windows 10 2004, so it is resolved at run time.
fn dxcore() -> Option<IDXCoreAdapterFactory> {
    type Create = unsafe extern "system" fn(*const GUID, *mut *mut core::ffi::c_void) -> HRESULT;
    // SAFETY: signature of DXCoreCreateAdapterFactory from dxcore.h; the result is owned on success.
    unsafe {
        let create = win::system_function::<Create>("dxcore.dll", s!("DXCoreCreateAdapterFactory"))?;
        let mut raw = std::ptr::null_mut();
        create(&IDXCoreAdapterFactory::IID, &mut raw).ok().ok()?;
        (!raw.is_null()).then(|| IDXCoreAdapterFactory::from_raw(raw))
    }
}

fn is_integrated(factory: &IDXCoreAdapterFactory, luid: LUID) -> Option<bool> {
    let mut value = 0u8;
    // SAFETY: the property is a one byte boolean.
    unsafe {
        let adapter: IDXCoreAdapter = factory.GetAdapterByLuid(&luid).ok()?;
        adapter.GetProperty(IsIntegrated, 1, (&raw mut value).cast()).ok()?;
    }
    Some(value != 0)
}

fn driver<'a>(devices: &'a [PnpDevice], desc: &DXGI_ADAPTER_DESC1) -> Option<&'a PnpDevice> {
    let id = format!("PCI\\VEN_{:04X}&DEV_{:04X}&SUBSYS_{:08X}", desc.VendorId, desc.DeviceId, desc.SubSysId);
    devices.iter().find(|d| d.hardware_ids.iter().any(|h| h.to_uppercase().starts_with(&id)))
}

pub fn collect() -> Reading<Vec<GpuInfo>> {
    let adapters = match adapters() {
        Ok(a) => a,
        Err(e) => return Reading::missing(format!("The graphics interface of Windows failed: {}", e.message())),
    };
    let devices = win::pnp_devices(Some(&DISPLAY_CLASS)).unwrap_or_default();
    let dxcore = dxcore();
    let gpus = adapters
        .iter()
        .map(|a| {
            let device = driver(&devices, &a.desc);
            let vendor = match a.desc.VendorId {
                0x10DE => Some("NVIDIA"),
                0x1002 | 0x1022 => Some("AMD"),
                0x8086 => Some("Intel"),
                0x5143 | 0x4D4F_4351 => Some("Qualcomm"),
                0x1414 => Some("Microsoft"),
                _ => None,
            };
            let missing = "Device Manager has no matching entry.";
            GpuInfo {
                id: a.id(),
                vendor: Reading::from_option(vendor.map(Into::into), "DXGI", "The vendor id is not known."),
                model: a.model(),
                kind: Reading::from_option(
                    dxcore
                        .as_ref()
                        .and_then(|f| is_integrated(f, a.luid))
                        .map(|integrated| if integrated { GpuKind::Integrated } else { GpuKind::Dedicated }),
                    "DXCore",
                    "Windows 10 version 2004 or later is needed to tell integrated and dedicated graphics apart.",
                ),
                dedicated_bytes: Reading::ok(a.desc.DedicatedVideoMemory as u64, "DXGI"),
                shared_bytes: Reading::ok(a.desc.SharedSystemMemory as u64, "DXGI"),
                driver_version: Reading::from_option(
                    device.and_then(|d| d.driver_version.clone()),
                    "Device Manager",
                    missing,
                ),
                driver_date: Reading::from_option(
                    device.and_then(|d| d.driver_date.clone()),
                    "Device Manager",
                    missing,
                ),
            }
        })
        .collect();
    Reading::ok(gpus, "DXGI")
}

/// Kernel graphics interface, the source Task Manager uses for temperature.
pub struct Kernel {
    query: unsafe extern "system" fn(*const D3DKMT_QUERYADAPTERINFO) -> NTSTATUS,
    close: unsafe extern "system" fn(*const D3DKMT_CLOSEADAPTER) -> NTSTATUS,
    open: unsafe extern "system" fn(*mut D3DKMT_OPENADAPTERFROMLUID) -> NTSTATUS,
}

#[derive(Default)]
pub struct PerfData {
    pub temperature_c: Option<f64>,
    pub core_mhz: Option<f64>,
    pub memory_mhz: Option<f64>,
}

impl Kernel {
    pub fn load() -> Option<Self> {
        // SAFETY: signatures from d3dkmthk.h.
        unsafe {
            Some(Self {
                query: win::system_function("gdi32.dll", s!("D3DKMTQueryAdapterInfo"))?,
                close: win::system_function("gdi32.dll", s!("D3DKMTCloseAdapter"))?,
                open: win::system_function("gdi32.dll", s!("D3DKMTOpenAdapterFromLuid"))?,
            })
        }
    }

    pub fn read(&self, luid: LUID) -> PerfData {
        let mut out = PerfData::default();
        let mut open = D3DKMT_OPENADAPTERFROMLUID { AdapterLuid: luid, hAdapter: 0 };
        // SAFETY: each request passes a structure of the type that belongs to it, with its exact size.
        unsafe {
            if (self.open)(&mut open).is_err() {
                return out;
            }
            let mut adapter = D3DKMT_ADAPTER_PERFDATA::default();
            if self.request(open.hAdapter, KMTQAITYPE_ADAPTERPERFDATA, &mut adapter) {
                // Tenths of a degree. Zero means that the driver does not fill the field.
                let celsius = f64::from(adapter.Temperature) / 10.0;
                out.temperature_c = (1.0..=130.0).contains(&celsius).then_some(celsius);
                out.memory_mhz = (adapter.MemoryFrequency > 0).then_some(adapter.MemoryFrequency as f64 / 1e6);
            }
            let mut node = D3DKMT_NODE_PERFDATA::default();
            if self.request(open.hAdapter, KMTQAITYPE_NODEPERFDATA, &mut node) {
                out.core_mhz = (node.Frequency > 0).then_some(node.Frequency as f64 / 1e6);
            }
            let _ = (self.close)(&D3DKMT_CLOSEADAPTER { hAdapter: open.hAdapter });
        }
        out
    }

    unsafe fn request<T>(&self, adapter: u32, kind: KMTQUERYADAPTERINFOTYPE, data: &mut T) -> bool {
        let info = D3DKMT_QUERYADAPTERINFO {
            hAdapter: adapter,
            Type: kind,
            pPrivateDriverData: (data as *mut T).cast(),
            PrivateDriverDataSize: size_of::<T>() as u32,
        };
        // SAFETY: `info` describes `data` exactly.
        unsafe { (self.query)(&info).is_ok() }
    }
}
