<script lang="ts">
  import { onMount } from "svelte";
  import { cmd, onModule } from "$lib/module-bus";
  import Ring from "./Ring.svelte";

  type Stats = {
    cpu: number; mem_pct: number; mem_used: number; mem_total: number;
    net_down: number; net_up: number; disk_pct: number; disk_used: number; disk_total: number;
  };
  type Battery = { percent: number; plugged: boolean; minutes_left: number | null };
  type Snap = { stats: Stats | null; battery: Battery | null };

  let snap = $state<Snap>({ stats: null, battery: null });

  const gb = (b: number) => (b / 1024 ** 3).toFixed(b >= 10 * 1024 ** 3 ? 0 : 1);
  const speed = (b: number) =>
    b >= 1024 ** 2 ? `${(b / 1024 ** 2).toFixed(1)} MB/s` : `${Math.round(b / 1024)} KB/s`;
  // Map throughput to 0..100 on a log-ish scale (1 MB/s = 50%, 100 MB/s = 100%).
  const netPct = (b: number) => Math.min(100, (Math.log10(1 + b / 1024) / Math.log10(1 + 100 * 1024)) * 100);
  const mins = (m: number) => `${Math.floor(m / 60)}g ${m % 60}p`;

  onMount(() => {
    cmd("system", "visibility", { visible: true }).catch(() => {});
    cmd<Snap>("system", "snapshot").then((v) => (snap = v)).catch(() => {});
    const p = onModule<Snap>("system", (v) => (snap = v));
    return () => {
      cmd("system", "visibility", { visible: false }).catch(() => {});
      p.then((un) => un());
    };
  });

  const s = $derived(snap.stats);
  const b = $derived(snap.battery);
</script>

<div class="sys">
  {#if s}
    <div class="rings">
      <Ring value={s.cpu} label="CPU" text="{Math.round(s.cpu)}%" />
      <Ring value={s.mem_pct} label="RAM {gb(s.mem_used)}/{gb(s.mem_total)} GB" text="{Math.round(s.mem_pct)}%" />
      <Ring value={netPct(s.net_down + s.net_up)} label="↓ {speed(s.net_down)}" text="Mạng" />
      <Ring value={s.disk_pct} label="Ổ đĩa {gb(s.disk_used)}/{gb(s.disk_total)} GB" text="{Math.round(s.disk_pct)}%" />
    </div>
  {:else}
    <div class="dim">Đang đọc dữ liệu…</div>
  {/if}
  {#if b}
    <div class="bat card">
      <span>{b.plugged ? "⚡ Đang sạc" : "🔋 Pin"} {b.percent}%</span>
      <span class="dim">
        {#if b.minutes_left != null}{b.plugged ? "Đầy sau" : "Còn"} {mins(b.minutes_left)}{:else if b.plugged}Đã cắm sạc{/if}
      </span>
    </div>
  {/if}
</div>

<style>
  .sys { display: flex; flex-direction: column; gap: var(--space-3); height: 100%; justify-content: center; }
  .rings { display: flex; justify-content: space-around; align-items: flex-start; }
  .bat { display: flex; justify-content: space-between; padding: var(--space-2) var(--space-3); }
</style>
