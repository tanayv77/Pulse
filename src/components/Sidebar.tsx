import type { ReactElement } from "react";

import type { AppView } from "../lib/types";

interface SidebarProps {
  activeView: AppView;
  onSelect: (view: AppView) => void;
}

const items: Array<{ view: AppView; label: string; icon: ReactElement }> = [
  {
    view: "overview",
    label: "Overview",
    icon: (
      <svg viewBox="0 0 24 24" aria-hidden="true">
        <path d="M4 5h7v6H4V5Zm9 0h7v10h-7V5ZM4 13h7v6H4v-6Zm9 4h7v2h-7v-2Z" />
      </svg>
    )
  },
  {
    view: "timeline",
    label: "Timeline",
    icon: (
      <svg viewBox="0 0 24 24" aria-hidden="true">
        <path d="M7 5a2 2 0 1 1 0 4 2 2 0 0 1 0-4Zm0 5v9h2v-9H7Zm5-3h8v2h-8V7Zm0 5h8v2h-8v-2Zm0 5h8v2h-8v-2Z" />
      </svg>
    )
  },
  {
    view: "offenders",
    label: "Offenders",
    icon: (
      <svg viewBox="0 0 24 24" aria-hidden="true">
        <path d="M5 6h14v2H5V6Zm0 5h9v2H5v-2Zm0 5h14v2H5v-2Zm11-6 3 2.5-3 2.5V10Z" />
      </svg>
    )
  }
];

export function Sidebar({ activeView, onSelect }: SidebarProps) {
  return (
    <aside className="sidebar">
      <div className="sidebar__brand">P</div>
      <nav className="sidebar__nav" aria-label="Pulse navigation">
        {items.map((item) => (
          <button
            key={item.view}
            className={`sidebar__item ${activeView === item.view ? "is-active" : ""}`}
            onClick={() => onSelect(item.view)}
            aria-label={item.label}
          >
            <span className="sidebar__indicator" />
            {item.icon}
          </button>
        ))}
      </nav>
    </aside>
  );
}
