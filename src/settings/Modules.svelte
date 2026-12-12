<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { t } from "./i18n/index.svelte";
  import { cfg, setModuleEnabled, reorder } from "./store.svelte";
  import { viewById } from "../modules";
  import Toggle from "./Toggle.svelte";

  let dragging = $state<string | null>(null);
  let open = $state<string | null>(null);

  const PERM_PANE: Record<string, string> = {
    Calendar: "Privacy_Calendars",
    Automation: "Privacy_Automation",
    Accessibility: "Privacy_Accessibility",
  };

  function drop(targetId: string) {
    if (!dragging || dragging === targetId) return;
    const ids = cfg.modules.map((m) => m.id);
    ids.splice(ids.indexOf(dragging), 1);
    ids.splice(ids.indexOf(targetId), 0, dragging);
    dragging = null;
    reorder(ids);
  }
</script>

<p class="hint">{t("modules.hint")}</p>
<div class="card list">
  {#each cfg.modules as m (m.id)}
    {@const view = viewById(m.id)}
    {@const Settings = view?.Settings}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="item" draggable="true" class:drag={dragging === m.id}
      ondragstart={() => (dragging = m.id)} ondragover={(e) => e.preventDefault()} ondrop={() => drop(m.id)} ondragend={() => (dragging = null)}>
      <div class="head">
        <span class="grip">⋮⋮</span>
        {#if view}<svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d={view.icon} /></svg>{/if}
        <span class="name">{view?.label ?? m.label}</span>
        {#each m.permissions as p}
          <button class="perm" title={t("modules.openperm")}
            onclick={() => PERM_PANE[p] && openUrl(`x-apple.systempreferences:com.apple.preference.security?${PERM_PANE[p]}`)}>
            {t("modules.perm")}: {t(`perm.${p}`)}
          </button>
        {/each}
        <span class="sp"></span>
        {#if Settings && m.enabled}<button class="btn" onclick={() => (open = open === m.id ? null : m.id)}>{t("modules.settings")}</button>{/if}
        <Toggle checked={m.enabled} onchange={(v) => setModuleEnabled(m.id, v)} label={m.label} />
      </div>
      {#if Settings && open === m.id && m.enabled}
        <div class="body"><Settings /></div>
      {/if}
    </div>
  {/each}
</div>

<style>
  .hint { color: var(--s-dim); font-size: 12px; margin-bottom: 8px; }
  .item { border-bottom: 1px solid var(--s-line); }
  .item:last-child { border-bottom: 0; }
  .item.drag { opacity: .4; }
  .head { display: flex; align-items: center; gap: 10px; padding: 12px 16px; }
  .grip { color: var(--s-dim); cursor: grab; letter-spacing: -2px; }
  .name { font-size: 14px; }
  .sp { flex: 1; }
  .perm { font-size: 11px; padding: 2px 8px; border-radius: 999px; background: color-mix(in srgb, var(--warn) 18%, transparent); color: var(--warn); }
  .body { padding: 4px 16px 16px 44px; }
</style>
