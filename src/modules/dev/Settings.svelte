<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { cmd } from "$lib/module-bus";

  type HookStatus = {
    path: string; installed_events: string[]; missing_events: string[];
    installed_port: number | null; stale: boolean; error: string | null;
  };
  type Preview = { path: string; exists: boolean; lines: string[] };

  let settings = $state<Record<string, any>>({});
  let port = $state(47821);
  let terminal = $state("com.apple.Terminal");
  let status = $state<{ port: number; hooks: HookStatus } | null>(null);
  let preview = $state<Preview | null>(null);
  let msg = $state("");
  let busy = $state(false);

  async function loadStatus() {
    try { status = await cmd("dev", "status"); } catch (e) { status = null; msg = String(e); }
  }

  async function saveSettings() {
    busy = true; msg = "";
    try {
      // Merge so the hook token stored in the same object is preserved.
      await invoke("module_set_settings", { id: "dev", settings: { ...settings, port, terminal_bundle_id: terminal } });
      settings = { ...settings, port, terminal_bundle_id: terminal };
      msg = "Đã lưu. Nếu đổi cổng, hãy cài lại hook.";
      setTimeout(loadStatus, 600);
    } catch (e) { msg = String(e); }
    busy = false;
  }

  async function showPreview() {
    msg = "";
    try { preview = await cmd<Preview>("dev", "hooks_preview"); } catch (e) { msg = String(e); }
  }

  async function confirmInstall() {
    busy = true;
    try {
      const r = await cmd<{ backup: string | null }>("dev", "hooks_install", { confirm: true });
      msg = r.backup ? `Đã cài hook. Bản sao lưu: ${r.backup}` : "Đã cài hook.";
      preview = null;
    } catch (e) { msg = String(e); }
    busy = false;
    loadStatus();
  }

  async function uninstall() {
    busy = true;
    try {
      const r = await cmd<{ removed: number }>("dev", "hooks_uninstall");
      msg = `Đã gỡ ${r.removed} mục hook.`;
    } catch (e) { msg = String(e); }
    busy = false;
    loadStatus();
  }

  onMount(async () => {
    try {
      const list = await invoke<{ id: string; settings: any }[]>("module_list");
      settings = list.find((m) => m.id === "dev")?.settings ?? {};
      port = settings.port ?? 47821;
      terminal = settings.terminal_bundle_id ?? "com.apple.Terminal";
    } catch {}
    loadStatus();
  });
</script>

<div class="s">
  <label>Cổng <input type="number" min="1024" max="65535" bind:value={port} /></label>
  <label>Terminal (bundle id) <input type="text" bind:value={terminal} /></label>
  <button onclick={saveSettings} disabled={busy}>Lưu</button>

  <div class="box">
    {#if status?.hooks.error}
      <div class="err">{status.hooks.error}</div>
    {:else if status}
      <div>
        Hook Claude Code:
        <b>{status.hooks.installed_events.length ? `đã cài (${status.hooks.installed_events.length} sự kiện)` : "chưa cài"}</b>
        · Island đang nghe cổng {status.port}
      </div>
      {#if status.hooks.stale}
        <div class="warn">Hook đã cài không khớp cổng/token hiện tại (cổng {status.hooks.installed_port}). Hãy cài lại.</div>
      {/if}
    {:else}
      <div class="dim">Module Dev chưa chạy. Hãy bật module trước.</div>
    {/if}
    <div class="row">
      <button onclick={showPreview} disabled={busy || !status}>Cài hook…</button>
      <button onclick={uninstall} disabled={busy || !status?.hooks.installed_events.length}>Gỡ hook</button>
    </div>
  </div>

  {#if preview}
    <div class="box">
      <div>Sẽ sửa <code>{preview.path}</code> (có sao lưu trước khi ghi):</div>
      {#if preview.lines.length}
        <pre>{preview.lines.join("\n")}</pre>
      {:else}
        <div class="dim">Không có thay đổi, hook đã được cài.</div>
      {/if}
      <div class="row">
        <button onclick={confirmInstall} disabled={busy || !preview.lines.length}>Xác nhận cài</button>
        <button onclick={() => (preview = null)}>Hủy</button>
      </div>
    </div>
  {/if}

  {#if msg}<div class="dim">{msg}</div>{/if}
  <div class="dim small">Nếu Claude Code chặn hook (allowedHttpHookUrls), thêm http://127.0.0.1:{port}/claude/hook vào danh sách cho phép.</div>
</div>

<style>
  .s { display: flex; flex-direction: column; gap: var(--space-3); font-family: var(--font); color: var(--text); }
  label { display: flex; flex-direction: column; gap: var(--space-1); font-size: 13px; }
  input { background: var(--card); color: var(--text); border: 1px solid var(--card-hover); border-radius: 8px; padding: 6px 8px; }
  button { background: var(--card-hover); color: var(--text); border: 0; border-radius: 8px; padding: 6px 12px; cursor: pointer; }
  button:disabled { opacity: 0.5; cursor: default; }
  .box { background: var(--card); border-radius: var(--radius-card); padding: var(--space-3); display: flex; flex-direction: column; gap: var(--space-2); }
  .row { display: flex; gap: var(--space-2); }
  pre { margin: 0; font-size: 11px; white-space: pre-wrap; word-break: break-all; }
  .warn { color: var(--warn); }
  .err { color: var(--danger); }
  .small { font-size: 11px; }
</style>
