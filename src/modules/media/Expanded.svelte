<script lang="ts">
  import { onMount } from "svelte";
  import { cmd } from "$lib/module-bus";
  import { media, startMedia, artworkFor, appIconFor } from "./store.svelte";

  startMedia();

  const now = $derived(media.now);
  const art = $derived(artworkFor(now?.artwork_hash));
  const icon = $derived(appIconFor(now?.app_bundle));

  // Local clock tick (only while playing with a known duration) to extrapolate position.
  let tick = $state(Date.now());
  onMount(() => {
    const t = setInterval(() => { if (now?.playing) tick = Date.now(); }, 250);
    return () => clearInterval(t);
  });

  // While dragging, the slider overrides the extrapolated position.
  let dragMs = $state<number | null>(null);
  const pos = $derived.by(() => {
    if (!now) return 0;
    if (dragMs !== null) return dragMs;
    const p = now.elapsed_ms + (now.playing ? (tick - now.ts_ms) * now.rate : 0);
    return Math.max(0, Math.min(p, now.duration_ms ?? p));
  });

  function fmt(ms: number) {
    const s = Math.floor(ms / 1000);
    return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
  }
  const run = (name: string) => cmd("media", name).catch(() => {});
  function commitSeek() {
    if (dragMs === null) return;
    const ms = dragMs;
    dragMs = null;
    cmd("media", "seek", { ms: Math.round(ms) }).catch(() => {});
  }
</script>

{#if !now}
  <div class="empty dim">Không có nhạc đang phát</div>
{:else}
  <div class="media">
    <div class="art">
      {#if art}<img src={art} alt="" />{:else}<span class="ph">♪</span>{/if}
    </div>
    <div class="info">
      <div class="head">
        <div class="meta">
          <div class="title">{now.title}</div>
          <div class="artist dim">{now.artist || now.album}</div>
        </div>
        {#if icon}<img class="app" src={icon} alt="" />{/if}
      </div>

      {#if now.duration_ms}
        <div class="progress">
          <span class="time dim">{fmt(pos)}</span>
          <input
            type="range"
            min="0"
            max={now.duration_ms}
            step="1000"
            value={pos}
            aria-label="Tua bài"
            style:--p="{(pos / now.duration_ms) * 100}%"
            oninput={(e) => (dragMs = +e.currentTarget.value)}
            onchange={commitSeek}
          />
          <span class="time dim">-{fmt(now.duration_ms - pos)}</span>
        </div>
      {:else}
        <div class="live dim">Đang phát trực tiếp</div>
      {/if}

      <div class="controls">
        <button aria-label="Bài trước" onclick={() => run("prev")}>
          <svg viewBox="0 0 24 24"><path d="M6 5v14M19 5L9 12l10 7z" /></svg>
        </button>
        <button class="play" aria-label={now.playing ? "Tạm dừng" : "Phát"} onclick={() => run("toggle")}>
          {#if now.playing}
            <svg viewBox="0 0 24 24"><path d="M8 5v14M16 5v14" /></svg>
          {:else}
            <svg viewBox="0 0 24 24"><path d="M7 4l13 8-13 8z" /></svg>
          {/if}
        </button>
        <button aria-label="Bài tiếp" onclick={() => run("next")}>
          <svg viewBox="0 0 24 24"><path d="M18 5v14M5 5l10 7-10 7z" /></svg>
        </button>
      </div>
      {#if media.fallback}<div class="note dim">Chế độ dự phòng (AppleScript, chỉ Music/Spotify)</div>{/if}
    </div>
  </div>
{/if}

<style>
  .empty { display: grid; place-items: center; height: 100%; }
  .media { display: flex; gap: var(--space-4); height: 100%; align-items: center; }
  .art { width: 140px; height: 140px; display: grid; place-items: center; flex: none; }
  .art img { max-width: 140px; max-height: 140px; width: auto; height: auto; border-radius: var(--radius-card); object-fit: contain; display: block; }
  .art .ph { width: 140px; height: 140px; border-radius: var(--radius-card); }
  .art .ph { display: grid; place-items: center; background: var(--card); color: var(--text-dim); font-size: 40px; }
  .info { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: var(--space-3); }
  .head { display: flex; align-items: flex-start; gap: var(--space-2); }
  .meta { flex: 1; min-width: 0; }
  .title { font-size: 17px; font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .artist { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .app { width: 24px; height: 24px; flex: none; }
  .progress { display: flex; align-items: center; gap: var(--space-2); }
  .time { font-size: 11px; font-variant-numeric: tabular-nums; min-width: 34px; }
  .time:last-child { text-align: right; }
  .live { font-size: 12px; }
  input[type="range"] {
    flex: 1; height: 4px; appearance: none; -webkit-appearance: none; border-radius: 2px; cursor: pointer;
    background: linear-gradient(to right, var(--text) var(--p), #3a3a46 var(--p));
  }
  input[type="range"]::-webkit-slider-thumb { -webkit-appearance: none; width: 10px; height: 10px; border-radius: 50%; background: var(--text); }
  .controls { display: flex; align-items: center; justify-content: center; gap: var(--space-5); }
  .controls button { width: 36px; height: 36px; border-radius: 50%; display: grid; place-items: center; }
  .controls button:hover { background: var(--card-hover); }
  .controls svg { width: 20px; height: 20px; fill: currentColor; stroke: currentColor; stroke-width: 2; stroke-linejoin: round; stroke-linecap: round; }
  .controls .play { width: 44px; height: 44px; background: var(--card); }
  .note { font-size: 11px; text-align: center; }
</style>
