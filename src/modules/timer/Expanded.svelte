<script lang="ts">
  import { onMount } from "svelte";
  import { cmd, onModule } from "$lib/module-bus";

  type Snap = {
    mode: "pomodoro" | "countdown" | "stopwatch";
    phase: "work" | "break" | "longbreak";
    status: "idle" | "running" | "paused";
    value_ms: number;
    total_ms: number;
    text: string;
    completed_work: number;
  };
  let s = $state<Snap | null>(null);
  let minutes = $state(10);

  onMount(() => {
    cmd<Snap>("timer", "state").then((v) => (s = v)).catch(() => {});
    const p = onModule<Snap>("timer", (v) => (s = v));
    return () => { p.then((un) => un()); };
  });

  const run = (name: string, args?: unknown) => cmd<Snap>("timer", name, args).then((v) => (s = v)).catch(() => {});
  const setMode = (mode: string) => run("set_mode", { mode, minutes });
  const pct = $derived(s && s.mode !== "stopwatch" && s.total_ms ? Math.min(1, Math.max(0, s.value_ms / s.total_ms)) : 1);
  const R = 52;
  const C = 2 * Math.PI * R;
  const phaseLabel = $derived(s?.mode !== "pomodoro" ? "" : s.phase === "work" ? "Tập trung" : s.phase === "break" ? "Nghỉ ngắn" : "Nghỉ dài");
  const modes = [
    { id: "pomodoro", label: "Pomodoro" },
    { id: "countdown", label: "Đếm ngược" },
    { id: "stopwatch", label: "Bấm giờ" },
  ];
</script>

{#if s}
  <div class="wrap">
    <div class="tabs">
      {#each modes as m}
        <button class="tab" class:on={s.mode === m.id} onclick={() => setMode(m.id)}>{m.label}</button>
      {/each}
    </div>
    <div class="body">
      <div class="dial">
        <svg width="100%" height="100%" viewBox="0 0 130 130">
          <circle cx="65" cy="65" r={R} class="track" />
          <circle cx="65" cy="65" r={R} class="ring" class:brk={s.phase !== "work" && s.mode === "pomodoro"} stroke-dasharray={C} stroke-dashoffset={C * (1 - pct)} transform="rotate(-90 65 65)" />
        </svg>
        <div class="center">
          <div class="time">{s.text}</div>
          <div class="dim">{phaseLabel}</div>
        </div>
      </div>
      <div class="side">
        {#if s.mode === "countdown" && s.status === "idle"}
          <label class="dim">Số phút
            <input type="number" min="1" max="600" bind:value={minutes} onchange={() => setMode("countdown")} />
          </label>
        {/if}
        {#if s.mode === "pomodoro"}
          <div class="dim">Đã hoàn thành: {s.completed_work} phiên</div>
        {/if}
        <div class="btns">
          <button class="primary" onclick={() => run("toggle")}>{s.status === "running" ? "Tạm dừng" : s.status === "paused" ? "Tiếp tục" : "Bắt đầu"}</button>
          <button onclick={() => run("reset")}>Đặt lại</button>
          {#if s.mode === "pomodoro"}<button onclick={() => run("skip")}>Bỏ qua</button>{/if}
        </div>
      </div>
    </div>
  </div>
{/if}

<style>
  .wrap { display: flex; flex-direction: column; gap: var(--space-2); height: 100%; min-height: 0; }
  .tabs { display: flex; gap: var(--space-2); }
  .tab, button { background: var(--card); color: var(--text); border: 0; border-radius: 999px; padding: 6px 14px; font: inherit; cursor: pointer; }
  .tab:hover, button:hover { background: var(--card-hover); }
  .tab.on { background: var(--accent); }
  .body { display: flex; align-items: center; gap: var(--space-5); flex: 1; min-height: 0; justify-content: center; }
  .dial { position: relative; height: 100%; max-height: 104px; aspect-ratio: 1; flex: none; }
  .center { position: absolute; inset: 0; display: grid; place-content: center; text-align: center; }
  .time { font-size: 22px; font-weight: 700; font-variant-numeric: tabular-nums; }
  .track { fill: none; stroke: var(--card); stroke-width: 8; }
  .ring { fill: none; stroke: var(--danger); stroke-width: 8; stroke-linecap: round; transition: stroke-dashoffset 1s linear; }
  .ring.brk { stroke: var(--ok); }
  .side { display: flex; flex-direction: column; gap: var(--space-3); }
  .btns { display: flex; gap: var(--space-2); flex-wrap: wrap; }
  .primary { background: var(--accent); }
  input { width: 64px; margin-left: var(--space-2); background: var(--card); color: var(--text); border: 0; border-radius: 8px; padding: 4px 8px; font: inherit; }
</style>
