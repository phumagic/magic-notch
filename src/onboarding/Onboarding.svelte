<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { enable } from "@tauri-apps/plugin-autostart";
  import { onMount } from "svelte";
  import { initAppearance } from "../lib/theme/appearance";
  import { cfg, load, setModuleEnabled, saveIsland } from "../settings/store.svelte";
  import { viewById } from "../modules";
  import Toggle from "../settings/Toggle.svelte";

  let step = $state(0);
  let autostart = $state(true);
  const STEPS = 4;

  const PERM_PANE: Record<string, [string, string]> = {
    Calendar: ["Lịch", "Privacy_Calendars"],
    Automation: ["Automation", "Privacy_Automation"],
    Accessibility: ["Trợ năng", "Privacy_Accessibility"],
  };
  const needPerms = $derived(
    [...new Set(cfg.modules.filter((m) => m.enabled).flatMap((m) => m.permissions))].filter((p) => PERM_PANE[p]),
  );

  onMount(() => { initAppearance(); load(); });

  async function finish() {
    if (autostart) { try { await enable(); await saveIsland({ launch_at_login: true }); } catch {} }
    await invoke("onboarding_done");
  }
</script>

<div class="wrap">
  <div class="dots">{#each Array(STEPS) as _, i}<i class:on={i <= step}></i>{/each}</div>

  {#if step === 0}
    <h1>Chào mừng 👋</h1>
    <p>Island nằm ở notch (hoặc đầu màn hình nếu máy không có notch): rê chuột vào để mở, hoặc nhấn <b>⌥ Space</b>.</p>
    <p class="dim">Mã nguồn mở MIT. Không thu thập dữ liệu, không telemetry.</p>
  {:else if step === 1}
    <h1>Chọn module</h1>
    <p class="dim">Module tắt sẽ không chạy nền. Đổi lại bất cứ lúc nào trong Cài đặt.</p>
    <div class="list card">
      {#each cfg.modules as m}
        <div class="r"><span>{viewById(m.id)?.label ?? m.label}</span><Toggle checked={m.enabled} onchange={(v) => setModuleEnabled(m.id, v)} /></div>
      {/each}
    </div>
  {:else if step === 2}
    <h1>Quyền truy cập</h1>
    {#if needPerms.length === 0}
      <p class="dim">Các module đã chọn không cần quyền đặc biệt.</p>
    {:else}
      <p class="dim">macOS sẽ hỏi quyền khi module cần lần đầu. Bạn cũng có thể cấp trước:</p>
      {#each needPerms as p}
        <button class="btn perm" onclick={() => openUrl(`x-apple.systempreferences:com.apple.preference.security?${PERM_PANE[p][1]}`)}>Mở quyền {PERM_PANE[p][0]}</button>
      {/each}
    {/if}
  {:else}
    <h1>Gần xong</h1>
    <div class="r card"><span>Khởi động cùng máy</span><Toggle checked={autostart} onchange={(v) => (autostart = v)} /></div>
  {/if}

  <div class="nav">
    {#if step > 0}<button class="btn" onclick={() => step--}>Quay lại</button>{/if}
    <span class="sp"></span>
    {#if step < STEPS - 1}<button class="btn primary" onclick={() => step++}>Tiếp tục</button>
    {:else}<button class="btn primary" onclick={finish}>Bắt đầu</button>{/if}
  </div>
</div>

<style>
  :global(html), :global(body) { background: var(--s-bg); color: var(--s-text); overflow: auto; }
  :global(.card) { background: var(--s-card); border: 1px solid var(--s-line); border-radius: 12px; }
  :global(.btn) { padding: 8px 16px; border-radius: 8px; background: var(--s-card); border: 1px solid var(--s-line); color: var(--s-text); }
  :global(.btn.primary) { background: var(--accent); border-color: var(--accent); color: #fff; }
  .wrap { height: 100vh; padding: 44px 40px 28px; display: flex; flex-direction: column; gap: 14px; }
  .dots { display: flex; gap: 6px; } .dots i { width: 28px; height: 4px; border-radius: 2px; background: var(--s-line); } .dots i.on { background: var(--accent); }
  h1 { font-size: 26px; margin-top: 10px; } p { font-size: 14px; line-height: 1.6; } .dim { color: var(--s-dim); }
  .list { overflow: auto; } .r { display: flex; justify-content: space-between; align-items: center; padding: 12px 16px; }
  .list .r + .r { border-top: 1px solid var(--s-line); } .perm { align-self: flex-start; }
  .nav { margin-top: auto; display: flex; gap: 8px; } .sp { flex: 1; }
</style>
