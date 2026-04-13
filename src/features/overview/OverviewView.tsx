import {
  batteryStateLabel,
  formatMetric,
  pressureLabel,
  relativeShort,
  severityToken,
  systemStateLabel
} from "../../lib/format";
import type { OffendersDto, OverviewDto } from "../../lib/types";

interface OverviewViewProps {
  overview: OverviewDto;
  offenders: OffendersDto;
}

function MetricTile({
  label,
  metric
}: {
  label: string;
  metric: OverviewDto["metrics"][keyof OverviewDto["metrics"]];
}) {
  return (
    <article className="metric-tile">
      <span className="section-label">{label}</span>
      {metric.status === "loading" ? (
        <span className="metric-skeleton" />
      ) : (
        <span className={`metric-value metric-source-${metric.source}`}>{formatMetric(metric)}</span>
      )}
    </article>
  );
}

export function OverviewView({ overview, offenders }: OverviewViewProps) {
  const systemTone = severityToken(overview.systemState);
  const batteryTone = severityToken(overview.batteryState);
  const pressureTone = severityToken(overview.pressureState);

  return (
    <div className="content content--split">
      <main className="main-panel">
        <section className={`state-banner tone-${systemTone}`}>
          <div className="state-banner__left">
            <span className={`status-dot tone-${systemTone}`} />
            <span className="state-banner__title">{systemStateLabel(overview.systemState)}</span>
          </div>
          <span className="state-banner__time">{relativeShort(overview.capturedAt)}</span>
        </section>

        <section className="metric-grid">
          <MetricTile label="CPU Temp" metric={overview.metrics.cpuTemp} />
          <MetricTile label="GPU Temp" metric={overview.metrics.gpuTemp} />
          <MetricTile label="Load" metric={overview.metrics.cpuLoad} />
          <MetricTile label="RAM" metric={overview.metrics.ramPressure} />
          <MetricTile label="Battery" metric={overview.metrics.batteryPercent} />
          <MetricTile label="Discharge" metric={overview.metrics.batteryRate} />
        </section>

        <section className={`cause-card tone-${systemTone}`}>
          <span className="section-label">Likely Cause</span>
          <h2 className="cause-card__headline">{overview.topCause}</h2>
          <p className="cause-card__body">{overview.explanationBody}</p>
          <p className="cause-card__action">-&gt; {overview.suggestedAction}</p>
        </section>

        <section className="recent-strip">
          <span className="section-label">Recent</span>
          {overview.recentEvents.length > 0 ? (
            <div className="recent-list">
              {overview.recentEvents.map((event) => (
                <div key={event.id} className="recent-row">
                  <span className={`tiny-dot tone-${severityToken(event.severity)}`} />
                  <span className="recent-row__text">{event.text}</span>
                  <span className="recent-row__time">{relativeShort(event.ts)}</span>
                </div>
              ))}
            </div>
          ) : (
            <p className="empty-copy">No significant changes in the last 10 minutes.</p>
          )}
        </section>
      </main>

      <aside className="detail-panel">
        <section className="detail-card">
          <div className="detail-card__header">
            <span className={`status-dot tone-${batteryTone}`} />
            <span className="detail-card__title">{batteryStateLabel(overview.batterySummary.state)}</span>
          </div>
          <div className="battery-value">
            {overview.batterySummary.percent.status === "loading" ? (
              <span className="metric-skeleton metric-skeleton--large" />
            ) : (
              formatMetric(overview.batterySummary.percent)
            )}
          </div>
          <p className="detail-copy">{formatMetric(overview.batterySummary.rate)}</p>
          <p className="detail-copy detail-copy--dim">{formatMetric(overview.batterySummary.timeRemaining)}</p>
        </section>

        <section className="detail-card">
          <span className="section-label">Pressure</span>
          <div className="pressure-bars" aria-label={`Performance pressure ${pressureLabel(overview.pressureState)}`}>
            {(["low", "medium", "high"] as const).map((level) => (
              <div
                key={level}
                className={`pressure-bar ${overview.pressureState === level ? `is-active tone-${pressureTone}` : ""}`}
              >
                {pressureLabel(level)}
              </div>
            ))}
          </div>
        </section>

        <section className="detail-card">
          <span className="section-label">Top Process</span>
          <h3 className="detail-card__process">{offenders.topProcess.processName}</h3>
          <p className="detail-copy">
            {offenders.topProcess.cpuText} | {offenders.topProcess.ramText}
          </p>
        </section>
      </aside>
    </div>
  );
}
