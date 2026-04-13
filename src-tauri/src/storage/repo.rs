use std::path::PathBuf;
use std::sync::Mutex;

use chrono::{DateTime, Utc};
use rusqlite::{params, Connection, OptionalExtension};

use crate::events::{MetricValue, OffendersDto, SensorFrame, SettingsDto, StateSnapshot, TimelineEventDto};
use crate::storage::db::open_database;

pub struct PersistedBatch {
    pub frame: SensorFrame,
    pub state: StateSnapshot,
    pub offenders: OffendersDto,
    pub events: Vec<TimelineEventDto>,
}

pub struct StorageRepo {
    connection: Mutex<Connection>,
}

impl StorageRepo {
    pub fn new(path: PathBuf) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| format!("create database dir: {error}"))?;
        }
        let connection = open_database(&path)?;
        Ok(Self {
            connection: Mutex::new(connection),
        })
    }

    pub fn load_settings(&self) -> Result<SettingsDto, String> {
        let connection = self.connection.lock().map_err(|_| "settings lock poisoned".to_string())?;
        let mut statement = connection
            .prepare("SELECT value_json FROM settings WHERE key = 'app_settings'")
            .map_err(|error| format!("prepare load settings: {error}"))?;
        let maybe_json = statement
            .query_row([], |row| row.get::<_, String>(0))
            .optional()
            .map_err(|error| format!("query load settings: {error}"))?;
        Ok(maybe_json
            .and_then(|json| serde_json::from_str::<SettingsDto>(&json).ok())
            .unwrap_or_default())
    }

    pub fn save_settings(&self, settings: &SettingsDto) -> Result<(), String> {
        let json = serde_json::to_string(settings).map_err(|error| format!("encode settings: {error}"))?;
        let connection = self.connection.lock().map_err(|_| "settings lock poisoned".to_string())?;
        connection
            .execute(
                "INSERT INTO settings(key, value_json) VALUES('app_settings', ?1)
                 ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json",
                params![json],
            )
            .map_err(|error| format!("save settings: {error}"))?;
        Ok(())
    }

    pub fn persist_batch(&self, batch: PersistedBatch) -> Result<(), String> {
        let mut connection = self.connection.lock().map_err(|_| "db lock poisoned".to_string())?;
        let transaction = connection.transaction().map_err(|error| format!("begin tx: {error}"))?;

        transaction
            .execute(
                "INSERT INTO system_samples (
                    ts, cpu_load_pct, cpu_temp_c, gpu_temp_c, avg_clock_mhz, ram_used_mb, ram_total_mb, ram_pressure_pct,
                    battery_pct, battery_rate_w, battery_rate_pct_hr, on_ac, system_state, battery_state, pressure_state, thermal_confidence
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
                params![
                    batch.frame.captured_at.to_rfc3339(),
                    batch.frame.system.cpu_load_pct,
                    batch.frame.thermal.cpu_temp_c,
                    batch.frame.thermal.gpu_temp_c,
                    batch.frame.system.avg_clock_mhz,
                    batch.frame.system.ram_used_mb as i64,
                    batch.frame.system.ram_total_mb as i64,
                    batch.frame.system.ram_pressure_pct,
                    batch.frame.battery.percent,
                    batch.frame.battery.rate_watts,
                    batch.frame.battery.rate_pct_per_hour,
                    batch.frame.battery.on_ac.map(|value| if value { 1 } else { 0 }),
                    format!("{:?}", batch.state.system_state),
                    format!("{:?}", batch.state.battery_state),
                    format!("{:?}", batch.state.pressure_state),
                    format!("{:?}", batch.frame.thermal.confidence),
                ],
            )
            .map_err(|error| format!("insert system sample: {error}"))?;

        let offender_rows = vec![
            ("top_cpu", batch.offenders.top_cpu),
            ("top_ram", batch.offenders.top_ram),
            ("cpu_riser", batch.offenders.biggest_cpu_riser),
            ("new_heavy", batch.offenders.newest_heavy),
        ];

        for (role, process) in offender_rows {
            if let Some(process) = process {
                let cpu_pct = match process.cpu_pct.value {
                    Some(MetricValue::Number(value)) => value,
                    _ => 0.0,
                };
                let memory_mb = match process.memory_mb.value {
                    Some(MetricValue::Number(value)) => value as i64,
                    _ => 0,
                };

                transaction
                    .execute(
                        "INSERT INTO process_samples(ts, pid, name, cpu_pct, memory_mb, role) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                        params![
                            batch.frame.captured_at.to_rfc3339(),
                            process.pid.map(|value| value as i64),
                            process.name,
                            cpu_pct,
                            memory_mb,
                            role,
                        ],
                    )
                    .map_err(|error| format!("insert process sample: {error}"))?;
            }
        }

        for event in batch.events {
            transaction
                .execute(
                    "INSERT OR REPLACE INTO events(id, ts, kind, severity, text, process_name, pid) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![
                        event.id,
                        event.ts.to_rfc3339(),
                        format!("{:?}", event.kind),
                        format!("{:?}", event.severity),
                        event.text,
                        event.process_name,
                        event.pid.map(|value| value as i64),
                    ],
                )
                .map_err(|error| format!("insert event: {error}"))?;
        }

        transaction
            .execute(
                "DELETE FROM system_samples WHERE ts < ?1",
                params![(Utc::now() - chrono::Duration::hours(48)).to_rfc3339()],
            )
            .map_err(|error| format!("prune system samples: {error}"))?;
        transaction
            .execute(
                "DELETE FROM process_samples WHERE ts < ?1",
                params![(Utc::now() - chrono::Duration::hours(24)).to_rfc3339()],
            )
            .map_err(|error| format!("prune process samples: {error}"))?;
        transaction
            .execute(
                "DELETE FROM events WHERE ts < ?1",
                params![(Utc::now() - chrono::Duration::days(14)).to_rfc3339()],
            )
            .map_err(|error| format!("prune events: {error}"))?;

        transaction.commit().map_err(|error| format!("commit tx: {error}"))?;
        Ok(())
    }

    pub fn load_timeline(&self, since: DateTime<Utc>) -> Result<Vec<TimelineEventDto>, String> {
        let connection = self.connection.lock().map_err(|_| "db lock poisoned".to_string())?;
        let mut statement = connection
            .prepare(
                "SELECT id, ts, kind, severity, text, process_name, pid
                 FROM events
                 WHERE ts >= ?1
                 ORDER BY ts DESC",
            )
            .map_err(|error| format!("prepare timeline: {error}"))?;

        let rows = statement
            .query_map(params![since.to_rfc3339()], |row| {
                let ts: String = row.get(1)?;
                let kind: String = row.get(2)?;
                let severity: String = row.get(3)?;
                let pid: Option<i64> = row.get(6)?;
                Ok(TimelineEventDto {
                    id: row.get(0)?,
                    ts: DateTime::parse_from_rfc3339(&ts)
                        .map(|value| value.with_timezone(&Utc))
                        .unwrap_or_else(|_| Utc::now()),
                    kind: parse_event_kind(&kind),
                    severity: parse_event_severity(&severity),
                    text: row.get(4)?,
                    process_name: row.get(5)?,
                    pid: pid.map(|value| value as u32),
                })
            })
            .map_err(|error| format!("query timeline: {error}"))?;

        let mut events = Vec::new();
        for row in rows {
            events.push(row.map_err(|error| format!("timeline row: {error}"))?);
        }
        Ok(events)
    }
}

