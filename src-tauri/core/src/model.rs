//! Data shared by collectors, rules, reports and the user interface.
//!
//! TypeScript definitions are generated from this file: `npm run types`.

use serde::{Deserialize, Serialize};
#[cfg(test)]
use ts_rs::TS;

macro_rules! model {
    ($($item:item)*) => {$(
        #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
        #[cfg_attr(test, derive(TS), ts(export, export_to = "model.ts"))]
        $item
    )*};
}
macro_rules! kinds {
    ($($item:item)*) => {$(
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[cfg_attr(test, derive(TS), ts(export, export_to = "model.ts"))]
        #[serde(rename_all = "snake_case")]
        $item
    )*};
}
pub(crate) use {kinds, model};

model! {
    /// A value, or the reason there is none. A missing value can never be mistaken for zero.
    #[serde(tag = "state", rename_all = "snake_case")]
    pub enum Reading<T> {
        Available { value: T, source: String },
        Unavailable { reason: String },
        NotSupported { reason: String },
        NeedsAdmin { reason: String },
    }
}

impl Status {
    fn unknown() -> Self {
        Self::Unknown
    }
}

impl<T> Reading<T> {
    pub fn ok(value: T, source: &str) -> Self {
        Self::Available { value, source: source.into() }
    }
    pub fn missing(reason: impl Into<String>) -> Self {
        Self::Unavailable { reason: reason.into() }
    }
    pub fn unsupported(reason: impl Into<String>) -> Self {
        Self::NotSupported { reason: reason.into() }
    }
    pub fn needs_admin(reason: impl Into<String>) -> Self {
        Self::NeedsAdmin { reason: reason.into() }
    }
    pub fn from_option(value: Option<T>, source: &str, reason: &str) -> Self {
        match value {
            Some(v) => Self::ok(v, source),
            None => Self::missing(reason),
        }
    }
    pub fn get(&self) -> Option<&T> {
        match self {
            Self::Available { value, .. } => Some(value),
            _ => None,
        }
    }
    /// Why there is no value; `None` when there is one.
    pub fn reason(&self) -> Option<&str> {
        match self {
            Self::Available { .. } => None,
            Self::Unavailable { reason } | Self::NotSupported { reason } | Self::NeedsAdmin { reason } => Some(reason),
        }
    }
    pub fn is_needs_admin(&self) -> bool {
        matches!(self, Self::NeedsAdmin { .. })
    }
    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> Reading<U> {
        match self {
            Self::Available { value, source } => Reading::Available { value: f(value), source },
            Self::Unavailable { reason } => Reading::Unavailable { reason },
            Self::NotSupported { reason } => Reading::NotSupported { reason },
            Self::NeedsAdmin { reason } => Reading::NeedsAdmin { reason },
        }
    }
}

impl<T: Copy> Reading<T> {
    pub fn val(&self) -> Option<T> {
        self.get().copied()
    }
}

impl<T> Default for Reading<T> {
    fn default() -> Self {
        Self::missing("Not collected.")
    }
}

kinds! {
    pub enum FormFactor { Desktop, Laptop, Tablet, AllInOne, MiniPc, Server, Virtual, Other }
    pub enum GpuKind { Integrated, Dedicated, Software }
    pub enum DriveKind { Hdd, SataSsd, NvmeSsd, Ssd, Usb, MemoryCard, Virtual, Other }
    pub enum NetworkKind { Ethernet, WiFi, Bluetooth, Cellular, Other }
    pub enum BatteryState { Charging, Discharging, Idle, Critical }
}

