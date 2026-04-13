use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum DataMode {
    Live,
    Mock,
    HybridDev,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum MetricStatus {
    Loading,
    Ready,
    Unavailable,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum DataSource {
    Live,
    Mock,
    Estimated,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub enum ConfidenceLevel {
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub enum SystemState {
    Healthy,
    Warm,
    Hot,
    ThermallyConstrained,
    Critical,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum BatteryState {
    Charging,
    DrainingNormally,
    DrainingFast,
    AbnormalDrain,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum PressureState {
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum EventSeverity {
    Neutral,
    Elevated,
    Critical,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    ChargerConnected,
    ChargerDisconnected,
    TempRisingFast,
    BatteryDrainSpike,
    LoadSpike,
    NewHeavyProcess,
    ClockDropUnderHeat,
    ThermalConstraintLikelyStart,
    ThermalConstraintLikelyEnd,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum MetricValue {
    Number(f64),
    Text(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MetricValueDto {
    pub status: MetricStatus,
    pub value: Option<MetricValue>,
    pub unit: Option<String>,
    pub source: DataSource,
    pub confidence: ConfidenceLevel,
}

impl MetricValueDto {
    pub fn loading() -> Self {
        Self {
            status: MetricStatus::Loading,
            value: None,
            unit: None,
            source: DataSource::Live,
            confidence: ConfidenceLevel::Low,
        }
    }

    pub fn unavailable(source: DataSource) -> Self {
        Self {
            status: MetricStatus::Unavailable,
            value: None,
            unit: None,
            source,
            confidence: ConfidenceLevel::Low,
        }
    }

    pub fn number(value: f64, unit: impl Into<String>, source: DataSource, confidence: ConfidenceLevel) -> Self {
        Self {
            status: MetricStatus::Ready,
            value: Some(MetricValue::Number(value)),
            unit: Some(unit.into()),
            source,
            confidence,
        }
    }

    pub fn text(value: impl Into<String>, unit: Option<&str>, source: DataSource, confidence: ConfidenceLevel) -> Self {
        Self {
            status: MetricStatus::Ready,
            value: Some(MetricValue::Text(value.into())),
            unit: unit.map(str::to_string),
            source,
            confidence,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CapabilityDto {
    pub cpu_temp: bool,
    pub gpu_temp: bool,
    pub avg_clock: bool,
    pub battery_rate: bool,
    pub battery_time_remaining: bool,
    pub process_command_line: bool,
}

impl Default for CapabilityDto {
    fn default() -> Self {
        Self {
            cpu_temp: false,
            gpu_temp: false,
            avg_clock: true,
            battery_rate: false,
            battery_time_remaining: true,
            process_command_line: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OverviewMetricsDto {
    pub cpu_temp: MetricValueDto,
    pub gpu_temp: MetricValueDto,
    pub cpu_load: MetricValueDto,
    pub ram_pressure: MetricValueDto,
    pub battery_percent: MetricValueDto,
    pub battery_rate: MetricValueDto,
    pub avg_clock: MetricValueDto,
}

impl Default for OverviewMetricsDto {
    fn default() -> Self {
        Self {
            cpu_temp: MetricValueDto::loading(),
            gpu_temp: MetricValueDto::loading(),
            cpu_load: MetricValueDto::loading(),
            ram_pressure: MetricValueDto::loading(),
            battery_percent: MetricValueDto::loading(),
            battery_rate: MetricValueDto::loading(),
            avg_clock: MetricValueDto::loading(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TimelineEventDto {
    pub id: i64,
    pub ts: DateTime<Utc>,
    pub kind: EventKind,
    pub severity: EventSeverity,
    pub text: String,
    pub process_name: Option<String>,
    pub pid: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProcessSummaryDto {
    pub pid: Option<u32>,
    pub name: String,
    pub cpu_pct: MetricValueDto,
    pub memory_mb: MetricValueDto,
    pub intensity: EventSeverity,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OffendersDto {
    pub top_cpu: Option<ProcessSummaryDto>,
    pub top_ram: Option<ProcessSummaryDto>,
    pub biggest_cpu_riser: Option<ProcessSummaryDto>,
    pub newest_heavy: Option<ProcessSummaryDto>,
    pub summary_sentence: String,
}

impl Default for OffendersDto {
    fn default() -> Self {
        Self {
            top_cpu: None,
            top_ram: None,
            biggest_cpu_riser: None,
            newest_heavy: None,
            summary_sentence: "No unusual activity.".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BatterySummaryDto {
    pub state: BatteryState,
    pub level: MetricValueDto,
    pub rate: MetricValueDto,
    pub time_remaining: MetricValueDto,
}

impl Default for BatterySummaryDto {
    fn default() -> Self {
        Self {
            state: BatteryState::DrainingNormally,
            level: MetricValueDto::loading(),
            rate: MetricValueDto::loading(),
            time_remaining: MetricValueDto::loading(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OverviewDto {
    pub captured_at: DateTime<Utc>,
    pub system_state: SystemState,
    pub battery_state: BatteryState,
    pub pressure_state: PressureState,
    pub top_cause: String,
    pub explanation_body: String,
    pub suggested_action: String,
    pub metrics: OverviewMetricsDto,
    pub recent_events: Vec<TimelineEventDto>,
    pub battery_summary: BatterySummaryDto,
    pub top_offender: Option<ProcessSummaryDto>,
    pub capabilities: CapabilityDto,
}

impl Default for OverviewDto {
    fn default() -> Self {
        Self {
            captured_at: Utc::now(),
            system_state: SystemState::Healthy,
            battery_state: BatteryState::DrainingNormally,
            pressure_state: PressureState::Low,
            top_cause: "System is running normally.".to_string(),
            explanation_body: "No significant pressure was detected in the last few minutes.".to_string(),
            suggested_action: "No action needed right now.".to_string(),
            metrics: OverviewMetricsDto::default(),
            recent_events: Vec::new(),
            battery_summary: BatterySummaryDto::default(),
            top_offender: None,
            capabilities: CapabilityDto::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SettingsDto {
    pub launch_on_login: bool,
    pub data_mode: DataMode,
}

impl Default for SettingsDto {
    fn default() -> Self {
        Self {
            launch_on_login: false,
            data_mode: DataMode::Live,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BootstrapDto {
    pub overview: OverviewDto,
    pub timeline: Vec<TimelineEventDto>,
    pub offenders: OffendersDto,
    pub settings: SettingsDto,
    pub monitoring_paused: bool,
}

#[derive(Debug, Clone)]
pub struct SystemMetrics {
    pub cpu_load_pct: f64,
    pub avg_clock_mhz: Option<f64>,
    pub ram_used_mb: u64,
    pub ram_total_mb: u64,
    pub ram_pressure_pct: f64,
    pub source: DataSource,
}

#[derive(Debug, Clone)]
pub struct BatteryMetrics {
    pub on_ac: Option<bool>,
    pub percent: Option<f64>,
    pub rate_watts: Option<f64>,
    pub rate_pct_per_hour: Option<f64>,
    pub time_remaining_minutes: Option<i64>,
    pub source: DataSource,
}

#[derive(Debug, Clone)]
pub struct ThermalMetrics {
    pub cpu_temp_c: Option<f64>,
    pub gpu_temp_c: Option<f64>,
    pub source: DataSource,
    pub confidence: ConfidenceLevel,
}

#[derive(Debug, Clone)]
pub struct ProcessRecord {
    pub pid: u32,
    pub name: String,
    pub cpu_pct: f64,
    pub memory_mb: u64,
    pub cpu_delta_pct: f64,
    pub started_at: Option<DateTime<Utc>>,
    // Reserved for a later elevated/helper backend where command line visibility is available.
    #[allow(dead_code)]
    pub command_line: Option<String>,
    pub source: DataSource,
}

#[derive(Debug, Clone)]
pub struct SensorFrame {
    pub captured_at: DateTime<Utc>,
    pub system: SystemMetrics,
    pub battery: BatteryMetrics,
    pub thermal: ThermalMetrics,
    pub processes: Vec<ProcessRecord>,
    pub capabilities: CapabilityDto,
}

#[derive(Debug, Clone)]
pub struct StateSnapshot {
    pub system_state: SystemState,
    pub battery_state: BatteryState,
    pub pressure_state: PressureState,
}

impl StateSnapshot {
    pub fn new(system_state: SystemState, battery_state: BatteryState, pressure_state: PressureState) -> Self {
        Self {
            system_state,
            battery_state,
            pressure_state,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Explanation {
    pub headline: String,
    pub body: String,
    pub action: String,
}
