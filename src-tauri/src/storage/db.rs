use std::path::Path;

use rusqlite::Connection;

pub fn open_database(path: &Path) -> Result<Connection, String> {
    let connection = Connection::open(path).map_err(|error| format!("open database: {error}"))?;
    connection
        .execute_batch(
            r#"
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;
            PRAGMA temp_store = MEMORY;

            CREATE TABLE IF NOT EXISTS system_samples (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                ts TEXT NOT NULL,
                cpu_load_pct REAL NOT NULL,
                cpu_temp_c REAL,
                gpu_temp_c REAL,
                avg_clock_mhz REAL,
                ram_used_mb INTEGER NOT NULL,
                ram_total_mb INTEGER NOT NULL,
                ram_pressure_pct REAL NOT NULL,
                battery_pct REAL,
                battery_rate_w REAL,
                battery_rate_pct_hr REAL,
                on_ac INTEGER,
                system_state TEXT NOT NULL,
                battery_state TEXT NOT NULL,
                pressure_state TEXT NOT NULL,
                thermal_confidence TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS process_samples (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                ts TEXT NOT NULL,
                pid INTEGER,
                name TEXT NOT NULL,
                cpu_pct REAL NOT NULL,
                memory_mb INTEGER NOT NULL,
                role TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS events (
                id INTEGER PRIMARY KEY,
                ts TEXT NOT NULL,
                kind TEXT NOT NULL,
                severity TEXT NOT NULL,
                text TEXT NOT NULL,
                process_name TEXT,
                pid INTEGER
            );

            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value_json TEXT NOT NULL
            );
            "#,
        )
        .map_err(|error| format!("migrate database: {error}"))?;

    Ok(connection)
}
