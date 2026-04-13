pub mod classify;
pub mod events;
pub mod explain;
pub mod features;

use crate::events::{
    BatterySummaryDto, ConfidenceLevel, DataSource, MetricValueDto, OffendersDto, OverviewDto, ProcessSummaryDto,
    SensorFrame, StateSnapshot, TimelineEventDto,
};
use crate::sampling::window::{RollingWindow, WindowPoint};

pub struct DetectionOutput {
    pub overview: OverviewDto,
    pub offenders: OffendersDto,
    pub fresh_events: Vec<TimelineEventDto>,
    pub state: StateSnapshot,
}

#[derive(Default)]
pub struct Detector {
    previous_state: Option<StateSnapshot>,
    next_event_id: i64,
}

impl Detector {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn evaluate(&mut self, window: &mut RollingWindow, frame: SensorFrame) -> DetectionOutput {
        let derived = features::derive(window, &frame);
        let offenders = build_offenders(&derived);
        let state = classify::classify(window, &frame, &derived);
        let fresh_events = events::detect_events(
            window,
            &frame,
            &derived,
            self.previous_state.as_ref(),
            &state,
            &mut self.next_event_id,
        );

        for event in &fresh_events {
            window.push_event(event.clone());
        }

        let explanation = explain::explain(&state, &derived, &offenders, window);
        let timeline = window.all_events(3);

        let battery_rate = frame
            .battery
            .rate_watts
            .map(|rate| MetricValueDto::number(rate, "W", frame.battery.source, ConfidenceLevel::Medium))
            .or_else(|| {
                frame
                    .battery
                    .rate_pct_per_hour
                    .map(|rate| MetricValueDto::text(format!("{rate:.1}"), Some("%/hr"), DataSource::Estimated, ConfidenceLevel::Low))
            })
            .unwrap_or_else(|| MetricValueDto::unavailable(frame.battery.source));

        let overview = OverviewDto {
            captured_at: frame.captured_at,
            system_state: state.system_state,
            battery_state: state.battery_state,
            pressure_state: state.pressure_state,
            top_cause: explanation.headline.clone(),
            explanation_body: explanation.body,
            suggested_action: explanation.action,
            metrics: crate::events::OverviewMetricsDto {
                cpu_temp: frame
                    .thermal
                    .cpu_temp_c
                    .map(|value| MetricValueDto::number(value, "C", frame.thermal.source, frame.thermal.confidence))
                    .unwrap_or_else(|| MetricValueDto::unavailable(frame.thermal.source)),
                gpu_temp: frame
                    .thermal
                    .gpu_temp_c
                    .map(|value| MetricValueDto::number(value, "C", frame.thermal.source, frame.thermal.confidence))
                    .unwrap_or_else(|| MetricValueDto::unavailable(frame.thermal.source)),
                cpu_load: MetricValueDto::number(frame.system.cpu_load_pct, "%", frame.system.source, ConfidenceLevel::High),
                ram_pressure: MetricValueDto::number(frame.system.ram_pressure_pct, "%", frame.system.source, ConfidenceLevel::High),
                battery_percent: frame
                    .battery
                    .percent
                    .map(|value| MetricValueDto::number(value, "%", frame.battery.source, ConfidenceLevel::High))
                    .unwrap_or_else(|| MetricValueDto::unavailable(frame.battery.source)),
                battery_rate: battery_rate.clone(),
                avg_clock: frame
                    .system
                    .avg_clock_mhz
                    .map(|value| MetricValueDto::number(value, "MHz", frame.system.source, ConfidenceLevel::Medium))
                    .unwrap_or_else(|| MetricValueDto::unavailable(frame.system.source)),
            },
            recent_events: timeline,
            battery_summary: BatterySummaryDto {
                state: state.battery_state,
                level: frame
                    .battery
                    .percent
                    .map(|value| MetricValueDto::number(value, "%", frame.battery.source, ConfidenceLevel::High))
                    .unwrap_or_else(|| MetricValueDto::unavailable(frame.battery.source)),
                rate: battery_rate,
                time_remaining: frame
                    .battery
                    .time_remaining_minutes
                    .map(|value| MetricValueDto::text(format!("{value}"), Some("min"), frame.battery.source, ConfidenceLevel::Medium))
                    .unwrap_or_else(|| MetricValueDto::unavailable(frame.battery.source)),
            },
            top_offender: offenders.top_cpu.clone(),
            capabilities: frame.capabilities.clone(),
        };

        window.push_point(WindowPoint {
            ts: frame.captured_at,
            cpu_load_pct: frame.system.cpu_load_pct,
            ram_pressure_pct: frame.system.ram_pressure_pct,
            avg_clock_mhz: frame.system.avg_clock_mhz,
            cpu_temp_c: frame.thermal.cpu_temp_c,
            gpu_temp_c: frame.thermal.gpu_temp_c,
            battery_percent: frame.battery.percent,
            battery_rate_watts: frame.battery.rate_watts,
            battery_rate_pct_per_hour: frame.battery.rate_pct_per_hour,
            on_ac: frame.battery.on_ac,
            top_offender_cpu_pct: derived.top_offender.as_ref().map(|process| process.cpu_pct).unwrap_or_default(),
            top_offender_name: derived.top_offender.as_ref().map(|process| process.name.clone()),
            system_state: state.system_state,
            battery_state: state.battery_state,
            pressure_state: state.pressure_state,
        });

        self.previous_state = Some(state.clone());

        DetectionOutput {
            overview,
            offenders,
            fresh_events,
            state,
        }
    }
}

fn build_offenders(derived: &features::DerivedFeatures) -> OffendersDto {
    let top_cpu = derived.top_offender.as_ref().map(to_process_summary);
    let top_ram = derived.top_ram_process.as_ref().map(to_process_summary);
    let biggest_cpu_riser = derived.biggest_cpu_riser.as_ref().map(to_process_summary);
    let newest_heavy = derived.newest_heavy.as_ref().map(to_process_summary);

    let summary_sentence = if let Some(process) = derived
        .top_offender
        .as_ref()
        .filter(|process| process.cpu_pct >= 20.0 || process.cpu_delta_pct >= 15.0)
    {
        format!("{} is driving the current system pressure.", process.name)
    } else {
        "No unusual activity.".to_string()
    };

    OffendersDto {
        top_cpu,
        top_ram,
        biggest_cpu_riser,
        newest_heavy,
        summary_sentence,
    }
}

fn to_process_summary(process: &crate::events::ProcessRecord) -> ProcessSummaryDto {
    let intensity = if process.cpu_pct >= 30.0 {
        crate::events::EventSeverity::Critical
    } else if process.cpu_pct >= 15.0 {
        crate::events::EventSeverity::Elevated
    } else {
        crate::events::EventSeverity::Neutral
    };

    ProcessSummaryDto {
        pid: Some(process.pid),
        name: process.name.clone(),
        cpu_pct: MetricValueDto::number(process.cpu_pct, "%", process.source, ConfidenceLevel::High),
        memory_mb: MetricValueDto::number(process.memory_mb as f64, "MB", process.source, ConfidenceLevel::Medium),
        intensity,
    }
}
