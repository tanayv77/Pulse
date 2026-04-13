use std::collections::HashMap;

use chrono::{Duration as ChronoDuration, Utc};
use sysinfo::{ProcessesToUpdate, System};

use crate::events::{
    BatteryMetrics, CapabilityDto, ConfidenceLevel, DataMode, DataSource, ProcessRecord, SensorFrame, SystemMetrics,
    ThermalMetrics,
};

pub trait SystemProvider {
    fn sample_system(&mut self) -> SystemMetrics;
}

pub trait BatteryProvider {
    fn sample_battery(&mut self) -> BatteryMetrics;
}

pub trait ProcessProvider {
    fn sample_processes(&mut self) -> Vec<ProcessRecord>;
}

pub trait ThermalProvider {
    fn sample_thermal(&mut self) -> ThermalMetrics;
}

#[derive(Debug, Clone)]
struct ProcessBaseline {
    cpu_pct: f64,
}

pub struct SensorHub {
    mode: DataMode,
    live: LiveSensors,
    mock: MockSensors,
}

impl SensorHub {
    pub fn new(mode: DataMode) -> Self {
        Self {
            mode,
            live: LiveSensors::new(),
            mock: MockSensors::new(),
        }
    }

    pub fn set_mode(&mut self, mode: DataMode) {
        self.mode = mode;
    }

    pub fn capabilities(&self) -> CapabilityDto {
        match self.mode {
            DataMode::Live => self.live.capabilities(),
            DataMode::Mock => self.mock.capabilities(),
            DataMode::HybridDev => {
                let live = self.live.capabilities();
                let mock = self.mock.capabilities();
                CapabilityDto {
                    cpu_temp: live.cpu_temp || mock.cpu_temp,
                    gpu_temp: live.gpu_temp || mock.gpu_temp,
                    avg_clock: live.avg_clock || mock.avg_clock,
                    battery_rate: live.battery_rate || mock.battery_rate,
                    battery_time_remaining: live.battery_time_remaining || mock.battery_time_remaining,
                    process_command_line: live.process_command_line || mock.process_command_line,
                }
            }
        }
    }

    pub fn capture(
        &mut self,
        system_due: bool,
        battery_due: bool,
        process_due: bool,
        previous: Option<&SensorFrame>,
    ) -> SensorFrame {
        let captured_at = Utc::now();
        let capabilities = self.capabilities();

        let live_system = if system_due { Some(self.live.sample_system()) } else { previous.map(|frame| frame.system.clone()) };
        let live_thermal = if system_due { Some(self.live.sample_thermal()) } else { previous.map(|frame| frame.thermal.clone()) };
        let live_battery = if battery_due { Some(self.live.sample_battery()) } else { previous.map(|frame| frame.battery.clone()) };
        let live_processes = if process_due {
            Some(self.live.sample_processes())
        } else {
            previous.map(|frame| frame.processes.clone())
        };

        let mock_system = if system_due { Some(self.mock.sample_system()) } else { previous.map(|frame| frame.system.clone()) };
        let mock_thermal = if system_due { Some(self.mock.sample_thermal()) } else { previous.map(|frame| frame.thermal.clone()) };
        let mock_battery = if battery_due { Some(self.mock.sample_battery()) } else { previous.map(|frame| frame.battery.clone()) };
        let mock_processes = if process_due {
            Some(self.mock.sample_processes())
        } else {
            previous.map(|frame| frame.processes.clone())
        };

        let mut system = match self.mode {
            DataMode::Live | DataMode::HybridDev => live_system.unwrap_or_else(|| self.live.sample_system()),
            DataMode::Mock => mock_system.clone().unwrap_or_else(|| self.mock.sample_system()),
        };
        let mut thermal = match self.mode {
            DataMode::Live | DataMode::HybridDev => live_thermal.unwrap_or_else(|| self.live.sample_thermal()),
            DataMode::Mock => mock_thermal.clone().unwrap_or_else(|| self.mock.sample_thermal()),
        };
        let mut battery = match self.mode {
            DataMode::Live | DataMode::HybridDev => live_battery.unwrap_or_else(|| self.live.sample_battery()),
            DataMode::Mock => mock_battery.clone().unwrap_or_else(|| self.mock.sample_battery()),
        };
        let mut processes = match self.mode {
            DataMode::Live | DataMode::HybridDev => live_processes.unwrap_or_else(|| self.live.sample_processes()),
            DataMode::Mock => mock_processes.clone().unwrap_or_else(|| self.mock.sample_processes()),
        };

        if matches!(self.mode, DataMode::HybridDev) {
            let fallback_system = mock_system.clone().unwrap_or_else(|| self.mock.sample_system());
            if system.avg_clock_mhz.is_none() {
                system.avg_clock_mhz = fallback_system.avg_clock_mhz;
                system.source = DataSource::Estimated;
            }

            let fallback_thermal = mock_thermal.clone().unwrap_or_else(|| self.mock.sample_thermal());
            if thermal.cpu_temp_c.is_none() {
                thermal.cpu_temp_c = fallback_thermal.cpu_temp_c;
                thermal.gpu_temp_c = fallback_thermal.gpu_temp_c;
                thermal.source = DataSource::Mock;
                thermal.confidence = ConfidenceLevel::Low;
            }

            let fallback_battery = mock_battery.clone().unwrap_or_else(|| self.mock.sample_battery());
            if battery.rate_watts.is_none() && battery.rate_pct_per_hour.is_none() {
                battery.rate_pct_per_hour = fallback_battery.rate_pct_per_hour;
                battery.source = DataSource::Estimated;
            }

            if processes.is_empty() {
                processes = mock_processes.clone().unwrap_or_else(|| self.mock.sample_processes());
            }
        }

        SensorFrame {
            captured_at,
            system,
            battery,
            thermal,
            processes,
            capabilities,
        }
    }
}

