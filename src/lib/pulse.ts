import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import type {
  BatteryState,
  BootstrapDto,
  EventSeverity,
  MetricConfidence,
  MetricSource,
  MetricStatus,
  OffenderProcessDto,
  PressureState,
  SystemState
} from "./types";

type RawMetricValue = string | number;

interface RawMetricValueDto {
  status: MetricStatus;
  value?: RawMetricValue | null;
  unit?: string | null;
  source: MetricSource;
  confidence: MetricConfidence;
}

interface RawProcessSummaryDto {
  pid?: number | null;
  name: string;
  cpuPct: RawMetricValueDto;
  memoryMb: RawMetricValueDto;
  intensity: EventSeverity;
}

interface RawTimelineEventDto {
  id: number | string;
  ts: string;
  kind: string;
  severity: EventSeverity;
  text: string;
  processName?: string | null;
  pid?: number | null;
}

interface RawBootstrapDto {
  overview: {
    capturedAt: string;
    systemState: SystemState;
    batteryState: BatteryState;
    pressureState: PressureState;
    topCause: string;
    explanationBody: string;
    suggestedAction: string;
    metrics: {
      cpuTemp: RawMetricValueDto;
      gpuTemp: RawMetricValueDto;
      cpuLoad: RawMetricValueDto;
      ramPressure: RawMetricValueDto;
      batteryPercent: RawMetricValueDto;
      batteryRate: RawMetricValueDto;
      avgClock: RawMetricValueDto;
    };
    recentEvents: RawTimelineEventDto[];
    batterySummary: {
      state: BatteryState;
      level: RawMetricValueDto;
      rate: RawMetricValueDto;
      timeRemaining: RawMetricValueDto;
    };
    topOffender?: RawProcessSummaryDto | null;
    capabilities: {
      cpuTemp: boolean;
      gpuTemp: boolean;
      avgClock: boolean;
      batteryRate: boolean;
      batteryTimeRemaining: boolean;
      processCommandLine: boolean;
    };
  };
  timeline: RawTimelineEventDto[];
  offenders: {
    topCpu?: RawProcessSummaryDto | null;
    topRam?: RawProcessSummaryDto | null;
    biggestCpuRiser?: RawProcessSummaryDto | null;
    newestHeavy?: RawProcessSummaryDto | null;
    summarySentence: string;
  };
  settings: {
    launchOnLogin: boolean;
    dataMode: string;
  };
  monitoringPaused: boolean;
}

function normalizeMetric(metric: RawMetricValueDto) {
  const unit = metric.unit === "C" ? "°C" : metric.unit === "%/hr" ? "%/h" : metric.unit ?? undefined;
  let value: string | undefined;
  if (typeof metric.value === "number") {
    value =
      unit === "MHz" || unit === "MB"
        ? Math.round(metric.value).toString()
        : metric.value.toFixed(unit === "W" || unit === "%/h" ? 1 : 0);
  } else if (typeof metric.value === "string") {
    value = metric.value;
  }

  return {
    status: metric.status,
    value,
    unit,
    source: metric.source,
    confidence: metric.confidence
  };
}

function metricText(metric: RawMetricValueDto): string {
  const normalized = normalizeMetric(metric);
  return normalized.value ? `${normalized.value}${normalized.unit ?? ""}` : "-";
}

function mapOffender(
  label: string,
  process: RawProcessSummaryDto | null | undefined
): OffenderProcessDto {
  if (!process) {
    return {
      label,
      processName: "None",
      valueText: "-",
      intensity: 0,
      severity: "neutral"
    };
  }

  const cpuValue = typeof process.cpuPct.value === "number" ? process.cpuPct.value : 0;
  return {
    label,
    processName: process.name,
    valueText: metricText(process.cpuPct),
    intensity: Math.min(1, Math.max(0.06, cpuValue / 100)),
    severity: process.intensity
  };
}

function mapTimelineEvent(event: RawTimelineEventDto) {
  return {
    id: String(event.id),
    ts: event.ts,
    kind: event.kind as BootstrapDto["timeline"][number]["kind"],
    severity: event.severity,
    text: event.text,
    processName: event.processName ?? undefined,
    pid: event.pid ?? undefined
  };
}

