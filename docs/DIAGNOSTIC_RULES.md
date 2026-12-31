# Diagnostic rules

The rules live in `src-tauri/core/src/diagnostics.rs`. A result is one of Passed, Warning, Critical, Not tested,
Unsupported or Unknown. Data that could not be read is never Passed.

| Check | Warning | Critical | Basis |
|---|---|---|---|
| Drive: own verdict or critical warning | | failure predicted, any NVMe critical warning bit, any attribute at or below its threshold | NVMe and ATA specifications |
| Drive: unreadable sectors | | any offline uncorrectable sector | data has already been lost |
| Drive: reallocated or pending sectors, NVMe media errors | any | | damage occurred, the drive compensated for it |
| Drive: rated life used | 80% | 100% | endurance rating of the manufacturer; drives can work beyond it |
| Hard disk: power-on time | 40,000 hours | | project convention, about 4.5 years of continuous use |
| Drive temperature | SSD 70 °C, hard disk 55 °C | | project convention, below common limits |
| Drive: verdict only, no counters | result is Unknown | | a verdict alone is not evidence of health |
| Graphics temperature | 90 °C | | project convention |
| Processor temperature, when switched on | 95 °C | | project convention; some processors are designed to reach it under full load |
| Battery capacity left | below 80% | below 60% | 80% is the usual warranty limit; 60% is a project convention |
| Laptop without a battery | yes | | |
| Memory below rated speed | more than 50 MT/s | | firmware table |
| Memory usable by Windows | below 75% of installed | | large integrated graphics reservations are allowed for |
| Windows Memory Diagnostic | | errors found | System event log |
| Recorded hardware errors (WHEA) | any in 30 days | | System event log |
| Recorded drive errors | any in 30 days | | System event log |
| Unexpected shutdowns | 3 in 30 days | | System event log |
| Device Manager problems | any device not switched off on purpose | | |
| Processor or memory use | 90% | | momentary value |
| Free space | below 10% of a volume | | not a health value |
| TPM and Secure Boot | no TPM 2.0, or Secure Boot off | | Windows 11 requirements |
