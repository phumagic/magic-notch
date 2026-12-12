<script lang="ts">
  import { onMount } from "svelte";
  import { cmd, onModule } from "$lib/module-bus";

  type Ev = { id: string; title: string; start_ms: number; end_ms: number; all_day: boolean; location: string | null; link: string | null };
  type Snap = { permission: "unknown" | "granted" | "undetermined" | "denied"; events: Ev[]; now_ms: number };
  let s = $state<Snap>({ permission: "unknown", events: [], now_ms: Date.now() });

  onMount(() => {
    cmd<Snap>("calendar", "events").then((v) => (s = v)).catch(() => {});
    const p = onModule<Snap>("calendar", (v) => (s = v));
    return () => { p.then((un) => un()); };
  });

  const fmt = (ms: number) => new Date(ms).toLocaleTimeString("vi-VN", { hour: "2-digit", minute: "2-digit" });
  const mins = (ms: number) => Math.ceil((ms - s.now_ms) / 60000);
  const rel = (e: Ev) => {
    const m = mins(e.start_ms);
    if (m <= 0) return "đang diễn ra";
    if (m < 60) return `sau ${m} phút`;
    return `sau ${Math.floor(m / 60)} giờ ${m % 60} phút`;
  };
  const openLink = (url: string) => cmd("calendar", "open_url", { url }).catch(() => {});
  const openSettings = () => cmd("calendar", "open_settings").catch(() => {});
</script>

{#if s.permission === "denied"}
  <div class="empty">
    <div>Chưa có quyền truy cập Lịch.</div>
    <div class="dim">Mở Cài đặt hệ thống &gt; Quyền riêng tư &amp; Bảo mật &gt; Lịch rồi bật cho Dynamic Island.</div>
    <button onclick={openSettings}>Mở Cài đặt hệ thống</button>
  </div>
{:else if s.permission !== "granted"}
  <div class="empty dim">Đang chờ cấp quyền truy cập Lịch…</div>
{:else if s.events.length === 0}
  <div class="empty dim">Không có sự kiện nào trong 24 giờ tới.</div>
{:else}
  <ul>
    {#each s.events as e (e.id + e.start_ms)}
      <li class="card">
        <div class="time">{e.all_day ? "Cả ngày" : fmt(e.start_ms)}</div>
        <div class="info">
          <div class="name">{e.title}</div>
          <div class="dim">{e.all_day ? "" : rel(e)}{e.location && !e.link ? ` · ${e.location}` : ""}</div>
        </div>
        {#if e.link}<button class="join" onclick={() => openLink(e.link!)}>Tham gia</button>{/if}
      </li>
    {/each}
  </ul>
{/if}

<style>
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--space-2); overflow-y: auto; max-height: 100%; }
  li { display: flex; align-items: center; gap: var(--space-3); padding: var(--space-2) var(--space-3); }
  .time { font-variant-numeric: tabular-nums; font-weight: 600; min-width: 56px; }
  .info { flex: 1; min-width: 0; }
  .name { font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .empty { display: grid; place-content: center; justify-items: center; gap: var(--space-2); height: 100%; text-align: center; }
  button { background: var(--card-hover); color: var(--text); border: 0; border-radius: 999px; padding: 6px 14px; font: inherit; cursor: pointer; }
  .join { background: var(--accent); }
</style>
