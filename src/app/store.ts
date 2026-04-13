import { create } from "zustand";

import { bootstrapState, listenForOverviewRequests, listenForSnapshots } from "../lib/pulse";
import type { AppView, BootstrapDto } from "../lib/types";
import { createLoadingBootstrap } from "../lib/types";

interface PulseStore {
  view: AppView;
  data: BootstrapDto;
  hydrated: boolean;
  initialize: () => Promise<void>;
  setView: (view: AppView) => void;
}

let started = false;

export const usePulseStore = create<PulseStore>((set) => ({
  view: "overview",
  data: createLoadingBootstrap(),
  hydrated: false,
  initialize: async () => {
    if (started) {
      return;
    }
    started = true;

    const initial = await bootstrapState();
    set({ data: initial, hydrated: true });

    await listenForSnapshots((snapshot) => {
      set((state) => ({
        data: snapshot,
        hydrated: true,
        view: state.view
      }));
    });

    await listenForOverviewRequests(() => {
      set({ view: "overview" });
    });
  },
  setView: (view) => set({ view })
}));
