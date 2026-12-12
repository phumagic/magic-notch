<script lang="ts">
  let { label, hint, children }: { label: string; hint?: string; children?: import("svelte").Snippet } = $props();
</script>

<div class="row">
  <div><div class="l">{label}</div>{#if hint}<div class="h">{hint}</div>{/if}</div>
  <div class="c">{@render children?.()}</div>
</div>

<style>
  .row { display: flex; align-items: center; justify-content: space-between; gap: 16px; padding: 12px 16px; border-bottom: 1px solid var(--s-line); }
  .row:last-child { border-bottom: 0; }
  .l { font-size: 14px; } .h { font-size: 12px; color: var(--s-dim); margin-top: 2px; }
  .c { display: flex; align-items: center; gap: 8px; }
</style>
