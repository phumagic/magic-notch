<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { onMount } from "svelte";
  import { t } from "./i18n/index.svelte";
  import Row from "./Row.svelte";

  // Repo placeholder until the app name/repo is finalized (see plan.md "Chốt tên app").
  const REPO = "phumagic/magic-notch";
  let info = $state({ version: "", macos: "", log_dir: "" as string | null });
  let upd = $state("");
  let newVersion = $state<string | null>(null);

  const LICENSES = [
    ["mediaremote-adapter", "BSD-3-Clause"],
    ["Tauri", "MIT / Apache-2.0"],
    ["tauri-nspanel", "MIT / Apache-2.0"],
    ["Svelte", "MIT"],
    ["sysinfo, starship-battery, rusqlite, axum, tokio", "MIT / Apache-2.0"],
  ];

  onMount(async () => { info = await invoke("app_info"); checkUpdate(); });
  let installing = $state(false);
  // No window.confirm(): WKWebView/WebView2 in Tauri drop it silently, so the click did nothing.
  // The button label already says what it does.
  async function install() {
    installing = true;
    upd = t("about.downloading");
    try {
      await invoke("install_update"); // relaunches the app on success
    } catch (e) {
      upd = String(e);
      installing = false;
    }
  }

  function report() {
    const body = encodeURIComponent(`**Version:** ${info.version}\n**macOS:** ${info.macos}\n\n**Mô tả / Description:**\n\n**Các bước / Steps:**\n\n(Đính kèm log nếu cần / attach logs if needed)`);
    openUrl(`https://github.com/${REPO}/issues/new?template=bug_report.md&body=${body}`);
  }
  async function checkUpdate() {
    upd = "…";
    try {
      const r = await invoke<string | null>("check_update");
      newVersion = r;
      upd = r ? `${t("about.updating")}: ${r}` : t("about.uptodate");
    } catch (e) { upd = String(e); }
  }
</script>

<div class="card">
  <Row label={t("about.version")}><span>{info.version}</span></Row>
  <Row label={t("about.macos")}><span>{info.macos}</span></Row>
  <Row label={t("about.update")}><button class="btn" onclick={checkUpdate}>{t("about.update")}</button>{#if upd}<span class="dim">{upd}</span>{/if}{#if newVersion}<button class="btn" disabled={installing} onclick={install}>{t("about.install")}</button>{/if}</Row>
  <Row label={t("about.report")}><button class="btn" onclick={report}>{t("about.report")}</button><button class="btn" onclick={() => invoke("open_logs_dir")}>{t("about.logs")}</button></Row>
</div>
<p class="note">{t("about.privacy")}<br />{t("about.license")}</p>
<h3>{t("about.licenses")}</h3>
<div class="card">
  {#each LICENSES as [n, l]}<Row label={n}><span class="dim">{l}</span></Row>{/each}
</div>

<style>
  .note { margin: 12px 0; color: var(--s-dim); font-size: 12px; line-height: 1.6; }
  h3 { margin: 20px 0 8px; font-size: 13px; color: var(--s-dim); font-weight: 600; }
  .dim { color: var(--s-dim); font-size: 12px; }
</style>
