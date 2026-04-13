use std::time::Duration;

use chrono::Utc;

use crate::detection::features::DerivedFeatures;
use crate::events::{EventKind, EventSeverity, StateSnapshot, SystemState, TimelineEventDto};
use crate::sampling::window::RollingWindow;

pub fn detect_events(
    window: &RollingWindow,
    frame: &crate::events::SensorFrame,
    features: &DerivedFeatures,
    previous_state: Option<&StateSnapshot>,
    current_state: &StateSnapshot,
    next_id: &mut i64,
) -> Vec<TimelineEventDto> {
    let mut events = Vec::new();
    let previous = window.latest();

    if let Some(previous_point) = previous {
        match (previous_point.on_ac, frame.battery.on_ac) {
            (Some(false), Some(true)) if !window.has_recent_event(EventKind::ChargerConnected, Duration::from_secs(45)) => {
                events.push(build_event(
                    next_id,
                    EventKind::ChargerConnected,
                    EventSeverity::Neutral,
                    "Charger connected".to_string(),
                    None,
                    None,
                ));
            }
            (Some(true), Some(false)) if !window.has_recent_event(EventKind::ChargerDisconnected, Duration::from_secs(45)) => {
                events.push(build_event(
                    next_id,
                    EventKind::ChargerDisconnected,
                    EventSeverity::Neutral,
                    "Charger disconnected".to_string(),
                    None,
                    None,
                ));
            }
            _ => {}
        }
    }

    if features.cpu_temp_rise_60s.map(|rise| rise >= 6.0).unwrap_or(false)
        && !window.has_recent_event(EventKind::TempRisingFast, Duration::from_secs(120))
    {
        let value = frame.thermal.cpu_temp_c.unwrap_or_default().round();
        events.push(build_event(
            next_id,
            EventKind::TempRisingFast,
            EventSeverity::Elevated,
            format!("Temperature rose quickly to {value:.0}C"),
            None,
            None,
        ));
    }

    if window
        .delta(Duration::from_secs(30), |point| Some(point.cpu_load_pct))
        .map(|delta| delta >= 25.0)
        .unwrap_or(false)
        && !window.has_recent_event(EventKind::LoadSpike, Duration::from_secs(90))
    {
        events.push(build_event(
            next_id,
            EventKind::LoadSpike,
            EventSeverity::Elevated,
            "System load spiked over the last 30 seconds".to_string(),
            features.top_offender.as_ref().map(|process| process.name.clone()),
            features.top_offender.as_ref().map(|process| process.pid),
        ));
    }

    if frame.battery.on_ac == Some(false)
        && (features.battery_rate_ratio_60s.map(|ratio| ratio >= 1.35).unwrap_or(false)
            || features
                .battery_rate_avg_60s_watts
                .map(|rate| rate >= 15.0)
                .unwrap_or(false))
        && !window.has_recent_event(EventKind::BatteryDrainSpike, Duration::from_secs(180))
    {
        events.push(build_event(
            next_id,
            EventKind::BatteryDrainSpike,
            EventSeverity::Elevated,
            "Battery drain jumped above the recent baseline".to_string(),
            None,
            None,
        ));
    }

    if let Some(process) = features
        .biggest_cpu_riser
        .as_ref()
        .filter(|process| process.cpu_delta_pct >= 15.0 || process.cpu_pct >= 20.0)
    {
        if !window.has_recent_event(EventKind::NewHeavyProcess, Duration::from_secs(180)) {
            events.push(build_event(
                next_id,
                EventKind::NewHeavyProcess,
                EventSeverity::Elevated,
                format!("{} became a heavier background load", process.name),
                Some(process.name.clone()),
                Some(process.pid),
            ));
        }
    }

    if current_state.system_state >= SystemState::Hot
        && features.clock_drop_ratio.map(|ratio| ratio <= 0.85).unwrap_or(false)
        && !window.has_recent_event(EventKind::ClockDropUnderHeat, Duration::from_secs(180))
    {
        events.push(build_event(
            next_id,
            EventKind::ClockDropUnderHeat,
            EventSeverity::Critical,
            "Average clock speed dropped while the system stayed hot".to_string(),
            None,
            None,
        ));
    }

    match previous_state.map(|state| state.system_state) {
        Some(previous) if previous != SystemState::ThermallyConstrained && current_state.system_state == SystemState::ThermallyConstrained => {
            events.push(build_event(
                next_id,
                EventKind::ThermalConstraintLikelyStart,
                EventSeverity::Critical,
                "Thermal constraint likely started".to_string(),
                features.top_offender.as_ref().map(|process| process.name.clone()),
                features.top_offender.as_ref().map(|process| process.pid),
            ));
        }
        Some(SystemState::ThermallyConstrained) if current_state.system_state != SystemState::ThermallyConstrained => {
            events.push(build_event(
                next_id,
                EventKind::ThermalConstraintLikelyEnd,
                EventSeverity::Neutral,
                "Thermal constraint likely ended".to_string(),
                None,
                None,
            ));
        }
        _ => {}
    }

    events
}

fn build_event(
    next_id: &mut i64,
    kind: EventKind,
    severity: EventSeverity,
    text: String,
    process_name: Option<String>,
    pid: Option<u32>,
) -> TimelineEventDto {
    *next_id += 1;
    TimelineEventDto {
        id: *next_id,
        ts: Utc::now(),
        kind,
        severity,
        text,
        process_name,
        pid,
    }
}
