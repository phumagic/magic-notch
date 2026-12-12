<script lang="ts">
  import { t } from "./i18n/index.svelte";
  import { cfg, saveIsland } from "./store.svelte";
  import Row from "./Row.svelte";
  import ShortcutRecorder from "./ShortcutRecorder.svelte";
  let err = $state("");
</script>

{#if cfg.island}
  <div class="card">
    <Row label={t("shortcuts.toggle")} hint={t("shortcuts.hint")}>
      <ShortcutRecorder value={cfg.island.shortcut} onchange={async (v) => { err = ""; try { await saveIsland({ shortcut: v }); } catch (e) { err = String(e); } }} />
    </Row>
  </div>
  {#if err}<p class="err">{err}</p>{/if}
{/if}

<style>.err { margin-top: 8px; color: var(--danger); font-size: 12px; }</style>
