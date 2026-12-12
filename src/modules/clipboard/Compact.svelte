<script lang="ts">
  let { data, side }: { data: any; side: "left" | "right" } = $props();
</script>

{#if data?.copied}
  {#if side === "left"}
    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="var(--ok)" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12l5 5 9-10" /></svg>
  {:else}
    <span class="t">Đã chép</span>
  {/if}
{/if}

<style>
  .t { font-size: 12px; font-weight: 600; }
</style>
