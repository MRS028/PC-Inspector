use crate::model::{kinds, model};
use serde::{Deserialize, Serialize};
#[cfg(test)]
use ts_rs::TS;

kinds! {
    pub enum Theme { System, Light, Dark }
    pub enum Language { En, Bn }
}

model! {
    #[serde(default)]
    pub struct Settings {
        pub theme: Theme,
        pub language: Language,
        pub live_monitoring: bool,
        pub refresh_ms: u32,
        /// Permission to read the processor temperature through a PawnIO driver the user installed.
        pub cpu_temperature: bool,
        pub show_identifiers: bool,
        pub privacy: PrivacyOptions,
        pub report: ReportPreferences,
    }

    /// `true` keeps the identifier in exported reports. Everything is removed by default.
    #[derive(Default)]
    #[serde(default)]
    pub struct PrivacyOptions {
        pub include_serials: bool,
        pub include_mac: bool,
        pub include_ip: bool,
        pub include_hostname: bool,
    }

    #[serde(default)]
    pub struct ReportPreferences {
        pub business_name: String,
        pub inspector_name: String,
        pub include_benchmarks: bool,
        pub include_smart_attributes: bool,
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::System,
            language: Language::En,
            live_monitoring: true,
            refresh_ms: 2000,
            cpu_temperature: false,
            show_identifiers: false,
            privacy: PrivacyOptions::default(),
            report: ReportPreferences::default(),
        }
    }
}

impl Default for ReportPreferences {
    fn default() -> Self {
        Self {
            business_name: String::new(),
            inspector_name: String::new(),
            include_benchmarks: true,
            include_smart_attributes: true,
        }
    }
}

impl Settings {
    /// Forces values that came from a file or the UI into their supported range.
    pub fn normalized(mut self) -> Self {
        self.refresh_ms = self.refresh_ms.clamp(500, 60_000);
        for s in [&mut self.report.business_name, &mut self.report.inspector_name] {
            *s = s.trim().chars().take(120).collect();
        }
        self
    }
}
