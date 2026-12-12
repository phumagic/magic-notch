<script lang="ts">
  let { data, side }: { data: any; side: "left" | "right" } = $props();
  const title = $derived(String(data?.title ?? ""));
</script>

{#if side === "left"}
  <span class="title">{title.length > 14 ? title.slice(0, 13) + "…" : title}</span>
{:else}
  <span class="when">{data?.label ?? ""}</span>
{/if}

<style>
  .title { font-weight: 600; }
  .when { color: var(--warn); font-weight: 600; font-variant-numeric: tabular-nums; }
</style>
