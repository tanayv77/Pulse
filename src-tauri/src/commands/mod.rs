#[tauri::command]
pub async fn bootstrap_state(state: tauri::State<'_, crate::app_state::PulseAppState>) -> Result<crate::events::BootstrapDto, String> {
    Ok(state.bootstrap().await)
}

#[tauri::command]
pub async fn get_overview(state: tauri::State<'_, crate::app_state::PulseAppState>) -> Result<crate::events::OverviewDto, String> {
    Ok(state.overview().await)
}

#[tauri::command]
pub async fn get_timeline(
    minutes: u32,
    state: tauri::State<'_, crate::app_state::PulseAppState>,
) -> Result<Vec<crate::events::TimelineEventDto>, String> {
    state.timeline(minutes).await
}

#[tauri::command]
pub async fn get_offenders(state: tauri::State<'_, crate::app_state::PulseAppState>) -> Result<crate::events::OffendersDto, String> {
    Ok(state.offenders().await)
}

#[tauri::command]
pub async fn get_settings(state: tauri::State<'_, crate::app_state::PulseAppState>) -> Result<crate::events::SettingsDto, String> {
    Ok(state.settings().await)
}

#[tauri::command]
pub async fn set_launch_on_login(
    enabled: bool,
    state: tauri::State<'_, crate::app_state::PulseAppState>,
) -> Result<crate::events::SettingsDto, String> {
    state.update_launch_on_login(enabled).await
}

#[tauri::command]
pub async fn set_data_mode(
    mode: crate::events::DataMode,
    state: tauri::State<'_, crate::app_state::PulseAppState>,
) -> Result<crate::events::SettingsDto, String> {
    state.set_data_mode(mode).await
}

#[tauri::command]
pub async fn show_main_window(app: tauri::AppHandle) -> Result<(), String> {
    crate::tray::show_main_window(&app)
}

#[tauri::command]
pub async fn open_details_window(app: tauri::AppHandle) -> Result<(), String> {
    crate::tray::open_details_window(&app)
}

#[tauri::command]
pub async fn set_monitoring_paused(
    paused: bool,
    app: tauri::AppHandle,
    state: tauri::State<'_, crate::app_state::PulseAppState>,
) -> Result<crate::events::BootstrapDto, String> {
    state.set_monitoring_paused(paused).await?;

    if !paused {
        let _ = state.sample_once().await;
    }

    crate::sampling::engine::emit_snapshot(&app, state.inner()).await;
    Ok(state.bootstrap().await)
}

#[tauri::command]
pub async fn quit_app(app: tauri::AppHandle, state: tauri::State<'_, crate::app_state::PulseAppState>) -> Result<(), String> {
    state.shutdown().await?;
    app.exit(0);
    Ok(())
}
