mod app_state;
mod commands;
mod detection;
mod events;
mod sampling;
mod sensors;
mod storage;
mod tray;

use std::env;

use tauri::{LogicalPosition, Manager, WindowEvent};
use tauri_plugin_autostart::MacosLauncher;

const WIDGET_WIDTH: f64 = 260.0;
const WIDGET_HEIGHT: f64 = 72.0;
const WIDGET_MARGIN: f64 = 16.0;

fn main() {
    let launch_hidden = env::args().any(|arg| arg == "--background");

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            let _ = tray::show_main_window(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec!["--background"]),
        ))
        .setup(move |app| {
            if let Some(window) = app.get_webview_window("main") {
                anchor_widget_window(app, &window)?;
            }
            let state = tauri::async_runtime::block_on(app_state::PulseAppState::initialize(
                &app.handle(),
                launch_hidden,
            ))?;
            app.manage(state);
            tray::create(&app.handle())?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::bootstrap_state,
            commands::get_overview,
            commands::get_timeline,
            commands::get_offenders,
            commands::get_settings,
            commands::set_launch_on_login,
            commands::set_data_mode,
            commands::show_main_window,
            commands::open_details_window,
            commands::set_monitoring_paused,
            commands::quit_app
        ])
        .run(tauri::generate_context!())
        .expect("error while running Pulse");
}

fn anchor_widget_window(app: &tauri::App, window: &tauri::WebviewWindow) -> Result<(), String> {
    let monitor = app
        .primary_monitor()
        .map_err(|error| format!("resolve primary monitor: {error}"))?;

    if let Some(monitor) = monitor {
        let work_area = monitor.work_area();
        let scale = monitor.scale_factor();
        let x = work_area.position.x as f64 / scale + work_area.size.width as f64 / scale - WIDGET_WIDTH - WIDGET_MARGIN;
        let y = work_area.position.y as f64 / scale + work_area.size.height as f64 / scale - WIDGET_HEIGHT - WIDGET_MARGIN;

        window
            .set_position(LogicalPosition::new(x, y))
            .map_err(|error| format!("anchor widget window: {error}"))?;
    }

    Ok(())
}
