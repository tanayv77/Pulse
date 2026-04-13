use std::time::Duration;

use chrono::{DateTime, Utc};

use crate::events::{ConfidenceLevel, ProcessRecord, SensorFrame};
use crate::sampling::window::{RollingWindow, WindowPoint};

// Some derived signals are staged for explanation and future helper-backed sensors,
// so not every field is consumed in the current v1 pipeline yet.
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct DerivedFeatures {
    pub cpu_load_avg_30s: f64,
    pub ram_pressure_avg_30s: f64,
    pub clock_avg_30s: Option<f64>,
    pub clock_baseline_2m: Option<f64>,
    pub clock_drop_ratio: Option<f64>,
    pub cpu_temp_latest: Option<f64>,
    pub gpu_temp_latest: Option<f64>,
    pub cpu_temp_rise_60s: Option<f64>,
    pub hot_temp_sustained: bool,
    pub warm_temp_sustained: bool,
    pub critical_temp_sustained: bool,
    pub top_offender: Option<ProcessRecord>,
    pub top_ram_process: Option<ProcessRecord>,
    pub biggest_cpu_riser: Option<ProcessRecord>,
    pub newest_heavy: Option<ProcessRecord>,
    pub battery_rate_baseline_watts: Option<f64>,
    pub battery_rate_ratio: Option<f64>,
    pub battery_rate_ratio_60s: Option<f64>,
    pub battery_rate_ratio_90s: Option<f64>,
    pub battery_rate_avg_60s_watts: Option<f64>,
    pub battery_rate_avg_90s_watts: Option<f64>,
    pub battery_rate_pct_per_hour: Option<f64>,
    pub battery_percent_delta_10m: Option<f64>,
    pub thermal_confident: bool,
    pub charger_recently_changed: bool,
}

