import type { ModuleView } from "../types";
import Compact from "./Compact.svelte";
import Expanded from "./Expanded.svelte";

export const system: ModuleView = {
  id: "system",
  label: "Hệ thống",
  icon: "M9 3v2M15 3v2M9 19v2M15 19v2M3 9h2M3 15h2M19 9h2M19 15h2M7 5h10a2 2 0 012 2v10a2 2 0 01-2 2H7a2 2 0 01-2-2V7a2 2 0 012-2zM9 9h6v6H9z",
  Compact,
  Expanded,
};
