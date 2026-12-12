import type { ModuleView } from "../types";
import Compact from "./Compact.svelte";
import Expanded from "./Expanded.svelte";
import Settings from "./Settings.svelte";

export const dev: ModuleView = {
  id: "dev",
  label: "Dev",
  // asterisk-like spark
  icon: "M12 3v18M4.2 7.5l15.6 9M19.8 7.5l-15.6 9",
  Compact,
  Expanded,
  Settings,
};