pub fn derive(window: &RollingWindow, frame: &SensorFrame) -> DerivedFeatures {
    let cpu_load_avg_30s = window
        .average(Duration::from_secs(30), |point| Some(point.cpu_load_pct))
        .unwrap_or(frame.system.cpu_load_pct);
    let ram_pressure_avg_30s = window
        .average(Duration::from_secs(30), |point| Some(point.ram_pressure_pct))
        .unwrap_or(frame.system.ram_pressure_pct);
    let clock_avg_30s = window.average(Duration::from_secs(30), |point| point.avg_clock_mhz);
    let clock_baseline_2m = window.average(Duration::from_secs(120), |point| point.avg_clock_mhz);
    let clock_drop_ratio = match (frame.system.avg_clock_mhz, clock_baseline_2m) {
        (Some(current), Some(baseline)) if baseline > 0.0 => Some(current / baseline),
        _ => None,
    };

    let cpu_temp_latest = frame.thermal.cpu_temp_c;
    let gpu_temp_latest = frame.thermal.gpu_temp_c;
    let cpu_temp_rise_60s = match (cpu_temp_latest, window.delta(Duration::from_secs(60), |point| point.cpu_temp_c)) {
        (Some(_), Some(delta)) => Some(delta),
        _ => None,
    };

    let warm_temp_sustained = sustained_with_current(
        window,
        frame.captured_at,
        Duration::from_secs(20),
        Duration::from_secs(4),
        |point| point.cpu_temp_c.map(|temp| temp >= 75.0).unwrap_or(false),
        cpu_temp_latest.map(|temp| temp >= 75.0).unwrap_or(false),
    );
    let hot_temp_sustained = sustained_with_current(
        window,
        frame.captured_at,
        Duration::from_secs(20),
        Duration::from_secs(4),
        |point| point.cpu_temp_c.map(|temp| temp >= 85.0).unwrap_or(false),
        cpu_temp_latest.map(|temp| temp >= 85.0).unwrap_or(false),
    );
    let critical_temp_sustained = sustained_with_current(
        window,
        frame.captured_at,
        Duration::from_secs(15),
        Duration::from_secs(4),
        |point| point.cpu_temp_c.map(|temp| temp >= 95.0).unwrap_or(false),
        cpu_temp_latest.map(|temp| temp >= 95.0).unwrap_or(false),
    );

    let top_offender = frame
        .processes
        .iter()
        .cloned()
        .max_by(|left, right| left.cpu_pct.total_cmp(&right.cpu_pct));
    let top_ram_process = frame
        .processes
        .iter()
        .cloned()
        .max_by(|left, right| left.memory_mb.cmp(&right.memory_mb));
    let biggest_cpu_riser = frame
        .processes
        .iter()
        .cloned()
        .max_by(|left, right| left.cpu_delta_pct.total_cmp(&right.cpu_delta_pct));
    let newest_heavy = frame
        .processes
        .iter()
        .filter(|process| process.cpu_pct >= 10.0)
        .cloned()
        .max_by(|left, right| {
            left.started_at
                .unwrap_or(frame.captured_at)
                .cmp(&right.started_at.unwrap_or(frame.captured_at))
        });

    let current_rate_watts = frame.battery.rate_watts.map(f64::abs);
    let battery_rate_baseline_watts = window.average(Duration::from_secs(600), |point| point.battery_rate_watts.map(f64::abs));
    let battery_rate_ratio = match (current_rate_watts, battery_rate_baseline_watts) {
        (Some(current), Some(baseline)) if baseline.abs() > f64::EPSILON => Some(current / baseline.abs()),
        _ => None,
    };
    let battery_rate_avg_60s_watts = average_with_current(
        window,
        frame.captured_at,
        Duration::from_secs(60),
        Duration::from_secs(12),
        |point| point.battery_rate_watts.map(f64::abs),
        current_rate_watts,
    );
    let battery_rate_avg_90s_watts = average_with_current(
        window,
        frame.captured_at,
        Duration::from_secs(90),
        Duration::from_secs(12),
        |point| point.battery_rate_watts.map(f64::abs),
        current_rate_watts,
    );
    let battery_rate_ratio_60s = match (battery_rate_avg_60s_watts, battery_rate_baseline_watts) {
        (Some(current), Some(baseline)) if baseline.abs() > f64::EPSILON => Some(current / baseline.abs()),
        _ => None,
    };
    let battery_rate_ratio_90s = match (battery_rate_avg_90s_watts, battery_rate_baseline_watts) {
        (Some(current), Some(baseline)) if baseline.abs() > f64::EPSILON => Some(current / baseline.abs()),
        _ => None,
    };
    let battery_percent_delta_10m = match (frame.battery.percent, window.delta(Duration::from_secs(600), |point| point.battery_percent)) {
        (Some(_), Some(delta)) => Some(delta),
        _ => None,
    };

    let thermal_confident = frame.thermal.confidence >= ConfidenceLevel::Medium && frame.thermal.cpu_temp_c.is_some();
    let charger_recently_changed = window
        .recent_events(Duration::from_secs(180))
        .iter()
        .any(|event| matches!(event.kind, crate::events::EventKind::ChargerConnected | crate::events::EventKind::ChargerDisconnected));

    DerivedFeatures {
        cpu_load_avg_30s,
        ram_pressure_avg_30s,
        clock_avg_30s,
        clock_baseline_2m,
        clock_drop_ratio,
        cpu_temp_latest,
        gpu_temp_latest,
        cpu_temp_rise_60s,
        hot_temp_sustained,
        warm_temp_sustained,
        critical_temp_sustained,
        top_offender,
        top_ram_process,
        biggest_cpu_riser,
        newest_heavy,
        battery_rate_baseline_watts,
        battery_rate_ratio,
        battery_rate_ratio_60s,
        battery_rate_ratio_90s,
        battery_rate_avg_60s_watts,
        battery_rate_avg_90s_watts,
        battery_rate_pct_per_hour: frame.battery.rate_pct_per_hour,
        battery_percent_delta_10m,
        thermal_confident,
        charger_recently_changed,
    }
}

fn sustained_with_current<F>(
    window: &RollingWindow,
    current_ts: DateTime<Utc>,
    within: Duration,
    tolerance: Duration,
    predicate: F,
    current_matches: bool,
) -> bool
where
    F: Fn(&WindowPoint) -> bool,
{
    if !current_matches {
        return false;
    }

    let points = window.recent_points(within);
    let Some(oldest_ts) = points.last().map(|point| point.ts) else {
        return false;
    };
    let covered = current_ts
        .signed_duration_since(oldest_ts)
        .to_std()
        .unwrap_or_default();

    covered >= within.saturating_sub(tolerance) && points.iter().all(|point| predicate(point))
}

fn average_with_current<F>(
    window: &RollingWindow,
    current_ts: DateTime<Utc>,
    within: Duration,
    tolerance: Duration,
    selector: F,
    current_value: Option<f64>,
) -> Option<f64>
where
    F: Fn(&WindowPoint) -> Option<f64>,
{
    let current_value = current_value?;
    let points = window.recent_points(within);
    let oldest_ts = points.last().map(|point| point.ts)?;
    let covered = current_ts
        .signed_duration_since(oldest_ts)
        .to_std()
        .unwrap_or_default();
    if covered < within.saturating_sub(tolerance) {
        return None;
    }

    let mut sum = current_value;
    let mut count = 1_u32;
    for point in points {
        sum += selector(point)?;
        count += 1;
    }

    Some(sum / count as f64)
}
