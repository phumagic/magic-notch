import type { ModuleView } from "../types";
import Compact from "./Compact.svelte";
import Expanded from "./Expanded.svelte";

export const calendar: ModuleView = {
  id: "calendar",
  label: "Lịch",
  icon: "M8 2v4M16 2v4M3 10h18M5 4h14a2 2 0 012 2v14a2 2 0 01-2 2H5a2 2 0 01-2-2V6a2 2 0 012-2z",
  Compact,
  Expanded,
};
