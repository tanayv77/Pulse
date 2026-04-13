use crate::detection::features::DerivedFeatures;
use crate::events::{BatteryState, PressureState, SensorFrame, StateSnapshot, SystemState};
use crate::sampling::window::RollingWindow;

pub fn classify(window: &RollingWindow, frame: &SensorFrame, features: &DerivedFeatures) -> StateSnapshot {
    let pressure_state = classify_pressure(features);
    let battery_state = classify_battery(features, frame);
    let system_state = classify_system(window, frame, features, pressure_state);
    StateSnapshot::new(system_state, battery_state, pressure_state)
}

fn classify_system(
    window: &RollingWindow,
    frame: &SensorFrame,
    features: &DerivedFeatures,
    pressure_state: PressureState,
) -> SystemState {
    if features.thermal_confident && frame.thermal.cpu_temp_c.map(|temp| temp >= 95.0).unwrap_or(false) {
        return SystemState::Critical;
    }

    if features.thermal_confident
        && features.hot_temp_sustained
        && frame.system.cpu_load_pct >= 45.0
        && features.clock_drop_ratio.map(|ratio| ratio <= 0.85).unwrap_or(false)
    {
        if window.state_duration(SystemState::ThermallyConstrained).as_secs() >= 90
            && features.clock_drop_ratio.map(|ratio| ratio <= 0.75).unwrap_or(false)
        {
            return SystemState::Critical;
        }

        return SystemState::ThermallyConstrained;
    }

    if features.thermal_confident
        && (features.hot_temp_sustained
            || (frame.thermal.cpu_temp_c.map(|temp| temp >= 85.0).unwrap_or(false)
                && features.cpu_temp_rise_60s.map(|rise| rise >= 6.0).unwrap_or(false)))
    {
        return SystemState::Hot;
    }

    if features.thermal_confident && features.warm_temp_sustained {
        return SystemState::Warm;
    }

    if frame.system.cpu_load_pct >= 70.0 || pressure_state == PressureState::High {
        return SystemState::Warm;
    }

    SystemState::Healthy
}

fn classify_battery(features: &DerivedFeatures, frame: &SensorFrame) -> BatteryState {
    match frame.battery.on_ac {
        Some(true) => BatteryState::Charging,
        _ => {
            let abnormal_by_ratio = features
                .battery_rate_ratio_90s
                .map(|ratio| ratio >= 1.8)
                .unwrap_or(false);
            let abnormal_by_watts = features
                .battery_rate_avg_90s_watts
                .map(|rate| rate >= 22.0)
                .unwrap_or(false);
            if abnormal_by_ratio || abnormal_by_watts {
                BatteryState::AbnormalDrain
            } else {
                let fast_by_ratio = features
                    .battery_rate_ratio_60s
                    .map(|ratio| ratio >= 1.35)
                    .unwrap_or(false);
                let fast_by_watts = features
                    .battery_rate_avg_60s_watts
                    .map(|rate| rate >= 15.0)
                    .unwrap_or(false);
                if fast_by_ratio || fast_by_watts {
                BatteryState::DrainingFast
                } else {
                    BatteryState::DrainingNormally
                }
            }
        }
    }
}

fn classify_pressure(features: &DerivedFeatures) -> PressureState {
    if features.cpu_load_avg_30s >= 75.0
        || features.ram_pressure_avg_30s >= 88.0
        || features.top_offender.as_ref().map(|process| process.cpu_pct >= 25.0).unwrap_or(false)
    {
        PressureState::High
    } else if features.cpu_load_avg_30s >= 45.0 || features.ram_pressure_avg_30s >= 70.0 {
        PressureState::Medium
    } else {
        PressureState::Low
    }
}

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use super::*;
    use crate::events::{
        BatteryMetrics, CapabilityDto, ConfidenceLevel, DataSource, ProcessRecord, SensorFrame, SystemMetrics,
        ThermalMetrics,
    };

    fn frame() -> SensorFrame {
        SensorFrame {
            captured_at: Utc::now(),
            system: SystemMetrics {
                cpu_load_pct: 52.0,
                avg_clock_mhz: Some(2400.0),
                ram_used_mb: 9000,
                ram_total_mb: 16000,
                ram_pressure_pct: 68.0,
                source: DataSource::Live,
            },
            battery: BatteryMetrics {
                on_ac: Some(false),
                percent: Some(62.0),
                rate_watts: Some(-23.0),
                rate_pct_per_hour: Some(-18.0),
                time_remaining_minutes: Some(102),
                source: DataSource::Live,
            },
            thermal: ThermalMetrics {
                cpu_temp_c: Some(89.0),
                gpu_temp_c: Some(70.0),
                source: DataSource::Live,
                confidence: ConfidenceLevel::High,
            },
            processes: vec![ProcessRecord {
                pid: 4242,
                name: "Chrome GPU process".to_string(),
                cpu_pct: 29.0,
                memory_mb: 620,
                cpu_delta_pct: 18.0,
                started_at: Some(Utc::now()),
                command_line: None,
                source: DataSource::Live,
            }],
            capabilities: CapabilityDto::default(),
        }
    }

    fn features() -> DerivedFeatures {
        DerivedFeatures {
            cpu_load_avg_30s: 56.0,
            ram_pressure_avg_30s: 69.0,
            clock_avg_30s: Some(2500.0),
            clock_baseline_2m: Some(3200.0),
            clock_drop_ratio: Some(0.75),
            cpu_temp_latest: Some(89.0),
            gpu_temp_latest: Some(70.0),
            cpu_temp_rise_60s: Some(7.0),
            hot_temp_sustained: true,
            warm_temp_sustained: true,
            critical_temp_sustained: false,
            top_offender: None,
            top_ram_process: None,
            biggest_cpu_riser: None,
            newest_heavy: None,
            battery_rate_baseline_watts: Some(10.0),
            battery_rate_ratio: Some(2.3),
            battery_rate_ratio_60s: Some(1.9),
            battery_rate_ratio_90s: Some(2.3),
            battery_rate_avg_60s_watts: Some(19.0),
            battery_rate_avg_90s_watts: Some(23.0),
            battery_rate_pct_per_hour: Some(-18.0),
            battery_percent_delta_10m: Some(-6.0),
            thermal_confident: true,
            charger_recently_changed: false,
        }
    }

    #[test]
    fn classifies_thermal_constraint_when_hot_load_and_clock_drop_align() {
        let window = RollingWindow::new();
        let state = classify(&window, &frame(), &features());
        assert_eq!(state.system_state, SystemState::ThermallyConstrained);
    }

    #[test]
    fn classifies_abnormal_battery_drain_from_ratio_or_wattage() {
        let state = classify(&RollingWindow::new(), &frame(), &features());
        assert_eq!(state.battery_state, BatteryState::AbnormalDrain);
    }

    #[test]
    fn ignores_a_single_battery_wattage_spike_without_history() {
        let mut spiky = features();
        spiky.battery_rate_ratio = Some(2.4);
        spiky.battery_rate_ratio_60s = None;
        spiky.battery_rate_ratio_90s = None;
        spiky.battery_rate_avg_60s_watts = None;
        spiky.battery_rate_avg_90s_watts = None;

        let state = classify(&RollingWindow::new(), &frame(), &spiky);
        assert_eq!(state.battery_state, BatteryState::DrainingNormally);
    }
}