fn parse_event_kind(value: &str) -> crate::events::EventKind {
    match value {
        "ChargerConnected" => crate::events::EventKind::ChargerConnected,
        "ChargerDisconnected" => crate::events::EventKind::ChargerDisconnected,
        "TempRisingFast" => crate::events::EventKind::TempRisingFast,
        "BatteryDrainSpike" => crate::events::EventKind::BatteryDrainSpike,
        "LoadSpike" => crate::events::EventKind::LoadSpike,
        "NewHeavyProcess" => crate::events::EventKind::NewHeavyProcess,
        "ClockDropUnderHeat" => crate::events::EventKind::ClockDropUnderHeat,
        "ThermalConstraintLikelyStart" => crate::events::EventKind::ThermalConstraintLikelyStart,
        "ThermalConstraintLikelyEnd" => crate::events::EventKind::ThermalConstraintLikelyEnd,
        _ => crate::events::EventKind::LoadSpike,
    }
}

fn parse_event_severity(value: &str) -> crate::events::EventSeverity {
    match value {
        "Neutral" => crate::events::EventSeverity::Neutral,
        "Elevated" => crate::events::EventSeverity::Elevated,
        "Critical" => crate::events::EventSeverity::Critical,
        _ => crate::events::EventSeverity::Neutral,
    }
}
