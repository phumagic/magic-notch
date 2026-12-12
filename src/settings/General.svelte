<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { enable, disable, isEnabled } from "@tauri-apps/plugin-autostart";
  import { onMount } from "svelte";
  import { t } from "./i18n/index.svelte";
  import { cfg, saveIsland, load } from "./store.svelte";
  import Row from "./Row.svelte";
  import Toggle from "./Toggle.svelte";

  let autostart = $state(false);
  let msg = $state("");
  let fileInput = $state<HTMLInputElement>();

  onMount(async () => { autostart = await isEnabled().catch(() => false); });

  async function setAutostart(v: boolean) {
    autostart = v;
    try { v ? await enable() : await disable(); } catch { autostart = !v; }
    await saveIsland({ launch_at_login: v });
  }
  async function doExport() { msg = (await invoke<string>("config_export_file")) && t("general.exported"); }
  async function doImport(e: Event) {
    const f = (e.target as HTMLInputElement).files?.[0];
    if (!f) return;
    try { await invoke("config_import", { json: await f.text() }); await load(); msg = t("general.imported"); }
    catch (err) { msg = String(err); }
    if (fileInput) fileInput.value = "";
  }
  async function doReset() {
    if (!confirm(t("general.reset.confirm"))) return;
    await invoke("config_reset"); await load();
  }
</script>

{#if cfg.island}
  <div class="card">
    <Row label={t("general.launch")}><Toggle checked={autostart} onchange={setAutostart} label={t("general.launch")} /></Row>
    <Row label={t("general.screen")}>
      <select value={cfg.island.screen} onchange={(e) => saveIsland({ screen: e.currentTarget.value })}>
        <option value="notch">{t("general.screen.notch")}</option>
        <option value="main">{t("general.screen.main")}</option>
        <option value="follow">{t("general.screen.follow")}</option>
      </select>
    </Row>
    <Row label={t("general.hover")}><Toggle checked={cfg.island.hover_open} onchange={(v) => saveIsland({ hover_open: v })} label={t("general.hover")} /></Row>
    <Row label={t("general.fullscreen")}><Toggle checked={cfg.island.hide_in_fullscreen} onchange={(v) => saveIsland({ hide_in_fullscreen: v })} label={t("general.fullscreen")} /></Row>
    <Row label={t("general.dnd")}><Toggle checked={cfg.island.dnd} onchange={(v) => saveIsland({ dnd: v })} label={t("general.dnd")} /></Row>
  </div>

  <h3>{t("general.config")}</h3>
  <div class="card">
    <Row label={t("general.config")}>
      <button class="btn" onclick={doExport}>{t("general.export")}</button>
      <button class="btn" onclick={() => fileInput?.click()}>{t("general.import")}</button>
      <button class="btn danger" onclick={doReset}>{t("general.reset")}</button>
      <input bind:this={fileInput} type="file" accept="application/json,.json" hidden onchange={doImport} />
    </Row>
  </div>
  {#if msg}<p class="msg">{msg}</p>{/if}
{/if}

<style>
  select { padding: 6px 10px; border-radius: 8px; background: var(--s-bg); color: var(--s-text); border: 1px solid var(--s-line); }
  h3 { margin: 24px 0 8px; font-size: 13px; color: var(--s-dim); font-weight: 600; }
  .msg { margin-top: 10px; color: var(--s-dim); font-size: 12px; }
</style>
