<script lang="ts">
  import { artworkFor, startMedia } from "./store.svelte";

  let { data, side }: { data: any; side: "left" | "right" } = $props();
  startMedia();
  const art = $derived(artworkFor(data?.artwork_hash));
</script>

{#if side === "left"}
  <div class="left">
    {#if art}<img src={art} alt="" />{:else}<span class="ph">♪</span>{/if}
    <span class="title">{data?.title ?? ""}</span>
  </div>
{:else}
  <div class="bars" class:on={data?.playing} aria-hidden="true">
    <i></i><i></i><i></i><i></i>
  </div>
{/if}

<style>
  .left { display: flex; align-items: center; gap: 6px; min-width: 0; }
  img, .ph { width: 22px; height: 22px; border-radius: 6px; flex: none; object-fit: cover; }
  .ph { display: grid; place-items: center; background: var(--card); color: var(--text-dim); font-size: 12px; }
  .title { max-width: 90px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 11px; color: var(--text-dim); }
  .bars { display: flex; align-items: center; gap: 2px; height: 16px; }
  .bars i { display: block; width: 3px; height: 4px; border-radius: 2px; background: var(--accent); }
  .bars.on i { animation: bar 0.9s ease-in-out infinite; }
  .bars.on i:nth-child(2) { animation-delay: -0.3s; }
  .bars.on i:nth-child(3) { animation-delay: -0.6s; }
  .bars.on i:nth-child(4) { animation-delay: -0.15s; }
  @keyframes bar { 0%, 100% { height: 4px; } 50% { height: 16px; } }
  @media (prefers-reduced-motion: reduce) { .bars.on i { animation: none; height: 10px; } }
</style>
