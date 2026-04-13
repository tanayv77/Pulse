import { formatTime, relativeGroupLabel, severityToken } from "../../lib/format";
import type { TimelineEventDto } from "../../lib/types";

interface TimelineViewProps {
  events: TimelineEventDto[];
}

export function TimelineView({ events }: TimelineViewProps) {
  let lastGroup = "";

  return (
    <div className="content content--full">
      <main className="wide-panel">
        <span className="section-label">Last 10 minutes</span>
        <div className="timeline-list">
          {events.length === 0 ? (
            <p className="empty-copy">No significant changes in the last 10 minutes.</p>
          ) : (
            events
              .map((event) => {
                const group = relativeGroupLabel(event.ts);
                const groupChanged = group !== lastGroup;
                lastGroup = group;

                return (
                  <div key={event.id}>
                    {groupChanged ? <div className="timeline-group">{group}</div> : null}
                    <div className="timeline-row">
                      <div className="timeline-rail">
                        <span className={`timeline-dot tone-${severityToken(event.severity)}`} />
                      </div>
                      <span className="timeline-time">{formatTime(event.ts)}</span>
                      <div className="timeline-body">
                        <span className="timeline-text">{event.text}</span>
                        {event.processName ? (
                          <span className="timeline-badge">{event.processName}</span>
                        ) : null}
                      </div>
                    </div>
                  </div>
                );
              })
          )}
        </div>
      </main>
    </div>
  );
}
