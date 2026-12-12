<script lang="ts">
  import { onMount } from "svelte";
  import { initAppearance } from "../lib/theme/appearance";
  import { t } from "./i18n/index.svelte";
  import { load, watchModules } from "./store.svelte";
  import General from "./General.svelte";
  import Appearance from "./Appearance.svelte";
  import Modules from "./Modules.svelte";
  import Shortcuts from "./Shortcuts.svelte";
  import About from "./About.svelte";

  const TABS = [
    { id: "general", C: General },
    { id: "appearance", C: Appearance },
    { id: "modules", C: Modules },
    { id: "shortcuts", C: Shortcuts },
    { id: "about", C: About },
  ];

  let tab = $state("general");
  const Current = $derived(TABS.find((x) => x.id === tab)!.C);

  onMount(() => {
    initAppearance();
    load();
    watchModules();
  });
</script>

<div class="app">
  <nav>
    {#each TABS as x}
      <button class:on={tab === x.id} onclick={() => (tab = x.id)}>{t(`nav.${x.id}`)}</button>
    {/each}
  </nav>
  <main>
    <h2>{t(`nav.${tab}`)}</h2>
    <Current />
  </main>
</div>

<style>
  :global(html), :global(body) { background: var(--s-bg); color: var(--s-text); user-select: none; overflow: hidden; }
  :global(.app .card) { background: var(--s-card); border: 1px solid var(--s-line); border-radius: 12px; }
  :global(.app .btn) { padding: 5px 12px; border-radius: 8px; background: var(--s-bg); border: 1px solid var(--s-line); color: var(--s-text); font-size: 12px; }
  :global(.app .btn:hover) { border-color: var(--accent); }
  :global(.app .btn.danger) { color: var(--danger); }
  .app { display: flex; height: 100vh; background: var(--s-bg); color: var(--s-text); }
  nav { width: 170px; flex: none; background: var(--s-side); border-right: 1px solid var(--s-line); padding: 16px 10px; display: flex; flex-direction: column; gap: 2px; }
  nav button { text-align: left; padding: 8px 12px; border-radius: 8px; color: var(--s-dim); font-size: 13px; }
  nav button:hover { background: var(--s-card); }
  nav button.on { background: var(--accent); color: #fff; }
  main { flex: 1; overflow-y: auto; padding: 20px 24px 32px; }
  h2 { font-size: 18px; font-weight: 600; margin-bottom: 14px; }
</style>
