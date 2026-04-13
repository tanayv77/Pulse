import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useState } from "react";

import { Sidebar } from "../components/Sidebar";
import { OverviewView } from "../features/overview/OverviewView";
import { OffendersView } from "../features/processes/OffendersView";
import { TimelineView } from "../features/timeline/TimelineView";
import { WidgetView } from "../features/widget/WidgetView";
import { useWidgetWindow } from "../hooks/useWidgetWindow";
import { listenForOverviewRequests } from "../lib/pulse";
import type { AppView } from "../lib/types";
import { usePulseStore } from "./store";

const WINDOW_LABEL = getCurrentWindow().label;

function WidgetApp() {
  const { data, initialize } = usePulseStore();
  const [expanded, setExpanded] = useState(false);

  useWidgetWindow(expanded);

  useEffect(() => {
    void initialize();
  }, [initialize]);

  useEffect(() => {
    let detach: (() => void) | undefined;

    void listenForOverviewRequests(() => {
      setExpanded(false);
    }).then((unlisten) => {
      detach = unlisten;
    });

    return () => {
      detach?.();
    };
  }, []);

  return <WidgetView data={data} expanded={expanded} onToggleExpanded={() => setExpanded((value) => !value)} />;
}

function DetailsContent({ view }: { view: AppView }) {
  const { data } = usePulseStore();

  switch (view) {
    case "timeline":
      return <TimelineView events={data.timeline} />;
    case "offenders":
      return <OffendersView offenders={data.offenders} />;
    case "overview":
    default:
      return <OverviewView overview={data.overview} offenders={data.offenders} />;
  }
}

function DetailsApp() {
  const { data, initialize, view, setView } = usePulseStore();

  useEffect(() => {
    void initialize();
  }, [initialize]);

  return (
    <div className="details-shell">
      <header
        className="details-titlebar"
        onMouseDown={() => {
          void getCurrentWindow().startDragging();
        }}
      >
        <div className="details-titlebar__meta">
          <span className="details-titlebar__title">Pulse</span>
          <span className="details-titlebar__caption">Full details</span>
          {data.monitoringPaused ? <span className="details-titlebar__pill">Paused</span> : null}
        </div>
        <div className="details-titlebar__actions">
          <button
            className="details-titlebar__button"
            onMouseDown={(event) => {
              event.stopPropagation();
            }}
            onClick={(event) => {
              event.stopPropagation();
              void getCurrentWindow().minimize();
            }}
            type="button"
            aria-label="Minimize details"
          >
            -
          </button>
          <button
            className="details-titlebar__button"
            onMouseDown={(event) => {
              event.stopPropagation();
            }}
            onClick={(event) => {
              event.stopPropagation();
              void getCurrentWindow().close();
            }}
            type="button"
            aria-label="Close details"
          >
            x
          </button>
        </div>
      </header>

      {data.monitoringPaused ? (
        <div className="details-paused-banner">
          Monitoring is paused. Resume from the widget menu to refresh live diagnostics.
        </div>
      ) : null}

      <div className="details-body">
        <Sidebar activeView={view} onSelect={setView} />
        <div className="details-content">
          <DetailsContent view={view} />
        </div>
      </div>
    </div>
  );
}

export function App() {
  if (WINDOW_LABEL === "details") {
    return <DetailsApp />;
  }

  return <WidgetApp />;
}