model! {
    #[derive(Default)]
    pub struct Inventory {
        pub collected_at: String,
        /// Whether the collection ran with administrator rights.
        pub elevated: bool,
        pub system: Reading<SystemInfo>,
        pub os: Reading<OsInfo>,
        pub cpu: Reading<CpuInfo>,
        pub gpus: Reading<Vec<GpuInfo>>,
        pub memory: Reading<MemoryInfo>,
        pub board: Reading<BoardInfo>,
        pub storage: Reading<StorageInfo>,
        pub displays: Reading<Vec<DisplayInfo>>,
        pub batteries: Reading<Vec<BatteryInfo>>,
        pub network: Reading<Vec<NetworkAdapter>>,
        pub problem_devices: Reading<Vec<ProblemDevice>>,
        pub events: Reading<EventSummary>,
    }

    #[derive(Default)]
    pub struct SystemInfo {
        pub manufacturer: Reading<String>,
        pub model: Reading<String>,
        pub family: Reading<String>,
        pub form_factor: Reading<FormFactor>,
        pub serial: Reading<String>,
        pub hostname: Reading<String>,
    }

    #[derive(Default)]
    pub struct OsInfo {
        pub edition: Reading<String>,
        pub version: Reading<String>,
        pub build: Reading<String>,
        pub architecture: Reading<String>,
        pub installed_at: Reading<String>,
        pub booted_at: Reading<String>,
    }

    #[derive(Default)]
    pub struct CpuInfo {
        pub vendor: Reading<String>,
        pub model: Reading<String>,
        pub family: Reading<String>,
        pub generation: Reading<String>,
        pub architecture: Reading<String>,
        /// Family, model and stepping from CPUID.
        pub signature: Reading<String>,
        pub socket: Reading<String>,
        pub physical_cores: Reading<u32>,
        pub logical_processors: Reading<u32>,
        pub base_mhz: Reading<u32>,
        pub max_mhz: Reading<u32>,
        pub l1_data_kb: Reading<u32>,
        pub l1_instruction_kb: Reading<u32>,
        pub l2_kb: Reading<u32>,
        pub l3_kb: Reading<u32>,
        pub tdp_watts: Reading<u32>,
        pub virtualization_supported: Reading<bool>,
        pub virtualization_enabled: Reading<bool>,
        pub instruction_sets: Reading<Vec<String>>,
    }

    pub struct GpuInfo {
        /// Stable for one boot only; joins static data with live samples.
        pub id: String,
        pub vendor: Reading<String>,
        pub model: String,
        pub kind: Reading<GpuKind>,
        pub dedicated_bytes: Reading<u64>,
        pub shared_bytes: Reading<u64>,
        pub driver_version: Reading<String>,
        pub driver_date: Reading<String>,
    }

    #[derive(Default)]
    pub struct MemoryInfo {
        /// Memory usable by Windows.
        pub usable_bytes: Reading<u64>,
        /// Sum of the installed modules.
        pub installed_bytes: Reading<u64>,
        pub modules: Reading<Vec<MemoryModule>>,
        pub slots_total: Reading<u32>,
        pub slots_populated: Reading<u32>,
        pub max_capacity_bytes: Reading<u64>,
    }

    pub struct MemoryModule {
        pub slot: String,
        pub capacity_bytes: Reading<u64>,
        pub manufacturer: Reading<String>,
        pub part_number: Reading<String>,
        pub serial: Reading<String>,
        pub memory_type: Reading<String>,
        pub form_factor: Reading<String>,
        pub rated_mts: Reading<u32>,
        pub configured_mts: Reading<u32>,
    }

    #[derive(Default)]
    pub struct BoardInfo {
        pub manufacturer: Reading<String>,
        pub product: Reading<String>,
        pub version: Reading<String>,
        pub serial: Reading<String>,
        pub chipset: Reading<String>,
        pub bios_vendor: Reading<String>,
        pub bios_version: Reading<String>,
        pub bios_date: Reading<String>,
        pub uefi: Reading<bool>,
        pub secure_boot: Reading<bool>,
        pub tpm_version: Reading<String>,
        pub expansion_slots: Reading<Vec<ExpansionSlot>>,
    }

    pub struct ExpansionSlot {
        pub name: String,
        pub kind: String,
        pub in_use: Reading<bool>,
    }

    pub struct StorageInfo {
        pub drives: Vec<Drive>,
        pub volumes: Vec<Volume>,
    }

    pub struct Drive {
        pub index: u32,
        pub model: Reading<String>,
        pub vendor: Reading<String>,
        pub capacity_bytes: Reading<u64>,
        pub kind: Reading<DriveKind>,
        pub interface: Reading<String>,
        pub firmware: Reading<String>,
        pub serial: Reading<String>,
        pub partitions: Reading<Vec<Partition>>,
        pub health: Reading<DriveHealth>,
    }

    pub struct Partition {
        pub number: u32,
        pub size_bytes: u64,
        pub kind: String,
    }

    #[derive(Default)]
    pub struct DriveHealth {
        pub protocol: String,
        /// The drive's own overall verdict. Never sufficient evidence on its own.
        pub self_assessment_ok: Reading<bool>,
        pub warnings: Reading<Vec<String>>,
        pub temperature_c: Reading<i32>,
        pub power_on_hours: Reading<u64>,
        pub power_cycles: Reading<u64>,
        pub host_writes_bytes: Reading<u64>,
        pub percentage_used: Reading<u32>,
        pub available_spare: Reading<u32>,
        pub spare_threshold: Reading<u32>,
        pub media_errors: Reading<u64>,
        pub unsafe_shutdowns: Reading<u64>,
        pub reallocated_sectors: Reading<u64>,
        pub pending_sectors: Reading<u64>,
        pub uncorrectable_sectors: Reading<u64>,
        pub attributes: Vec<SmartAttribute>,
    }

    pub struct SmartAttribute {
        pub id: u8,
        pub name: String,
        pub current: u8,
        pub worst: u8,
        pub threshold: Option<u8>,
        pub raw: u64,
    }

    pub struct Volume {
        pub mount: String,
        pub label: Reading<String>,
        pub file_system: Reading<String>,
        pub total_bytes: Reading<u64>,
        pub free_bytes: Reading<u64>,
        pub drive_index: Reading<u32>,
    }

    pub struct DisplayInfo {
        pub name: Reading<String>,
        pub manufacturer: Reading<String>,
        pub serial: Reading<String>,
        pub manufacture_year: Reading<u32>,
        pub internal: Reading<bool>,
        pub width: Reading<u32>,
        pub height: Reading<u32>,
        pub native_width: Reading<u32>,
        pub native_height: Reading<u32>,
        pub refresh_hz: Reading<f64>,
        pub diagonal_inches: Reading<f64>,
        pub bits_per_channel: Reading<u32>,
        pub hdr_supported: Reading<bool>,
        pub hdr_enabled: Reading<bool>,
        pub connection: Reading<String>,
    }

    #[derive(Default)]
    pub struct BatteryInfo {
        pub manufacturer: Reading<String>,
        pub model: Reading<String>,
        pub serial: Reading<String>,
        pub chemistry: Reading<String>,
        pub design_mwh: Reading<u32>,
        pub full_charge_mwh: Reading<u32>,
        pub remaining_mwh: Reading<u32>,
        pub charge_percent: Reading<f64>,
        /// Full charge capacity divided by design capacity, only when both are plausible.
        pub health_percent: Reading<f64>,
        pub cycle_count: Reading<u32>,
        pub state: Reading<BatteryState>,
        pub voltage_mv: Reading<u32>,
        pub temperature_c: Reading<f64>,
    }

    pub struct NetworkAdapter {
        pub name: String,
        pub model: String,
        pub manufacturer: Reading<String>,
        pub kind: NetworkKind,
        pub driver_version: Reading<String>,
        pub connected: bool,
        pub link_bps: Reading<u64>,
        pub ipv4: Reading<Vec<String>>,
        pub ipv6: Reading<Vec<String>>,
        pub mac: Reading<String>,
    }

    pub struct ProblemDevice {
        pub name: String,
        pub code: u32,
        pub meaning: String,
    }

    #[derive(Default)]
    pub struct EventSummary {
        pub window_days: u32,
        pub hardware_errors: Reading<u32>,
        pub disk_errors: Reading<u32>,
        pub unexpected_shutdowns: Reading<u32>,
        pub memory_test: Reading<MemoryTest>,
    }

    pub struct MemoryTest {
        pub at: String,
        pub errors_found: bool,
    }

    #[derive(Default)]
    pub struct LiveSample {
        pub at: String,
        pub uptime_seconds: Reading<u64>,
        pub cpu_percent: Reading<f64>,
        pub cpu_mhz: Reading<f64>,
        pub cpu_temperature_c: Reading<f64>,
        /// 100 means no limit is imposed by firmware or the operating system.
        pub cpu_limit_percent: Reading<f64>,
        pub memory_used_bytes: Reading<u64>,
        pub memory_total_bytes: Reading<u64>,
        pub gpus: Vec<GpuLive>,
        pub thermal_zones: Reading<Vec<ThermalZone>>,
        pub battery_percent: Reading<f64>,
    }

    pub struct GpuLive {
        pub id: String,
        pub model: String,
        pub utilization_percent: Reading<f64>,
        pub temperature_c: Reading<f64>,
        pub core_mhz: Reading<f64>,
        pub memory_mhz: Reading<f64>,
        pub dedicated_used_bytes: Reading<u64>,
    }

    pub struct ThermalZone {
        pub name: String,
        pub celsius: f64,
    }
}