struct LiveSensors {
    system: System,
    process_baselines: HashMap<u32, ProcessBaseline>,
}

impl LiveSensors {
    fn new() -> Self {
        let mut system = System::new_all();
        system.refresh_all();
        Self {
            system,
            process_baselines: HashMap::new(),
        }
    }

    fn capabilities(&self) -> CapabilityDto {
        CapabilityDto {
            cpu_temp: false,
            gpu_temp: false,
            avg_clock: true,
            battery_rate: false,
            battery_time_remaining: true,
            process_command_line: false,
        }
    }
}

impl SystemProvider for LiveSensors {
    fn sample_system(&mut self) -> SystemMetrics {
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();

        let cpu_load_pct = self.system.global_cpu_usage() as f64;
        let cpus = self.system.cpus();
        let avg_clock_mhz = if cpus.is_empty() {
            None
        } else {
            Some(cpus.iter().map(|cpu| cpu.frequency() as f64).sum::<f64>() / cpus.len() as f64)
        };
        let ram_total_mb = self.system.total_memory() / (1024 * 1024);
        let ram_used_mb = self.system.used_memory() / (1024 * 1024);
        let ram_pressure_pct = if ram_total_mb == 0 {
            0.0
        } else {
            (ram_used_mb as f64 / ram_total_mb as f64) * 100.0
        };

        SystemMetrics {
            cpu_load_pct,
            avg_clock_mhz,
            ram_used_mb,
            ram_total_mb,
            ram_pressure_pct,
            source: DataSource::Live,
        }
    }
}

impl BatteryProvider for LiveSensors {
    fn sample_battery(&mut self) -> BatteryMetrics {
        #[cfg(target_os = "windows")]
        {
            use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

            let mut status = SYSTEM_POWER_STATUS::default();
            let result = unsafe { GetSystemPowerStatus(&mut status) };
            if result.is_ok() {
                let on_ac = match status.ACLineStatus {
                    0 => Some(false),
                    1 => Some(true),
                    _ => None,
                };
                let percent = if status.BatteryLifePercent == u8::MAX {
                    None
                } else {
                    Some(status.BatteryLifePercent as f64)
                };
                let time_remaining_minutes = if status.BatteryLifeTime == u32::MAX {
                    None
                } else {
                    Some((status.BatteryLifeTime / 60) as i64)
                };

                return BatteryMetrics {
                    on_ac,
                    percent,
                    rate_watts: None,
                    rate_pct_per_hour: None,
                    time_remaining_minutes,
                    source: DataSource::Live,
                };
            }
        }

        BatteryMetrics {
            on_ac: None,
            percent: None,
            rate_watts: None,
            rate_pct_per_hour: None,
            time_remaining_minutes: None,
            source: DataSource::Live,
        }
    }
}

impl ProcessProvider for LiveSensors {
    fn sample_processes(&mut self) -> Vec<ProcessRecord> {
        self.system.refresh_processes(ProcessesToUpdate::All, true);

        let now = Utc::now();
        let now_ts = now.timestamp().max(0) as u64;
        let mut processes = Vec::new();
        for (pid, process) in self.system.processes() {
            let pid_u32 = pid.as_u32();
            let cpu_pct = process.cpu_usage() as f64;
            let previous_cpu = self.process_baselines.get(&pid_u32).map(|baseline| baseline.cpu_pct).unwrap_or(0.0);
            let cpu_delta_pct = (cpu_pct - previous_cpu).max(0.0);
            self.process_baselines.insert(pid_u32, ProcessBaseline { cpu_pct });

            let started_at = if process.start_time() == 0 || process.start_time() > now_ts {
                None
            } else {
                Some(now - ChronoDuration::seconds((now_ts - process.start_time()) as i64))
            };

            processes.push(ProcessRecord {
                pid: pid_u32,
                name: process.name().to_string_lossy().to_string(),
                cpu_pct,
                memory_mb: process.memory() / (1024 * 1024),
                cpu_delta_pct,
                started_at,
                command_line: None,
                source: DataSource::Live,
            });
        }

        processes.sort_by(|left, right| right.cpu_pct.total_cmp(&left.cpu_pct));
        processes.truncate(12);
        processes
    }
}

