<script lang="ts">
  let { data, side }: { data: any; side: "left" | "right" } = $props();
  const done = $derived(!!data?.done);
  const paused = $derived(data?.status === "paused");
  const pct = $derived(data?.total_ms && data.mode !== "stopwatch" ? Math.min(1, Math.max(0, data.value_ms / data.total_ms)) : 1);
  const R = 7;
  const C = 2 * Math.PI * R;
</script>

{#if side === "left"}
  {#if done}
    <span class="ok">&#10003;</span>
  {:else}
    <svg width="18" height="18" viewBox="0 0 18 18" class:paused>
      <circle cx="9" cy="9" r={R} class="track" />
      <circle cx="9" cy="9" r={R} class="ring" class:brk={data?.phase !== "work"} stroke-dasharray={C} stroke-dashoffset={C * (1 - pct)} transform="rotate(-90 9 9)" />
    </svg>
  {/if}
{:else}
  <span class="t" class:paused>{done ? "Hết giờ" : (data?.text ?? "")}</span>
{/if}

<style>
  .t { font-variant-numeric: tabular-nums; font-weight: 600; }
  .paused { opacity: 0.55; }
  .ok { color: var(--ok); font-weight: 700; }
  .track { fill: none; stroke: var(--card-hover); stroke-width: 2.5; }
  .ring { fill: none; stroke: var(--danger); stroke-width: 2.5; stroke-linecap: round; transition: stroke-dashoffset 1s linear; }
  .ring.brk { stroke: var(--ok); }
</style>
