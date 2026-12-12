import type { ModuleView } from "../types";
import Compact from "./Compact.svelte";
import Expanded from "./Expanded.svelte";

export const clock: ModuleView = {
  id: "clock",
  label: "Đồng hồ",
  icon: "M12 7v5l3 2M21 12a9 9 0 11-18 0 9 9 0 0118 0z",
  Compact,
  Expanded,
};
