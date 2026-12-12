<script lang="ts">
  import { cmd } from "$lib/module-bus";

  let { data, side }: { data: any; side: "left" | "right" } = $props();
  const state = $derived<string>(data?.state ?? "running");
  const clickable = $derived(state === "waiting" || state === "done");

  function focus() {
    if (clickable) cmd("dev", "focus").catch(() => {});
  }
</script>

{#if side === "left"}
  <span class="dot {state}" aria-label={state}></span>
{:else}
  <button class="name" class:clickable onclick={focus} tabindex={clickable ? 0 : -1}>
    {#if state === "waiting"}Chờ duyệt · {/if}{data?.project ?? "claude"}
  </button>
{/if}

<style>
  .dot { display: inline-block; width: 10px; height: 10px; border-radius: 50%; background: var(--accent); }
  .dot.running { background: var(--accent); animation: pulse 1.1s ease-in-out infinite; }
  .dot.waiting { background: var(--warn); }
  .dot.done { background: var(--ok); }
  .dot.error { background: var(--danger); }
  .dot.paused { background: var(--text-dim); }
  .name {
    all: unset; font-weight: 600; max-width: 140px; overflow: hidden; text-overflow: ellipsis;
    white-space: nowrap; color: var(--text); font-family: var(--font);
  }
  .name.clickable { cursor: pointer; }
  @keyframes pulse { 50% { opacity: 0.35; } }
</style>