impl ThermalProvider for LiveSensors {
    fn sample_thermal(&mut self) -> ThermalMetrics {
        ThermalMetrics {
            cpu_temp_c: None,
            gpu_temp_c: None,
            source: DataSource::Live,
            confidence: ConfidenceLevel::Low,
        }
    }
}

struct MockSensors {
    tick: u64,
}

impl MockSensors {
    fn new() -> Self {
        Self { tick: 0 }
    }

    fn capabilities(&self) -> CapabilityDto {
        CapabilityDto {
            cpu_temp: true,
            gpu_temp: true,
            avg_clock: true,
            battery_rate: true,
            battery_time_remaining: true,
            process_command_line: false,
        }
    }

    fn phase(&self) -> u64 {
        (self.tick / 8) % 3
    }
}

impl SystemProvider for MockSensors {
    fn sample_system(&mut self) -> SystemMetrics {
        self.tick += 1;
        let (cpu_load_pct, avg_clock_mhz, ram_pressure_pct) = match self.phase() {
            0 => (23.0, Some(3320.0), 48.0),
            1 => (66.0, Some(3010.0), 71.0),
            _ => (82.0, Some(2480.0), 84.0),
        };

        SystemMetrics {
            cpu_load_pct,
            avg_clock_mhz,
            ram_used_mb: 10_240,
            ram_total_mb: 16_384,
            ram_pressure_pct,
            source: DataSource::Mock,
        }
    }
}

impl BatteryProvider for MockSensors {
    fn sample_battery(&mut self) -> BatteryMetrics {
        let percent = 84.0 - (self.tick as f64 * 0.1);
        let (on_ac, rate_watts, rate_pct_per_hour, time_remaining_minutes) = match self.phase() {
            0 => (Some(true), Some(8.0), None, Some(150)),
            1 => (Some(true), Some(15.0), None, Some(125)),
            _ => (Some(false), Some(-19.0), Some(-18.2), Some(108)),
        };

        BatteryMetrics {
            on_ac,
            percent: Some(percent.max(14.0)),
            rate_watts,
            rate_pct_per_hour,
            time_remaining_minutes,
            source: DataSource::Mock,
        }
    }
}

impl ProcessProvider for MockSensors {
    fn sample_processes(&mut self) -> Vec<ProcessRecord> {
        let chrome_cpu = match self.phase() {
            0 => 8.0,
            1 => 24.0,
            _ => 31.0,
        };
        let discord_cpu = match self.phase() {
            0 => 2.0,
            1 => 7.0,
            _ => 6.0,
        };

        vec![
            ProcessRecord {
                pid: 4120,
                name: "Chrome GPU Process".to_string(),
                cpu_pct: chrome_cpu,
                memory_mb: 722,
                cpu_delta_pct: if self.phase() == 0 { 4.0 } else { 18.0 },
                started_at: Some(Utc::now() - ChronoDuration::minutes(14)),
                command_line: None,
                source: DataSource::Mock,
            },
            ProcessRecord {
                pid: 5324,
                name: "Discord".to_string(),
                cpu_pct: discord_cpu,
                memory_mb: 618,
                cpu_delta_pct: 5.0,
                started_at: Some(Utc::now() - ChronoDuration::minutes(6)),
                command_line: None,
                source: DataSource::Mock,
            },
            ProcessRecord {
                pid: 6340,
                name: "Windows Defender".to_string(),
                cpu_pct: 4.0,
                memory_mb: 340,
                cpu_delta_pct: 1.5,
                started_at: Some(Utc::now() - ChronoDuration::minutes(50)),
                command_line: None,
                source: DataSource::Mock,
            },
        ]
    }
}

impl ThermalProvider for MockSensors {
    fn sample_thermal(&mut self) -> ThermalMetrics {
        let (cpu_temp_c, gpu_temp_c, confidence) = match self.phase() {
            0 => (Some(61.0), Some(48.0), ConfidenceLevel::Medium),
            1 => (Some(78.0), Some(63.0), ConfidenceLevel::Medium),
            _ => (Some(88.0), Some(71.0), ConfidenceLevel::High),
        };

        ThermalMetrics {
            cpu_temp_c,
            gpu_temp_c,
            source: DataSource::Mock,
            confidence,
        }
    }
}
