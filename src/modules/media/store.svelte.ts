import { cmd, onModule } from "$lib/module-bus";

export interface NowPlaying {
  title: string;
  artist: string;
  album: string;
  app_bundle: string;
  playing: boolean;
  elapsed_ms: number;
  duration_ms: number | null;
  rate: number;
  ts_ms: number;
  artwork_hash: string | null;
}
interface Payload { now: NowPlaying | null; fallback: boolean }

/** Shared reactive media state (Compact is mounted twice, Expanded once). */
export const media = $state<Payload>({ now: null, fallback: false });

let started = false;
export function startMedia() {
  if (started) return;
  started = true;
  cmd<Payload>("media", "state").then((p) => Object.assign(media, p)).catch(() => {});
  onModule<Payload>("media", (p) => Object.assign(media, p));
}

// artwork cache: hash -> data URL (small LRU, artwork can be large)
const cache = $state<Record<string, string>>({});
const pending = new Set<string>();
const MAX_CACHED = 4;

export function artworkFor(hash: string | null | undefined): string | null {
  if (!hash) return null;
  const hit = cache[hash];
  if (hit) return hit;
  if (!pending.has(hash)) {
    pending.add(hash);
    cmd<{ hash: string; url: string } | null>("media", "artwork")
      .then((a) => {
        if (!a) return;
        const keys = Object.keys(cache);
        if (keys.length >= MAX_CACHED) delete cache[keys[0]];
        cache[a.hash] = a.url;
      })
      .catch(() => {})
      .finally(() => pending.delete(hash));
  }
  return null;
}

const icons = $state<Record<string, string | null>>({});
const iconPending = new Set<string>();
export function appIconFor(bundle: string | null | undefined): string | null {
  if (!bundle) return null;
  if (bundle in icons) return icons[bundle];
  if (!iconPending.has(bundle)) {
    iconPending.add(bundle);
    cmd<string | null>("media", "app_icon", { bundle })
      .then((u) => (icons[bundle] = u))
      .catch(() => (icons[bundle] = null))
      .finally(() => iconPending.delete(bundle));
  }
  return null;
}
