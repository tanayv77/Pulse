import type {
  BatteryState,
  EventSeverity,
  MetricValueDto,
  PressureState,
  SystemState
} from "./types";

export function formatMetric(metric: MetricValueDto): string {
  if (metric.status === "loading") {
    return "";
  }

  if (metric.status === "unavailable" || !metric.value) {
    return "-";
  }

  return `${metric.value}${metric.unit ?? ""}`;
}

export function systemStateLabel(state: SystemState): string {
  switch (state) {
    case "thermallyConstrained":
      return "Thermally constrained";
    case "healthy":
      return "Healthy";
    case "warm":
      return "Warm";
    case "hot":
      return "Hot";
    case "critical":
      return "Critical";
  }
}

export function batteryStateLabel(state: BatteryState): string {
  switch (state) {
    case "charging":
      return "Charging";
    case "drainingNormally":
      return "Draining normally";
    case "drainingFast":
      return "Draining fast";
    case "abnormalDrain":
      return "Abnormal drain";
  }
}

export function pressureLabel(state: PressureState): string {
  switch (state) {
    case "low":
      return "Low";
    case "medium":
      return "Medium";
    case "high":
      return "High";
  }
}

export function severityToken(
  value: SystemState | BatteryState | PressureState | EventSeverity
): "green" | "amber" | "red" | "blue" {
  switch (value) {
    case "charging":
      return "blue";
    case "healthy":
    case "low":
    case "neutral":
      return "green";
    case "critical":
    case "thermallyConstrained":
    case "abnormalDrain":
    case "high":
      return "red";
    default:
      return "amber";
  }
}

export function formatTime(ts: string): string {
  return new Intl.DateTimeFormat([], {
    hour: "2-digit",
    minute: "2-digit"
  }).format(new Date(ts));
}

export function relativeGroupLabel(ts: string): string {
  const diffMinutes = Math.floor((Date.now() - new Date(ts).getTime()) / 60000);
  if (diffMinutes <= 0) {
    return "just now";
  }
  if (diffMinutes === 1) {
    return "1 min ago";
  }
  return `${diffMinutes} min ago`;
}

export function relativeShort(ts: string): string {
  const diffSeconds = Math.max(0, Math.floor((Date.now() - new Date(ts).getTime()) / 1000));
  if (diffSeconds < 60) {
    return "now";
  }
  const diffMinutes = Math.floor(diffSeconds / 60);
  return `${diffMinutes}m`;
}
