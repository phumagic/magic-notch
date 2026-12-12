import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { i18n } from "./i18n/index.svelte";
import type { Appearance } from "../lib/theme/appearance";
import type { ModuleInfo } from "../lib/island/state.svelte";

export interface IslandCfg {
  screen: string;
  hover_open: boolean;
  shortcut: string;
  hide_in_fullscreen: boolean;
  launch_at_login: boolean;
  dnd: boolean;
}

export const cfg = $state({
  island: null as IslandCfg | null,
  appearance: null as Appearance | null,
  modules: [] as ModuleInfo[],
});

export async function load() {
  const c: any = await invoke("config_get");
  cfg.island = c.island;
  cfg.appearance = c.appearance;
  i18n.lang = c.appearance.language;
  cfg.modules = await invoke<ModuleInfo[]>("module_list");
}

export async function saveIsland(patch: Partial<IslandCfg>) {
  if (!cfg.island) return;
  const next = { ...cfg.island, ...patch };
  await invoke("island_config_set", { cfg: next });
  cfg.island = next;
}

export async function saveAppearance(patch: Partial<Appearance>) {
  if (!cfg.appearance) return;
  const next = { ...cfg.appearance, ...patch };
  cfg.appearance = next;
  i18n.lang = next.language;
  await invoke("appearance_set", { cfg: next });
}

export async function setModuleEnabled(id: string, enabled: boolean) {
  await invoke("module_set_enabled", { id, enabled });
  cfg.modules = await invoke<ModuleInfo[]>("module_list");
}

export async function reorder(ids: string[]) {
  await invoke("module_reorder", { ids });
  cfg.modules = await invoke<ModuleInfo[]>("module_list");
}

export async function watchModules() {
  await listen("modules://changed", async () => (cfg.modules = await invoke<ModuleInfo[]>("module_list")));
}
