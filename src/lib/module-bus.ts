import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

/** Call a module command (Rust side: `Module::command`). */
export function cmd<T = unknown>(id: string, name: string, args?: unknown): Promise<T> {
  return invoke<T>("module_command", { id, name, args: args ?? null });
}

/** Subscribe to `module://{id}` events pushed by the module's Rust side. */
export function onModule<T = unknown>(id: string, cb: (payload: T) => void): Promise<UnlistenFn> {
  return listen<T>(`module://${id}`, (e) => cb(e.payload));
}
