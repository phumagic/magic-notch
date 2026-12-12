import type { ModuleView } from "./types";
import { clock } from "./clock";

/** One line per module view. Module ids must match the Rust registry. */
export const views: ModuleView[] = [clock];
export const viewById = (id: string) => views.find((v) => v.id === id);
