import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type Mode = "idle" | "compact" | "expanded" | "peek";
export interface ScreenGeo {
  has_notch: boolean;
  notch_width: number;
  notch_height: number;
  width: number;
  height: number;
}
export interface ActivityView {
  module: string;
  key: string;
  priority: string;
  compact: any;
}
export interface ModuleInfo {
  id: string;
  label: string;
  enabled: boolean;
  order: number;
  permissions: string[];
  settings: any;
}

export const island = $state({
  mode: "idle" as Mode,
  geo: null as ScreenGeo | null,
  activity: null as ActivityView | null,
  winW: 720,
  winH: 380,
  modules: [] as ModuleInfo[],
  size: "m" as "s" | "m" | "l",
  reduced: false,
});

export async function refreshModules() {
  island.modules = await invoke<ModuleInfo[]>("module_list");
}

let started = false;
export async function initIslandState() {
  if (started) return;
  started = true;
  const s: any = await invoke("island_snapshot");
  island.mode = s.mode;
  island.geo = s.geo;
  island.activity = s.activity;
  island.winW = s.win_w;
  island.winH = s.win_h;
  await refreshModules();
  await listen<Mode>("island://state", (e) => (island.mode = e.payload));
  await listen<ActivityView | null>("island://activity", (e) => (island.activity = e.payload));
  await listen<any>("island://snapshot", (e) => {
    island.geo = e.payload.geo;
    island.winW = e.payload.win_w;
    island.winH = e.payload.win_h;
  });
  await listen("modules://changed", () => refreshModules());
}
