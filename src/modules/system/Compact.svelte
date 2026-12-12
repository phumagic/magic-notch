<script lang="ts">
  let { data, side }: { data: any; side: "left" | "right" } = $props();
  const icon = $derived(
    data?.kind === "charging" ? "⚡" : data?.kind === "unplugged" ? "🔌" : "🪫",
  );
  const warn = $derived(data?.kind === "low" || data?.kind === "critical");
</script>

{#if side === "left"}
  <span class="i">{icon}</span>
{:else}
  <span class="p" class:warn>{data?.percent ?? "--"}%</span>
{/if}

<style>
  .p { font-variant-numeric: tabular-nums; font-weight: 600; }
  .p.warn { color: var(--danger); }
</style>
