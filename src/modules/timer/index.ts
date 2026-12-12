import type { ModuleView } from "../types";
import Compact from "./Compact.svelte";
import Expanded from "./Expanded.svelte";

export const timer: ModuleView = {
  id: "timer",
  label: "Hẹn giờ",
  icon: "M12 8v4l2 2M9 2h6M12 4a8 8 0 100 16 8 8 0 000-16z",
  Compact,
  Expanded,
};
