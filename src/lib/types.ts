export type SystemState =
  | "healthy"
  | "warm"
  | "hot"
  | "thermallyConstrained"
  | "critical";

export type BatteryState =
  | "charging"
  | "drainingNormally"
  | "drainingFast"
  | "abnormalDrain";

export type PressureState = "low" | "medium" | "high";

export type EventSeverity = "neutral" | "elevated" | "critical";
export type MetricStatus = "loading" | "ready" | "unavailable";
export type MetricSource = "live" | "mock" | "estimated";
export type MetricConfidence = "low" | "medium" | "high";

export interface MetricValueDto {
  status: MetricStatus;
  value?: string | null;
  unit?: string | null;
  source: MetricSource;
  confidence: MetricConfidence;
}

export interface MetricsDto {
  cpuTemp: MetricValueDto;
  gpuTemp: MetricValueDto;
  cpuLoad: MetricValueDto;
  ramPressure: MetricValueDto;
  batteryPercent: MetricValueDto;
  batteryRate: MetricValueDto;
  avgClock: MetricValueDto;
}

export interface RecentChangeDto {
  id: string;
  ts: string;
  text: string;
  severity: EventSeverity;
}

export interface CapabilityDto {
  cpuTemperature: boolean;
  gpuTemperature: boolean;
  batteryRate: boolean;
  averageClock: boolean;
  batteryPresent: boolean;
  thermalConfidence: MetricConfidence;
}

export interface BatterySummaryDto {
  state: BatteryState;
  percent: MetricValueDto;
  rate: MetricValueDto;
  timeRemaining: MetricValueDto;
}

export interface OffenderProcessDto {
  label: string;
  processName: string;
  valueText: string;
  intensity: number;
  severity: EventSeverity;
}

export interface TopOffenderDto {
  processName: string;
  cpuText: string;
  ramText: string;
}

export interface OffendersDto {
  topCpu: OffenderProcessDto;
  topRam: OffenderProcessDto;
  biggestCpuRiser: OffenderProcessDto;
  newestHeavy: OffenderProcessDto;
  summarySentence: string;
  topProcess: TopOffenderDto;
}

export interface TimelineEventDto {
  id: string;
  ts: string;
  kind:
    | "charger_connected"
    | "charger_disconnected"
    | "temp_rising_fast"
    | "battery_drain_spike"
    | "load_spike"
    | "new_heavy_process"
    | "clock_drop_under_heat"
    | "thermal_constraint_likely_start"
    | "thermal_constraint_likely_end";
  severity: EventSeverity;
  text: string;
  processName?: string | null;
  pid?: number | null;
}

export interface OverviewDto {
  capturedAt: string;
  systemState: SystemState;
  batteryState: BatteryState;
  pressureState: PressureState;
  topCause: string;
  explanationBody: string;
  suggestedAction: string;
  metrics: MetricsDto;
  recentEvents: RecentChangeDto[];
  batterySummary: BatterySummaryDto;
  topOffender: TopOffenderDto;
  capabilities: CapabilityDto;
}

export interface SettingsDto {
  launchOnLogin: boolean;
  dataMode: string;
}

export interface BootstrapDto {
  overview: OverviewDto;
  timeline: TimelineEventDto[];
  offenders: OffendersDto;
  settings: SettingsDto;
  monitoringPaused: boolean;
}

export type AppView = "overview" | "timeline" | "offenders";

export const createLoadingMetric = (): MetricValueDto => ({
  status: "loading",
  source: "live",
  confidence: "low"
});

export const createLoadingBootstrap = (): BootstrapDto => ({
  overview: {
    capturedAt: new Date().toISOString(),
    systemState: "healthy",
    batteryState: "drainingNormally",
    pressureState: "low",
    topCause: "System is loading...",
    explanationBody: "Pulse is collecting an initial snapshot.",
    suggestedAction: "Wait a moment for the first diagnosis.",
    metrics: {
      cpuTemp: createLoadingMetric(),
      gpuTemp: createLoadingMetric(),
      cpuLoad: createLoadingMetric(),
      ramPressure: createLoadingMetric(),
      batteryPercent: createLoadingMetric(),
      batteryRate: createLoadingMetric(),
      avgClock: createLoadingMetric()
    },
    recentEvents: [],
    batterySummary: {
      state: "drainingNormally",
      percent: createLoadingMetric(),
      rate: createLoadingMetric(),
      timeRemaining: createLoadingMetric()
    },
    topOffender: {
      processName: "Loading",
      cpuText: "-",
      ramText: "-"
    },
    capabilities: {
      cpuTemperature: false,
      gpuTemperature: false,
      batteryRate: false,
      averageClock: false,
      batteryPresent: false,
      thermalConfidence: "low"
    }
  },
  timeline: [],
  offenders: {
    topCpu: {
      label: "Top CPU process",
      processName: "Loading",
      valueText: "-",
      intensity: 0,
      severity: "neutral"
    },
    topRam: {
      label: "Top RAM process",
      processName: "Loading",
      valueText: "-",
      intensity: 0,
      severity: "neutral"
    },
    biggestCpuRiser: {
      label: "Biggest recent CPU riser",
      processName: "Loading",
      valueText: "-",
      intensity: 0,
      severity: "neutral"
    },
    newestHeavy: {
      label: "Newest heavy process",
      processName: "Loading",
      valueText: "-",
      intensity: 0,
      severity: "neutral"
    },
    summarySentence: "Loading current process diagnosis.",
    topProcess: {
      processName: "Loading",
      cpuText: "-",
      ramText: "-"
    }
  },
  settings: {
    launchOnLogin: false,
    dataMode: "live"
  },
  monitoringPaused: false
});
