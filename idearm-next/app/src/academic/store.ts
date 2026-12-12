// The Academic Center of the running workbench: its state, and the center that changes it over the backend.
import { create } from "zustand";

import { api } from "../contract/api";
import { useWorkbench } from "../state/store";
import { createCenter, initialCenter, type CenterState } from "./center";

export const useAcademic = create<CenterState>()(() => initialCenter());

export const center = createCenter(api, () => useWorkbench.getState().locale, useAcademic.getState, useAcademic.setState);

// The texts of the knowledge base come from the backend in one language, so a language switch asks again.
useWorkbench.subscribe((state, previous) => {
  if (state.locale !== previous.locale) void center.relocalize();
});
