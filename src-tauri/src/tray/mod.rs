use tauri::{
    AppHandle, Emitter, Manager, Theme, WebviewUrl, WebviewWindowBuilder,
    image::Image,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};

use crate::events::{EventSeverity, OverviewDto, SystemState};

const TRAY_ID: &str = "pulse-tray";

pub fn create(app: &AppHandle) -> Result<(), String> {
    let open_item = MenuItem::with_id(app, "open", "Open Pulse", true, None::<&str>)
        .map_err(|error| error.to_string())?;
    let quit_item = MenuItem::with_id(app, "quit", "Quit Pulse", true, None::<&str>)
        .map_err(|error| error.to_string())?;
    let menu = Menu::with_items(app, &[&open_item, &quit_item]).map_err(|error| error.to_string())?;

    TrayIconBuilder::with_id(TRAY_ID)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .icon(circle_icon(EventSeverity::Neutral))
        .tooltip("Pulse | Starting up")
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => {
                let _ = show_main_window(app);
            }
            "quit" => {
                let app = app.clone();
                let state = app.state::<crate::app_state::PulseAppState>().inner().clone();
                tauri::async_runtime::spawn(async move {
                    let _ = state.shutdown().await;
                    app.exit(0);
                });
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let _ = show_main_window(&tray.app_handle());
            }
        })
        .build(app)
        .map_err(|error| error.to_string())?;

    Ok(())
}

pub async fn update(app: &AppHandle, overview: &OverviewDto, paused: bool) -> Result<(), String> {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let severity = if paused {
            EventSeverity::Elevated
        } else {
            severity_from_state(overview.system_state)
        };
        tray.set_icon(Some(circle_icon(severity)))
            .map_err(|error| error.to_string())?;
        let tooltip = if paused {
            "Pulse | Paused | Monitoring suspended".to_string()
        } else {
            format!(
                "Pulse | {} | {}",
                human_state_label(overview.system_state),
                concise_cause(&overview.top_cause)
            )
        };
        tray.set_tooltip(Some(tooltip))
        .map_err(|error| error.to_string())?;
    }

    let _ = app.emit("pulse://availability", overview.capabilities.clone());
    Ok(())
}

pub fn show_main_window(app: &AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("main") {
        window.show().map_err(|error| error.to_string())?;
        let _ = window.unminimize();
        window.set_focus().map_err(|error| error.to_string())?;
        let _ = app.emit("pulse://show-overview", ());
    }
    Ok(())
}

pub fn open_details_window(app: &AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("details") {
        window.show().map_err(|error| error.to_string())?;
        let _ = window.unminimize();
        window.set_focus().map_err(|error| error.to_string())?;
        return Ok(());
    }

    let window = WebviewWindowBuilder::new(app, "details", WebviewUrl::App("index.html".into()))
        .title("Pulse Details")
        .inner_size(640.0, 680.0)
        .min_inner_size(640.0, 680.0)
        .max_inner_size(640.0, 680.0)
        .resizable(false)
        .maximizable(false)
        .minimizable(true)
        .fullscreen(false)
        .visible(true)
        .decorations(false)
        .shadow(false)
        .theme(Some(Theme::Dark))
        .build()
        .map_err(|error| error.to_string())?;

    window.show().map_err(|error| error.to_string())?;
    window.set_focus().map_err(|error| error.to_string())?;
    Ok(())
}

fn severity_from_state(state: SystemState) -> EventSeverity {
    match state {
        SystemState::Healthy => EventSeverity::Neutral,
        SystemState::Warm | SystemState::Hot => EventSeverity::Elevated,
        SystemState::ThermallyConstrained | SystemState::Critical => EventSeverity::Critical,
    }
}

fn human_state_label(state: SystemState) -> &'static str {
    match state {
        SystemState::Healthy => "Healthy",
        SystemState::Warm => "Warm",
        SystemState::Hot => "Hot",
        SystemState::ThermallyConstrained => "Constrained",
        SystemState::Critical => "Critical",
    }
}

fn concise_cause(cause: &str) -> String {
    let trimmed = cause.trim().trim_end_matches('.');
    if trimmed.len() > 42 {
        format!("{}...", &trimmed[..42])
    } else {
        trimmed.to_string()
    }
}

fn circle_icon(severity: EventSeverity) -> Image<'static> {
    let mut rgba = vec![0_u8; 16 * 16 * 4];
    let color = match severity {
        EventSeverity::Neutral => [0x22, 0xC5, 0x5E, 0xFF],
        EventSeverity::Elevated => [0xF5, 0x9E, 0x0B, 0xFF],
        EventSeverity::Critical => [0xEF, 0x44, 0x44, 0xFF],
    };

    for y in 0..16 {
        for x in 0..16 {
            let dx = x as i32 - 8;
            let dy = y as i32 - 8;
            let distance = dx * dx + dy * dy;
            if distance <= 36 {
                let index = ((y * 16 + x) * 4) as usize;
                rgba[index..index + 4].copy_from_slice(&color);
            }
        }
    }

    Image::new_owned(rgba, 16, 16)
}
