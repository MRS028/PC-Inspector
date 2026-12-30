use super::win::{self, PnpDevice, from_ptr};
use crate::model::{NetworkAdapter, NetworkKind, Reading};
use std::net::{Ipv4Addr, Ipv6Addr};
use windows::Win32::NetworkManagement::IpHelper::*;
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::Networking::WinSock::{AF_INET, AF_INET6, AF_UNSPEC, SOCKADDR_IN, SOCKADDR_IN6};
use windows::core::{GUID, PCWSTR};

const NET_CLASS: GUID = GUID::from_u128(0x4d36e972_e325_11ce_bfc1_08002be10318);
const BLUETOOTH_CLASS: GUID = GUID::from_u128(0xe0cbf06c_cd8b_4647_bb8a_263b43f0f974);
const SOURCE: &str = "Windows IP Helper";

pub fn collect() -> Reading<Vec<NetworkAdapter>> {
    let devices = win::pnp_devices(Some(&NET_CLASS)).unwrap_or_default();
    let Some(mut out) = interfaces(&devices) else {
        return Reading::missing("Windows did not return the list of network adapters.");
    };
    out.extend(bluetooth());
    Reading::ok(out, SOURCE)
}

fn interfaces(devices: &[PnpDevice]) -> Option<Vec<NetworkAdapter>> {
    let flags =
        GAA_FLAG_INCLUDE_ALL_INTERFACES | GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
    let mut size = 32 * 1024u32;
    let mut buffer: Vec<u64>;
    let mut out = Vec::new();
    // SAFETY: the buffer has the size passed, is aligned, and outlives the linked list inside it.
    unsafe {
        let mut tries = 0;
        loop {
            buffer = vec![0u64; (size as usize).div_ceil(8)];
            let list = buffer.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
            match GetAdaptersAddresses(AF_UNSPEC.0.into(), flags, None, Some(list), &mut size) {
                0 => break,
                111 if tries < 4 => tries += 1, // ERROR_BUFFER_OVERFLOW
                _ => return None,
            }
        }
        let mut next = buffer.as_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
        while let Some(a) = next.as_ref() {
            next = a.Next;
            if is_physical(a) {
                out.push(adapter(a, devices));
            }
        }
    }
    Some(out)
}

unsafe fn is_physical(a: &IP_ADAPTER_ADDRESSES_LH) -> bool {
    let mut row = MIB_IF_ROW2 { InterfaceLuid: a.Luid, ..Default::default() };
    // SAFETY: the row identifies the interface by LUID.
    if unsafe { GetIfEntry2(&mut row) }.is_err() {
        return false;
    }
    // Bit 0: hardware interface. Bit 1: filter interface.
    row.InterfaceAndOperStatusFlags._bitfield & 0b11 == 0b01
}

unsafe fn adapter(a: &IP_ADAPTER_ADDRESSES_LH, devices: &[PnpDevice]) -> NetworkAdapter {
    // SAFETY: strings and address lists belong to the buffer held by the caller.
    unsafe {
        let model = from_ptr(PCWSTR(a.Description.0));
        let device = devices.iter().find(|d| d.name == model || d.description == model);
        let (mut v4, mut v6) = (Vec::new(), Vec::new());
        let mut next = a.FirstUnicastAddress;
        while let Some(u) = next.as_ref() {
            next = u.Next;
            let Some(address) = u.Address.lpSockaddr.as_ref() else { continue };
            if address.sa_family == AF_INET {
                let s = &*u.Address.lpSockaddr.cast::<SOCKADDR_IN>();
                v4.push(Ipv4Addr::from(s.sin_addr.S_un.S_addr.to_ne_bytes()).to_string());
            } else if address.sa_family == AF_INET6 {
                let s = &*u.Address.lpSockaddr.cast::<SOCKADDR_IN6>();
                v6.push(Ipv6Addr::from(s.sin6_addr.u.Byte).to_string());
            }
        }
        let connected = a.OperStatus == IfOperStatusUp;
        let mac = &a.PhysicalAddress[..(a.PhysicalAddressLength as usize).min(8)];
        let speed = Some(a.TransmitLinkSpeed).filter(|&s| connected && s > 0 && s != u64::MAX);
        let addresses = |list: Vec<String>| {
            let some = (!list.is_empty()).then_some(list);
            Reading::from_option(some, SOURCE, "No address is assigned.")
        };
        let missing = "Device Manager has no matching entry.";
        NetworkAdapter {
            name: from_ptr(PCWSTR(a.FriendlyName.0)),
            kind: match a.IfType {
                71 => NetworkKind::WiFi,
                6 if model.contains("Bluetooth") => NetworkKind::Other,
                6 => NetworkKind::Ethernet,
                243 | 244 => NetworkKind::Cellular,
                _ => NetworkKind::Other,
            },
            model,
            manufacturer: Reading::from_option(device.and_then(|d| d.manufacturer.clone()), "Device Manager", missing),
            driver_version: Reading::from_option(
                device.and_then(|d| d.driver_version.clone()),
                "Device Manager",
                missing,
            ),
            connected,
            link_bps: Reading::from_option(
                speed,
                SOURCE,
                if connected { "The driver does not report the link speed." } else { "The adapter is not connected." },
            ),
            ipv4: addresses(v4),
            ipv6: addresses(v6),
            mac: Reading::from_option(
                (!mac.is_empty()).then(|| mac.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(":")),
                SOURCE,
                "The adapter has no MAC address.",
            ),
        }
    }
}

fn not_applicable<T>() -> Reading<T> {
    Reading::unsupported("Not applicable to a Bluetooth radio.")
}

/// The radio itself. Paired devices and protocol drivers of the same class sit on the Bluetooth bus instead.
fn bluetooth() -> Vec<NetworkAdapter> {
    win::pnp_devices(Some(&BLUETOOTH_CLASS))
        .unwrap_or_default()
        .into_iter()
        .filter(|d| ["USB\\", "PCI\\", "ACPI\\", "UART"].iter().any(|bus| d.instance.starts_with(bus)))
        .map(|d| NetworkAdapter {
            name: "Bluetooth".into(),
            model: d.name,
            manufacturer: Reading::from_option(d.manufacturer, "Device Manager", "Not stated by the driver."),
            kind: NetworkKind::Bluetooth,
            driver_version: Reading::from_option(d.driver_version, "Device Manager", "Not stated by the driver."),
            connected: false,
            link_bps: not_applicable(),
            ipv4: not_applicable(),
            ipv6: not_applicable(),
            mac: not_applicable(),
        })
        .collect()
}
