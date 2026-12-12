import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export interface Appearance {
  theme: "dark" | "light" | "auto";
  accent: string;
  size: "s" | "m" | "l";
  reduced_motion: boolean;
  language: "vi" | "en";
}

export const ACCENTS = ["#3b82f6", "#8b5cf6", "#ec4899", "#f59e0b", "#22c55e", "#14b8a6"];

export function applyAppearance(a: Appearance) {
  const root = document.documentElement;
  const dark = window.matchMedia("(prefers-color-scheme: dark)").matches;
  root.dataset.theme = a.theme === "auto" ? (dark ? "dark" : "light") : a.theme;
  root.dataset.size = a.size;
  root.dataset.reduced = String(a.reduced_motion || window.matchMedia("(prefers-reduced-motion: reduce)").matches);
  root.dataset.lang = a.language;
  root.style.setProperty("--accent", a.accent);
}

/** Load the saved appearance and keep it live-updated. Used by both windows. */
export async function initAppearance(onChange?: (a: Appearance) => void) {
  const cfg: any = await invoke("config_get");
  const set = (a: Appearance) => { applyAppearance(a); onChange?.(a); };
  set(cfg.appearance);
  await listen<Appearance>("appearance://changed", (e) => set(e.payload));
}
