import { invoke } from "@tauri-apps/api/core";
import { LogicalPosition } from "@tauri-apps/api/dpi";
import { Menu } from "@tauri-apps/api/menu/menu";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { MouseEvent } from "react";

import {
  formatMetric,
  formatTime,
  relativeShort,
  severityToken,
  systemStateLabel
} from "../../lib/format";
import { openDetailsWindow, setMonitoringPaused } from "../../lib/pulse";
import type { BootstrapDto, MetricValueDto, OffendersDto, OverviewDto } from "../../lib/types";

interface WidgetViewProps {
  data: BootstrapDto;
  expanded: boolean;
  onToggleExpanded: () => void;
}

interface CompactVital {
  key: string;
  label: string;
  value: string;
}

function compactStateLabel(state: OverviewDto["systemState"], paused: boolean) {
  if (paused) {
    return "Paused";
  }

  if (state === "thermallyConstrained") {
    return "Constrained";
  }

  return systemStateLabel(state);
}

function metricOrDash(metric: MetricValueDto) {
  return formatMetric(metric) || "-";
}

function compactMetricValue(metric: MetricValueDto) {
  const formatted = formatMetric(metric);
  return formatted && formatted !== "-" ? formatted : null;
}

function compactVitals(overview: OverviewDto): CompactVital[] {
  const vitals: CompactVital[] = [
    {
      key: "cpu",
      label: "CPU",
      value: compactMetricValue(overview.metrics.cpuLoad) ?? "..."
    },
    {
      key: "ram",
      label: "RAM",
      value: compactMetricValue(overview.metrics.ramPressure) ?? "..."
    }
  ];

  const temperatureValue =
    overview.capabilities.cpuTemperature ? compactMetricValue(overview.metrics.cpuTemp) : null;

  if (temperatureValue) {
    vitals.push({
      key: "temp",
      label: "Temp",
      value: temperatureValue
    });
  }

  return vitals;
}

function compactMetrics(overview: OverviewDto, offenders: OffendersDto) {
  const gpuOffender =
    offenders.topProcess.processName.toLowerCase().includes("gpu") &&
    metricOrDash(overview.metrics.gpuTemp) !== "-";

  return [
    {
      label: gpuOffender ? "GPU Temp" : "CPU Temp",
      value: gpuOffender ? metricOrDash(overview.metrics.gpuTemp) : metricOrDash(overview.metrics.cpuTemp)
    },
    { label: "Load", value: metricOrDash(overview.metrics.cpuLoad) },
    { label: "RAM", value: metricOrDash(overview.metrics.ramPressure) },
    { label: "Battery", value: metricOrDash(overview.metrics.batteryRate) }
  ];
}

async function openContextMenu(event: MouseEvent, monitoringPaused: boolean) {
  event.preventDefault();
  event.stopPropagation();

  const menu = await Menu.new({
    items: [
      { id: "open-details", text: "Open details", action: () => void openDetailsWindow() },
      {
        id: "toggle-monitoring",
        text: monitoringPaused ? "Resume monitoring" : "Pause monitoring",
        action: () => void setMonitoringPaused(!monitoringPaused)
      },
      { id: "quit", text: "Quit", action: () => void invoke("quit_app") }
    ]
  });

  try {
    await menu.popup(new LogicalPosition(event.clientX, event.clientY), getCurrentWindow());
  } finally {
    await menu.close();
  }
}

