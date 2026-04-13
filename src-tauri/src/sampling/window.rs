use std::collections::VecDeque;
use std::time::Duration;

use chrono::{DateTime, Utc};

use crate::events::{BatteryState, EventKind, PressureState, SystemState, TimelineEventDto};

// The rolling window keeps a few extra fields so later heuristics can be added
// without changing storage or sampling contracts.
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct WindowPoint {
    pub ts: DateTime<Utc>,
    pub cpu_load_pct: f64,
    pub ram_pressure_pct: f64,
    pub avg_clock_mhz: Option<f64>,
    pub cpu_temp_c: Option<f64>,
    pub gpu_temp_c: Option<f64>,
    pub battery_percent: Option<f64>,
    pub battery_rate_watts: Option<f64>,
    pub battery_rate_pct_per_hour: Option<f64>,
    pub on_ac: Option<bool>,
    pub top_offender_cpu_pct: f64,
    pub top_offender_name: Option<String>,
    pub system_state: SystemState,
    pub battery_state: BatteryState,
    pub pressure_state: PressureState,
}

#[derive(Debug, Default)]
pub struct RollingWindow {
    points: VecDeque<WindowPoint>,
    events: VecDeque<TimelineEventDto>,
}

impl RollingWindow {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push_point(&mut self, point: WindowPoint) {
        self.points.push_back(point);
        self.prune();
    }

    pub fn push_event(&mut self, event: TimelineEventDto) {
        self.events.push_back(event);
        self.prune();
    }

    pub fn latest(&self) -> Option<&WindowPoint> {
        self.points.back()
    }

    pub fn recent_points(&self, within: Duration) -> Vec<&WindowPoint> {
        let cutoff = Utc::now() - chrono::Duration::from_std(within).unwrap_or_else(|_| chrono::Duration::minutes(10));
        self.points
            .iter()
            .rev()
            .take_while(|point| point.ts >= cutoff)
            .collect()
    }

    pub fn average<F>(&self, within: Duration, selector: F) -> Option<f64>
    where
        F: Fn(&WindowPoint) -> Option<f64>,
    {
        let mut sum = 0.0;
        let mut count = 0_u32;
        for point in self.recent_points(within) {
            if let Some(value) = selector(point) {
                sum += value;
                count += 1;
            }
        }

        if count == 0 {
            None
        } else {
            Some(sum / count as f64)
        }
    }

    pub fn delta<F>(&self, within: Duration, selector: F) -> Option<f64>
    where
        F: Fn(&WindowPoint) -> Option<f64>,
    {
        let points = self.recent_points(within);
        let newest = points.first().and_then(|point| selector(point))?;
        let oldest = points.last().and_then(|point| selector(point))?;
        Some(newest - oldest)
    }

    #[allow(dead_code)]
    pub fn sustained_for<F>(&self, within: Duration, predicate: F) -> bool
    where
        F: Fn(&WindowPoint) -> bool,
    {
        let points = self.recent_points(within);
        if points.is_empty() {
            return false;
        }

        let oldest = points.last().map(|point| point.ts);
        let newest = points.first().map(|point| point.ts);
        let covered = oldest
            .zip(newest)
            .map(|(oldest, newest)| newest - oldest)
            .and_then(|span| span.to_std().ok())
            .unwrap_or_default();

        covered >= within.saturating_sub(Duration::from_secs(2)) && points.iter().all(|point| predicate(point))
    }

    pub fn state_duration(&self, state: SystemState) -> Duration {
        let mut start = None;
        for point in self.points.iter().rev() {
            if point.system_state != state {
                break;
            }
            start = Some(point.ts);
        }

        start
            .map(|started| (Utc::now() - started).to_std().unwrap_or_default())
            .unwrap_or_default()
    }

    pub fn recent_events(&self, within: Duration) -> Vec<TimelineEventDto> {
        let cutoff = Utc::now() - chrono::Duration::from_std(within).unwrap_or_else(|_| chrono::Duration::minutes(10));
        self.events
            .iter()
            .rev()
            .filter(|event| event.ts >= cutoff)
            .cloned()
            .collect()
    }

    pub fn has_recent_event(&self, kind: EventKind, within: Duration) -> bool {
        self.recent_events(within).iter().any(|event| event.kind == kind)
    }

    pub fn all_events(&self, limit: usize) -> Vec<TimelineEventDto> {
        self.events.iter().rev().take(limit).cloned().collect()
    }

    fn prune(&mut self) {
        let points_cutoff = Utc::now() - chrono::Duration::minutes(12);
        while self.points.front().map(|point| point.ts < points_cutoff).unwrap_or(false) {
            self.points.pop_front();
        }

        let events_cutoff = Utc::now() - chrono::Duration::days(14);
        while self.events.front().map(|event| event.ts < events_cutoff).unwrap_or(false) {
            self.events.pop_front();
        }
    }
}