function adaptBootstrap(raw: RawBootstrapDto): BootstrapDto {
  const topProcess = raw.overview.topOffender;
  const topCpu = raw.offenders.topCpu;

  return {
    overview: {
      capturedAt: raw.overview.capturedAt,
      systemState: raw.overview.systemState,
      batteryState: raw.overview.batteryState,
      pressureState: raw.overview.pressureState,
      topCause: raw.overview.topCause,
      explanationBody: raw.overview.explanationBody,
      suggestedAction: raw.overview.suggestedAction,
      metrics: {
        cpuTemp: normalizeMetric(raw.overview.metrics.cpuTemp),
        gpuTemp: normalizeMetric(raw.overview.metrics.gpuTemp),
        cpuLoad: normalizeMetric(raw.overview.metrics.cpuLoad),
        ramPressure: normalizeMetric(raw.overview.metrics.ramPressure),
        batteryPercent: normalizeMetric(raw.overview.metrics.batteryPercent),
        batteryRate: normalizeMetric(raw.overview.metrics.batteryRate),
        avgClock: normalizeMetric(raw.overview.metrics.avgClock)
      },
      recentEvents: raw.overview.recentEvents.map(mapTimelineEvent),
      batterySummary: {
        state: raw.overview.batterySummary.state,
        percent: normalizeMetric(raw.overview.batterySummary.level),
        rate: normalizeMetric(raw.overview.batterySummary.rate),
        timeRemaining: normalizeMetric(raw.overview.batterySummary.timeRemaining)
      },
      topOffender: {
        processName: topProcess?.name ?? topCpu?.name ?? "No unusual activity",
        cpuText: topProcess ? metricText(topProcess.cpuPct) : topCpu ? metricText(topCpu.cpuPct) : "-",
        ramText: topProcess ? metricText(topProcess.memoryMb) : topCpu ? metricText(topCpu.memoryMb) : "-"
      },
      capabilities: {
        cpuTemperature: raw.overview.capabilities.cpuTemp,
        gpuTemperature: raw.overview.capabilities.gpuTemp,
        batteryRate: raw.overview.capabilities.batteryRate,
        averageClock: raw.overview.capabilities.avgClock,
        batteryPresent: true,
        thermalConfidence:
          raw.overview.capabilities.cpuTemp || raw.overview.capabilities.gpuTemp ? "medium" : "low"
      }
    },
    timeline: raw.timeline.map(mapTimelineEvent),
    offenders: {
      topCpu: mapOffender("Top CPU process", raw.offenders.topCpu),
      topRam: mapOffender("Top RAM process", raw.offenders.topRam),
      biggestCpuRiser: mapOffender("Biggest recent CPU riser", raw.offenders.biggestCpuRiser),
      newestHeavy: mapOffender("Newest heavy process", raw.offenders.newestHeavy),
      summarySentence: raw.offenders.summarySentence,
      topProcess: {
        processName: topProcess?.name ?? topCpu?.name ?? "No unusual activity",
        cpuText: topProcess ? metricText(topProcess.cpuPct) : topCpu ? metricText(topCpu.cpuPct) : "-",
        ramText: topProcess ? metricText(topProcess.memoryMb) : topCpu ? metricText(topCpu.memoryMb) : "-"
      }
    },
    settings: raw.settings,
    monitoringPaused: raw.monitoringPaused
  };
}

export async function bootstrapState(): Promise<BootstrapDto> {
  const raw = await invoke<RawBootstrapDto>("bootstrap_state");
  return adaptBootstrap(raw);
}

export async function openDetailsWindow(): Promise<void> {
  await invoke("open_details_window");
}

export async function setMonitoringPaused(paused: boolean): Promise<BootstrapDto> {
  const raw = await invoke<RawBootstrapDto>("set_monitoring_paused", { paused });
  return adaptBootstrap(raw);
}

export async function listenForSnapshots(
  onSnapshot: (snapshot: BootstrapDto) => void
): Promise<UnlistenFn> {
  return listen<RawBootstrapDto>("pulse://snapshot", (event) => {
    onSnapshot(adaptBootstrap(event.payload));
  });
}

export async function listenForOverviewRequests(onRequest: () => void): Promise<UnlistenFn> {
  return listen("pulse://show-overview", () => {
    onRequest();
  });
}
