use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

use chrono::{Duration as ChronoDuration, Utc};
use tauri::Manager;
use tokio::sync::{Mutex, RwLock};

use crate::detection::{DetectionOutput, Detector};
use crate::events::{BootstrapDto, DataMode, OffendersDto, OverviewDto, SensorFrame, SettingsDto, TimelineEventDto};
use crate::sampling::window::RollingWindow;
use crate::sensors::SensorHub;
use crate::storage::repo::{PersistedBatch, StorageRepo};

#[derive(Clone)]
pub struct PulseAppState {
    inner: Arc<PulseStateInner>,
}

struct PulseStateInner {
    storage: StorageRepo,
    settings: RwLock<SettingsDto>,
    latest_overview: RwLock<OverviewDto>,
    latest_offenders: RwLock<OffendersDto>,
    latest_timeline: RwLock<Vec<TimelineEventDto>>,
    latest_frame: RwLock<Option<SensorFrame>>,
    sensor_hub: Mutex<SensorHub>,
    detector: Mutex<Detector>,
    window: Mutex<RollingWindow>,
    pending_writes: Mutex<Vec<PersistedBatch>>,
    monitoring_paused: AtomicBool,
    shutdown: AtomicBool,
}

impl PulseAppState {
    pub async fn initialize(app: &tauri::AppHandle, launch_hidden: bool) -> Result<Self, String> {
        let db_path = database_path(app);
        let storage = StorageRepo::new(db_path)?;
        let settings = storage.load_settings()?;
        let restored_timeline = storage.load_timeline(Utc::now() - ChronoDuration::minutes(10))?;
        let mut restored_overview = OverviewDto::default();
        restored_overview.recent_events = restored_timeline.iter().take(3).cloned().collect();
        let state = Self {
            inner: Arc::new(PulseStateInner {
                storage,
                settings: RwLock::new(settings.clone()),
                latest_overview: RwLock::new(restored_overview),
                latest_offenders: RwLock::new(OffendersDto::default()),
                latest_timeline: RwLock::new(restored_timeline),
                latest_frame: RwLock::new(None),
                sensor_hub: Mutex::new(SensorHub::new(settings.data_mode)),
                detector: Mutex::new(Detector::new()),
                window: Mutex::new(RollingWindow::new()),
                pending_writes: Mutex::new(Vec::new()),
                monitoring_paused: AtomicBool::new(false),
                shutdown: AtomicBool::new(false),
            }),
        };

        crate::sampling::engine::spawn(app.clone(), state.clone(), launch_hidden);
        Ok(state)
    }

    pub async fn bootstrap(&self) -> BootstrapDto {
        BootstrapDto {
            overview: self.inner.latest_overview.read().await.clone(),
            timeline: self.inner.latest_timeline.read().await.clone(),
            offenders: self.inner.latest_offenders.read().await.clone(),
            settings: self.inner.settings.read().await.clone(),
            monitoring_paused: self.is_monitoring_paused(),
        }
    }

    pub async fn overview(&self) -> OverviewDto {
        self.inner.latest_overview.read().await.clone()
    }

    pub async fn offenders(&self) -> OffendersDto {
        self.inner.latest_offenders.read().await.clone()
    }

    pub async fn settings(&self) -> SettingsDto {
        self.inner.settings.read().await.clone()
    }

    pub async fn timeline(&self, minutes: u32) -> Result<Vec<TimelineEventDto>, String> {
        let since = Utc::now() - ChronoDuration::minutes(minutes as i64);
        self.inner.storage.load_timeline(since)
    }

    pub async fn apply_detection(&self, frame: SensorFrame, output: DetectionOutput) -> Result<(), String> {
        {
            let mut latest_frame = self.inner.latest_frame.write().await;
            *latest_frame = Some(frame.clone());
        }
        {
            let mut overview = self.inner.latest_overview.write().await;
            *overview = output.overview.clone();
        }
        {
            let mut offenders = self.inner.latest_offenders.write().await;
            *offenders = output.offenders.clone();
        }
        {
            let mut timeline = self.inner.latest_timeline.write().await;
            for event in &output.fresh_events {
                timeline.insert(0, event.clone());
            }
            timeline.truncate(120);
        }
        {
            let mut pending = self.inner.pending_writes.lock().await;
            pending.push(PersistedBatch {
                frame,
                state: output.state,
                offenders: output.offenders,
                events: output.fresh_events,
            });
        }

        Ok(())
    }

    pub async fn flush_pending(&self) -> Result<(), String> {
        let batches = {
            let mut pending = self.inner.pending_writes.lock().await;
            std::mem::take(&mut *pending)
        };

        for batch in batches {
            self.inner.storage.persist_batch(batch)?;
        }

        Ok(())
    }

    pub async fn sample_once(&self) -> Result<(), String> {
        let previous = self.inner.latest_frame.read().await.clone();
        let mut sensor_hub = self.inner.sensor_hub.lock().await;
        let frame = sensor_hub.capture(true, true, true, previous.as_ref());
        drop(sensor_hub);

        let output = {
            let mut detector = self.inner.detector.lock().await;
            let mut window = self.inner.window.lock().await;
            detector.evaluate(&mut window, frame.clone())
        };

        self.apply_detection(frame, output).await
    }

    pub async fn sample_due(&self, system_due: bool, battery_due: bool, process_due: bool) -> Result<(), String> {
        if !(system_due || battery_due || process_due) {
            return Ok(());
        }

        let previous = self.inner.latest_frame.read().await.clone();
        let mut sensor_hub = self.inner.sensor_hub.lock().await;
        let frame = sensor_hub.capture(system_due, battery_due, process_due, previous.as_ref());
        drop(sensor_hub);

        let output = {
            let mut detector = self.inner.detector.lock().await;
            let mut window = self.inner.window.lock().await;
            detector.evaluate(&mut window, frame.clone())
        };

        self.apply_detection(frame, output).await
    }

    pub async fn update_launch_on_login(&self, enabled: bool) -> Result<SettingsDto, String> {
        let updated = {
            let mut settings = self.inner.settings.write().await;
            settings.launch_on_login = enabled;
            self.inner.storage.save_settings(&settings)?;
            settings.clone()
        };
        Ok(updated)
    }

    pub async fn set_data_mode(&self, mode: DataMode) -> Result<SettingsDto, String> {
        {
            let mut hub = self.inner.sensor_hub.lock().await;
            hub.set_mode(mode);
        }
        let updated = {
            let mut settings = self.inner.settings.write().await;
            settings.data_mode = mode;
            self.inner.storage.save_settings(&settings)?;
            settings.clone()
        };
        Ok(updated)
    }

    pub fn is_monitoring_paused(&self) -> bool {
        self.inner.monitoring_paused.load(Ordering::Relaxed)
    }

    pub async fn set_monitoring_paused(&self, paused: bool) -> Result<(), String> {
        self.inner.monitoring_paused.store(paused, Ordering::Relaxed);
        if paused {
            self.flush_pending().await?;
        }
        Ok(())
    }

    pub fn should_shutdown(&self) -> bool {
        self.inner.shutdown.load(Ordering::Relaxed)
    }

    pub async fn shutdown(&self) -> Result<(), String> {
        self.inner.shutdown.store(true, Ordering::Relaxed);
        self.flush_pending().await
    }
}

fn database_path(app: &tauri::AppHandle) -> PathBuf {
    app.path()
        .app_local_data_dir()
        .ok()
        .or_else(|| std::env::current_dir().ok().map(|dir| dir.join(".pulse")))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("pulse.sqlite3")
}
