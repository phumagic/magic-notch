import type { Component } from "svelte";

export interface ModuleView {
  id: string;
  /** SVG path data (24x24, stroke) for the tab icon */
  icon: string;
  label: string;
  /** Rendered twice in compact mode (side = "left" | "right") around the notch gap */
  Compact: Component<{ data: any; side: "left" | "right" }>;
  Expanded: Component;
  Settings?: Component;
}