kinds! {
    pub enum Status { Passed, Warning, Critical, NotTested, Unsupported, Unknown }
    pub enum DiagnosticCategory { Cpu, Gpu, Memory, Storage, Battery, System }
    pub enum PhysicalStatus { Passed, Concern, Failed, NotTested, NotApplicable }
    pub enum CheckBasis { Automated, UserConfirmed }
    pub enum Condition { New, Used, Refurbished }
    pub enum Usage { Office, Programming, WebDevelopment, AiMl, Gaming, VideoEditing, Education, Everyday }
    pub enum Verdict { NoConcernsFound, CheckConcerns, SeriousConcerns, NotEnoughInformation }
    pub enum Area { Storage, Battery, Stability, Physical, Suitability }
    pub enum ClaimResult { Matches, Differs, Unknown }
    pub enum FitLevel { Recommended, Minimum, Below, Unknown }
    pub enum PriceLevel { NotAssessed, UnusuallyLow, Below, Near, Above }
    pub enum UpgradePart { Memory, Storage, Graphics, Processor, Battery }
    pub enum Outlook { Possible, Limited, NotPossible, Unknown }
    pub enum BenchmarkKind { CpuSingle, CpuMulti, Memory, StorageSequential, StorageRandom }
}

model! {
    pub struct Fact {
        pub label: String,
        pub value: String,
    }

    pub struct DiagnosticResult {
        pub id: String,
        pub category: DiagnosticCategory,
        pub title: String,
        pub status: Status,
        pub summary: String,
        pub facts: Vec<Fact>,
        pub limitations: String,
        pub at: String,
    }

    pub struct PhysicalCheck {
        pub id: String,
        pub status: PhysicalStatus,
        pub basis: CheckBasis,
        #[serde(default)]
        pub note: String,
        pub at: String,
    }

    pub struct Metric {
        pub id: String,
        pub label: String,
        pub value: f64,
        pub unit: String,
        pub higher_is_better: bool,
    }

    pub struct BenchmarkRun {
        pub id: String,
        pub at: String,
        /// Results are comparable only when this and `config` are equal.
        pub suite_version: u32,
        pub kind: BenchmarkKind,
        pub config: String,
        pub metrics: Vec<Metric>,
        pub elapsed_ms: u64,
        /// Hottest thermal zone of the firmware, which is not necessarily the processor.
        pub temperature_start_c: Option<f64>,
        pub temperature_end_c: Option<f64>,
        pub cpu_model: Option<String>,
    }

    pub struct InspectionDocument {
        /// Always `pc-inspect/inspection`.
        pub format: String,
        pub schema_version: u32,
        pub app_version: String,
        pub id: String,
        pub created_at: String,
        pub label: String,
        /// Names of the identifier groups that were removed.
        pub redacted: Vec<String>,
        pub inventory: Inventory,
        pub diagnostics: Vec<DiagnosticResult>,
        pub benchmarks: Vec<BenchmarkRun>,
        pub physical: Vec<PhysicalCheck>,
        #[serde(default)]
        pub notes: String,
        #[serde(default)]
        pub deal: Option<Deal>,
        #[serde(default)]
        pub assessment: Option<Assessment>,
    }

    /// Everything the user enters by hand.
    #[derive(Default)]
    #[serde(default)]
    pub struct InspectionInput {
        pub label: String,
        pub deal: Option<Deal>,
        pub physical: Vec<PhysicalCheck>,
        pub notes: String,
    }

    pub struct Deal {
        pub condition: Condition,
        pub usage: Usage,
        pub price: Option<f64>,
        /// What the user found as a usual local price for the same model and condition.
        pub reference_price: Option<f64>,
        #[serde(default)]
        pub currency: String,
        /// `None` when not known; 0 when there is none.
        pub warranty_months: Option<u32>,
        #[serde(default)]
        pub claims: Claims,
    }

    /// What the seller says about the computer, as the user typed it.
    #[derive(Default)]
    #[serde(default)]
    pub struct Claims {
        pub processor: String,
        pub memory_gb: Option<u32>,
        pub ssd_gb: Option<u32>,
        pub graphics: String,
    }

    pub struct ClaimCheck {
        pub part: UpgradePart,
        pub claimed: String,
        pub found: String,
        pub result: ClaimResult,
    }

    pub struct Assessment {
        pub methodology_version: u32,
        pub verdict: Verdict,
        pub headline: String,
        /// 0 to 100 over the areas with evidence; absent when less than half could be judged.
        pub score: Option<u32>,
        /// Share of the weight that is backed by evidence.
        pub coverage_percent: u32,
        pub areas: Vec<AreaScore>,
        pub fit: Vec<FitItem>,
        /// Only what the user entered as told by the seller.
        #[serde(default)]
        pub claims: Vec<ClaimCheck>,
        /// Every measured or recorded value next to what it should be.
        #[serde(default)]
        pub results: Vec<TestResult>,
        /// How well the computer suits each kind of use, without any input.
        #[serde(default)]
        pub uses: Vec<UseFit>,
        pub risks: Vec<Risk>,
        /// For the seller, based on the findings and on how the computer is sold.
        #[serde(default)]
        pub questions: Vec<String>,
        pub missing: Vec<String>,
        pub price: PriceAssessment,
        pub performance: Vec<String>,
        pub upgrades: Vec<UpgradeAdvice>,
        pub checklist: Vec<String>,
        pub disclaimer: String,
    }

    pub struct AreaScore {
        pub area: Area,
        pub weight: u32,
        /// 0 to 1: how much of this area could be judged.
        pub evidence: f64,
        pub score: Option<u32>,
        pub deductions: Vec<Deduction>,
        pub basis: String,
        /// The worst finding in this area; reports of version 0.1.0 do not have it.
        #[serde(default = "Status::unknown")]
        pub status: Status,
        /// The result in one sentence without technical terms.
        #[serde(default)]
        pub plain: String,
    }

    pub struct Deduction {
        pub points: u32,
        pub reason: String,
    }

    pub struct FitItem {
        pub component: String,
        pub level: FitLevel,
        pub found: String,
        pub minimum: String,
        pub recommended: String,
    }

    pub struct TestResult {
        pub id: String,
        pub title: String,
        pub found: String,
        pub expected: String,
        /// Not tested, unknown, or the result of the comparison.
        pub status: Status,
    }

    pub struct UseFit {
        pub usage: Usage,
        /// The weakest part decides.
        pub level: FitLevel,
        /// The parts that are not at the recommended level.
        pub limits: Vec<FitItem>,
    }

    pub struct Risk {
        pub status: Status,
        pub title: String,
        pub text: String,
        /// What it means in daily use, and what to do. Empty in reports of version 0.1.0.
        #[serde(default)]
        pub meaning: String,
        #[serde(default)]
        pub action: String,
    }

    pub struct PriceAssessment {
        pub level: PriceLevel,
        pub difference_percent: Option<f64>,
        pub text: String,
    }

    pub struct UpgradeAdvice {
        pub part: UpgradePart,
        pub outlook: Outlook,
        pub summary: String,
        pub evidence: Vec<Evidence>,
        /// What must be checked before buying the part.
        pub cautions: Vec<String>,
    }

    pub struct Evidence {
        pub text: String,
        pub source: String,
        pub url: Option<String>,
    }

    pub struct InspectionSummary {
        pub id: String,
        pub created_at: String,
        pub label: String,
        pub imported: bool,
        pub device: String,
        pub size_bytes: u64,
    }
}
