import type { ModuleView } from "../types";
import Compact from "./Compact.svelte";
import Expanded from "./Expanded.svelte";
import Settings from "./Settings.svelte";

export const indicators: ModuleView = {
  id: "indicators",
  label: "Chỉ báo",
  // keyboard
  icon: "M4 6h16a1 1 0 011 1v10a1 1 0 01-1 1H4a1 1 0 01-1-1V7a1 1 0 011-1zM7 10h.01M11 10h.01M15 10h.01M8 14h8",
  Compact,
  Expanded,
  Settings,
};
