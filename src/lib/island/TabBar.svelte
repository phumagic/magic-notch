<script lang="ts">
  import type { ModuleView } from "../../modules/types";
  let { tabs, active, onselect }: { tabs: ModuleView[]; active: string; onselect: (id: string) => void } = $props();
</script>

<nav>
  {#each tabs as t (t.id)}
    <button class:active={t.id === active} title={t.label} aria-label={t.label} onclick={() => onselect(t.id)}>
      <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d={t.icon} /></svg>
    </button>
  {/each}
</nav>

<style>
  nav { display: flex; gap: 4px; justify-content: center; padding: 6px 0; }
  button { width: 36px; height: 28px; border-radius: 10px; display: grid; place-items: center; color: var(--text-dim); transition: background .15s, color .15s; }
  button:hover { background: var(--card-hover); color: var(--text); }
  button.active { background: var(--card); color: var(--text); }
</style>
