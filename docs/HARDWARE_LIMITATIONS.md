# Technical limitations of Windows hardware interfaces

| Information | Interface used | Limitation |
|---|---|---|
| CPU temperature | PawnIO driver, optional | No documented user-mode API. Off by default; needs a driver the user installs and administrator rights, see ADR-9. Intel with a package sensor and AMD Ryzen or newer only. ACPI thermal zones are shown separately and labelled as such, because they are often static or measure another location |
| CPU TDP | none | Not exposed by CPUID or SMBIOS. Reported as not supported rather than guessed |
| CPU current clock | PDH `% Processor Performance` x base clock | An average over all cores for the sampling interval |
| CPU throttling | PDH `Performance Limit Flags` | Shows firmware / OS imposed limits. Not populated on all systems |
| GPU temperature, clocks | D3DKMT adapter performance data | WDDM 2.4 or later. Depends on the driver; integrated GPUs commonly do not report |
| GPU integrated or dedicated | DXCore `IsIntegrated` | Windows 10 2004 or later |
| VRAM | DXGI | Dedicated memory reported by the driver. Integrated GPUs report a firmware reservation |
| RAM modules, slots, maximum capacity | SMBIOS types 16 and 17 | Written by firmware; some vendors fill it incorrectly. Soldered memory is not always marked |
| RAM speed | SMBIOS type 17 | Rated and configured speed in MT/s as recorded by firmware, not a measurement |
| Chipset | PCI device names | Known only when the chipset driver or inbox INF names it |
| TPM | TBS | Version only; attestation state is not evaluated |
| NVMe health | `IOCTL_STORAGE_QUERY_PROPERTY` | Not available behind some RAID / VMD / USB bridges |
| SATA SMART | `SMART_RCV_DRIVE_DATA` | Needs administrator rights. Attribute meaning is vendor specific; only widely agreed attributes are interpreted |
| USB drives | varies | Bridges commonly block health data |
| SSD total writes | NVMe log, SATA attribute 241 / 246 | NVMe is standardised. The SATA unit differs by vendor, so the raw value is shown when the unit is unknown |
| Battery | battery class IOCTLs | Capacity is the battery controller's estimate. Cycle count and temperature are often missing |
| Display size, manufacturer | EDID | Size has 1 cm or 1 mm resolution; some panels leave names empty |
| Physical condition | user | Software cannot see ports, hinges, noise, liquid damage or replaced parts |

SMART and wear data can be reset or falsified on refurbished drives. A clean result is an absence of recorded problems,
not proof of a healthy component.
