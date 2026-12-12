<script lang="ts">
  import { onMount } from "svelte";
  import { cmd, onModule } from "$lib/module-bus";
  import { fmtBytes } from "./format";

  type Progress = { name: string; bytes: number; percent: number | null };
  type State = {
    input: { id: string; name: string; label: string } | null;
    caps: boolean; mic: boolean; cam: boolean; downloads: Progress[];
  };

  let s = $state<State | null>(null);

  onMount(() => {
    cmd<State>("indicators", "state").then((v) => (s ??= v)).catch(() => {});
    const p = onModule<State>("indicators", (v) => (s = v));
    return () => { p.then((un) => un()); };
  });
</script>

<div class="ind">
  {#if s}
    <div class="row">
      <div class="card cell"><span class="dim">Bộ gõ</span><b>{s.input ? `${s.input.label} · ${s.input.name}` : "—"}</b></div>
      <div class="card cell"><span class="dim">Caps Lock</span><b>{s.caps ? "Bật" : "Tắt"}</b></div>
      <div class="card cell"><span class="dim">Micro</span><b class:warn={s.mic}>{s.mic ? "Đang dùng" : "Không"}</b></div>
      <div class="card cell"><span class="dim">Camera</span><b class:ok={s.cam}>{s.cam ? "Đang dùng" : "Không"}</b></div>
    </div>
    <div class="card dl">
      {#if s.downloads.length}
        {#each s.downloads as d}
          <div class="item">
            <span class="nm">{d.name}</span>
            <span class="dim num">{d.percent != null ? `${d.percent}%` : fmtBytes(d.bytes)}</span>
          </div>
        {/each}
      {:else}
        <span class="dim">Không có tệp đang tải</span>
      {/if}
    </div>
  {:else}
    <div class="dim">Đang đọc trạng thái…</div>
  {/if}
</div>

<style>
  .ind { display: flex; flex-direction: column; gap: var(--space-2); height: 100%; justify-content: center; }
  .row { display: grid; grid-template-columns: repeat(4, 1fr); gap: var(--space-2); }
  .cell { display: flex; flex-direction: column; gap: 2px; padding: var(--space-2) var(--space-3); min-width: 0; }
  .cell b { font-size: 13px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .dim { color: var(--text-dim); font-size: 12px; }
  .warn { color: var(--warn); }
  .ok { color: var(--ok); }
  .dl { padding: var(--space-2) var(--space-3); display: flex; flex-direction: column; gap: 4px; max-height: 70px; overflow: auto; }
  .item { display: flex; justify-content: space-between; gap: var(--space-2); }
  .nm { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .num { font-variant-numeric: tabular-nums; }
</style>
