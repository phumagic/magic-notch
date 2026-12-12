import type { ModuleView } from "./types";
import { media } from "./media";
import { clock } from "./clock";
import { clipboard } from "./clipboard";
import { system } from "./system";
import { dev } from "./dev";
import { timer } from "./timer";
import { calendar } from "./calendar";

/** One line per module view. Module ids must match the Rust registry. */
export const views: ModuleView[] = [media, clock, system, clipboard, dev, timer, calendar];
export const viewById = (id: string) => views.find((v) => v.id === id);
