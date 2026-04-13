use crate::detection::features::DerivedFeatures;
use crate::events::{BatteryState, Explanation, OffendersDto, SystemState};
use crate::sampling::window::RollingWindow;

pub fn explain(
    state: &crate::events::StateSnapshot,
    features: &DerivedFeatures,
    offenders: &OffendersDto,
    window: &RollingWindow,
) -> Explanation {
    if state.system_state == SystemState::Healthy
        && state.battery_state == BatteryState::DrainingNormally
        && offenders.top_cpu.is_none()
    {
        return Explanation {
            headline: "System is running normally.".to_string(),
            body: "No significant pressure or battery anomalies were detected in the last 10 minutes.".to_string(),
            action: "No action needed right now.".to_string(),
        };
    }

    if matches!(state.system_state, SystemState::Warm | SystemState::Hot)
        && features.charger_recently_changed
        && state.battery_state == BatteryState::Charging
    {
        return Explanation {
            headline: format!("System is {}.", state_label(state.system_state)),
            body: "Heat rose shortly after charging began, which often points to charger-linked background work.".to_string(),
            action: "Let the system settle or unplug charging if you do not need it right now.".to_string(),
        };
    }

    if let Some(process) = features
        .biggest_cpu_riser
        .as_ref()
        .filter(|process| process.cpu_delta_pct >= 15.0 || process.cpu_pct >= 20.0)
    {
        return Explanation {
            headline: "Background load increased.".to_string(),
            body: format!("{} rose quickly and now lines up with the current pressure.", process.name),
            action: format!("Consider closing or pausing {}.", process.name),
        };
    }

    if state.system_state == SystemState::ThermallyConstrained {
        return Explanation {
            headline: "Performance may be reduced.".to_string(),
            body: if features.thermal_confident {
                "CPU stayed hot while average clock speed fell, which points to thermal pressure.".to_string()
            } else {
                "Thermal data is limited on this system, but clock speed fell under sustained load.".to_string()
            },
            action: "Reduce heavy background work and improve airflow for a few minutes.".to_string(),
        };
    }

    if state.battery_state == BatteryState::AbnormalDrain {
        return Explanation {
            headline: "Battery drain is above your recent baseline.".to_string(),
            body: "Discharge rose faster than the last 10 minutes of normal activity.".to_string(),
            action: "Check recent background apps or lower display and browser load.".to_string(),
        };
    }

    if !features.thermal_confident && state.system_state == SystemState::Warm {
        return Explanation {
            headline: "System pressure is elevated.".to_string(),
            body: "Thermal data unavailable on this system. Pulse is using load, memory pressure, and process changes instead.".to_string(),
            action: "Close the current top offender if the system still feels warm or loud.".to_string(),
        };
    }

    let recent_event = window.recent_events(std::time::Duration::from_secs(600)).first().cloned();
    if let Some(event) = recent_event {
        return Explanation {
            headline: event.text,
            body: "Pulse saw this change recently and it still aligns with the current state.".to_string(),
            action: "Watch the timeline for another minute before taking a bigger step.".to_string(),
        };
    }

    Explanation {
        headline: format!("System is {}.", state_label(state.system_state)),
        body: offenders.summary_sentence.clone(),
        action: "Close the top offender or give the system a short cool-down window.".to_string(),
    }
}

fn state_label(state: SystemState) -> &'static str {
    match state {
        SystemState::Healthy => "healthy",
        SystemState::Warm => "warm",
        SystemState::Hot => "hot",
        SystemState::ThermallyConstrained => "thermally constrained",
        SystemState::Critical => "critical",
    }
}