function ExpandedPanel({
  overview,
  offenders,
  monitoringPaused
}: {
  overview: OverviewDto;
  offenders: OffendersDto;
  monitoringPaused: boolean;
}) {
  const tone = monitoringPaused ? "blue" : severityToken(overview.systemState);
  const metrics = compactMetrics(overview, offenders);
  const recentEvents = overview.recentEvents.slice(0, 3);
  const headline = monitoringPaused ? "Monitoring is paused." : overview.topCause;
  const reason = monitoringPaused
    ? "Pulse is holding current readings and not collecting new samples."
    : overview.explanationBody;
  const action = monitoringPaused ? "Resume monitoring from the widget menu" : overview.suggestedAction;

  return (
    <div className="widget-panel">
      <section className="widget-panel__section widget-panel__section--header">
        <div className="widget-header">
          <div className="widget-header__state">
            <span className={`widget-dot tone-${tone}`} />
            <span className="widget-header__label">
              {monitoringPaused ? "Paused" : systemStateLabel(overview.systemState)}
            </span>
          </div>
          <span className="widget-header__time">{formatTime(overview.capturedAt)}</span>
        </div>
      </section>

      <section className={`widget-cause tone-${tone}`}>
        <span className="widget-label">Likely Cause</span>
        <h2 className="widget-cause__headline">{headline}</h2>
        <p className="widget-cause__reason">{reason}</p>
        {action ? <p className="widget-cause__action">-&gt; {action}</p> : null}
      </section>

      <section className="widget-panel__section">
        <div className="widget-metric-strip">
          {metrics.map((metric) => (
            <div key={metric.label} className="widget-metric">
              <span className="widget-metric__value">{metric.value}</span>
              <span className="widget-metric__label">{metric.label}</span>
            </div>
          ))}
        </div>
      </section>

      <section className="widget-panel__section">
        <span className="widget-label">Recent</span>
        <div className="widget-recent">
          {recentEvents.length === 0 ? (
            <p className="widget-empty-copy">No significant changes in the last 10 minutes.</p>
          ) : (
            recentEvents.map((eventItem) => (
              <div key={eventItem.id} className="widget-recent__row">
                <span className={`widget-tiny-dot tone-${severityToken(eventItem.severity)}`} />
                <span className="widget-recent__text">{eventItem.text}</span>
                <span className="widget-recent__time">{relativeShort(eventItem.ts)}</span>
              </div>
            ))
          )}
        </div>
      </section>

      <section className="widget-panel__section">
        <span className="widget-label">Top Process</span>
        <div className="widget-top-process">
          <span className="widget-top-process__name">{offenders.topProcess.processName}</span>
          <span className="widget-top-process__cpu">{offenders.topProcess.cpuText}</span>
        </div>
      </section>

      <button
        className="widget-footer widget-footer--button"
        onClick={(event) => {
          event.stopPropagation();
          void openDetailsWindow();
        }}
        type="button"
      >
        Open full details -&gt;
      </button>
    </div>
  );
}

export function WidgetView({ data, expanded, onToggleExpanded }: WidgetViewProps) {
  const { overview, offenders, monitoringPaused } = data;
  const tone = monitoringPaused ? "blue" : severityToken(overview.systemState);
  const vitals = compactVitals(overview);

  return (
    <div className={`widget-root ${expanded ? "is-expanded" : ""}`}>
      <div
        className={`widget-card tone-${tone} ${monitoringPaused ? "is-paused" : ""}`}
        onContextMenu={(event) => {
          void openContextMenu(event, monitoringPaused);
        }}
      >
        <button className="widget-summary" onClick={onToggleExpanded} type="button">
          <span className={`widget-status-bar tone-${tone}`} />
          <div className="widget-summary__left">
            <div className="widget-summary__state">
              <span className={`widget-dot tone-${tone}`} />
              <span className="widget-summary__label">{compactStateLabel(overview.systemState, monitoringPaused)}</span>
            </div>
            <span className={`widget-live-rail tone-${tone}`} aria-hidden="true">
              <span className="widget-live-rail__segment" />
            </span>
            {monitoringPaused ? <span className="widget-summary__pause-note">Monitoring suspended</span> : null}
          </div>
          <div className={`widget-summary__vitals ${monitoringPaused ? "is-muted" : ""}`} aria-label="Core system vitals">
            {vitals.map((vital) => (
              <div key={vital.key} className="widget-summary__vital">
                <span className="widget-summary__metric">{vital.value}</span>
                <span className="widget-summary__submetric">{vital.label}</span>
              </div>
            ))}
          </div>
        </button>

        {expanded ? (
          <ExpandedPanel overview={overview} offenders={offenders} monitoringPaused={monitoringPaused} />
        ) : null}
      </div>
    </div>
  );
}
