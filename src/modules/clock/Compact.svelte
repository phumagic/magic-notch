<script lang="ts">
  let { data, side }: { data: any; side: "left" | "right" } = $props();
</script>

{#if side === "right"}<span class="t">{data?.time ?? ""}</span>{/if}

<style>
  .t { font-variant-numeric: tabular-nums; font-weight: 600; }
</style>
