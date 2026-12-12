<script lang="ts">
  import { cmd } from "$lib/module-bus";
  import { fmtBytes } from "./format";

  let { data, side }: { data: any; side: "left" | "right" } = $props();
  const kind = $derived<string>(data?.kind ?? "");
  const name = $derived(String(data?.name ?? ""));
  const short = $derived(name.length > 16 ? name.slice(0, 15) + "…" : name);

  function reveal(e: MouseEvent) {
    e.stopPropagation();
    cmd("indicators", "reveal", { name }).catch(() => {});
  }
</script>

{#if kind === "input"}
  {#if side === "left"}<span class="dim">Bộ gõ</span>{:else}<span class="badge">{data.label}</span>{/if}
{:else if kind === "caps"}
  {#if side === "left"}<span class="dot caps" aria-label="Caps Lock"></span>{:else}<span class="dim small">⇪</span>{/if}
{:else if kind === "av"}
  {#if side === "left"}
    <span class="dots">
      {#if data.mic}<span class="dot mic" title="Micro đang bật"></span>{/if}
      {#if data.cam}<span class="dot cam" title="Camera đang bật"></span>{/if}
    </span>
  {:else}
    <span class="dim small">{data.mic && data.cam ? "Mic · Cam" : data.mic ? "Micro" : "Camera"}</span>
  {/if}
{:else if kind === "download"}
  {#if side === "left"}
    <span class="name">↓ {short}</span>
  {:else}
    <span class="num">{data.percent != null ? `${data.percent}%` : fmtBytes(data.bytes ?? 0)}{data.count > 1 ? ` +${data.count - 1}` : ""}</span>
  {/if}
{:else if kind === "download-done"}
  {#if side === "left"}
    <span class="ok">✓ Đã tải xong</span>
  {:else}
    <button class="name link" onclick={reveal} title="Hiện trong Finder">{short}</button>
  {/if}
{/if}

<style>
  .dim { color: var(--text-dim); }
  .small { font-size: 12px; }
  .badge { font-weight: 700; font-size: 12px; padding: 1px 6px; border-radius: 6px; background: var(--card-hover); }
  .dots { display: inline-flex; gap: 4px; }
  .dot { display: inline-block; width: 8px; height: 8px; border-radius: 50%; }
  .dot.caps { width: 6px; height: 6px; background: var(--text); }
  .dot.mic { background: var(--warn); }
  .dot.cam { background: var(--ok); }
  .name { font-weight: 600; max-width: 150px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .num { font-variant-numeric: tabular-nums; color: var(--text-dim); }
  .ok { color: var(--ok); font-weight: 600; }
  .link { all: unset; cursor: pointer; font-weight: 600; max-width: 150px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-family: var(--font); }
</style>
