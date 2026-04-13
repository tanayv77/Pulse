use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter};

use crate::events::{PressureState, SystemState};

pub fn spawn(app: AppHandle, state: crate::app_state::PulseAppState, launch_hidden: bool) {
    tauri::async_runtime::spawn(async move {
        if state.sample_once().await.is_ok() {
            emit_snapshot(&app, &state).await;
            if !launch_hidden {
                let _ = crate::tray::show_main_window(&app);
            }
        }

        let mut next_system = Instant::now() + Duration::from_secs(4);
        let mut next_battery = Instant::now() + Duration::from_secs(10);
        let mut next_process = Instant::now() + Duration::from_secs(10);
        let mut next_flush = Instant::now() + Duration::from_secs(10);
        let mut ticker = tokio::time::interval(Duration::from_secs(1));

        loop {
            ticker.tick().await;
            if state.should_shutdown() {
                let _ = state.flush_pending().await;
                break;
            }

            if state.is_monitoring_paused() {
                continue;
            }

            let overview = state.overview().await;
            let accelerated = matches!(
                overview.system_state,
                SystemState::Warm | SystemState::Hot | SystemState::ThermallyConstrained | SystemState::Critical
            ) || overview.pressure_state == PressureState::High;

            let now = Instant::now();
            let system_due = now >= next_system;
            let battery_due = now >= next_battery;
            let process_due = now >= next_process;

            if system_due || battery_due || process_due {
                if state.sample_due(system_due, battery_due, process_due).await.is_ok() {
                    emit_snapshot(&app, &state).await;
                }

                next_system = now + if accelerated { Duration::from_secs(2) } else { Duration::from_secs(4) };
                next_battery = now + Duration::from_secs(10);
                next_process = now + if accelerated { Duration::from_secs(5) } else { Duration::from_secs(10) };
            }

            if now >= next_flush {
                let _ = state.flush_pending().await;
                next_flush = now + Duration::from_secs(10);
            }
        }
    });
}

pub async fn emit_snapshot(app: &AppHandle, state: &crate::app_state::PulseAppState) {
    let bootstrap = state.bootstrap().await;
    let _ = crate::tray::update(app, &bootstrap.overview, bootstrap.monitoring_paused).await;
    let _ = app.emit("pulse://snapshot", &bootstrap);
    if let Some(event) = bootstrap.timeline.first() {
        let _ = app.emit("pulse://timeline-append", event);
    }
    let _ = app.emit("pulse://availability", &bootstrap.overview.capabilities);
}
