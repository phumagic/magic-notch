<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import Toggle from "../../settings/Toggle.svelte";

  const ITEMS = [
    { key: "inputSource", label: "Bộ gõ (VI/EN)", hint: "Không bắt được EVKey/OpenKey/GoTiengViet vì chúng không phải bộ gõ hệ thống." },
    { key: "capsLock", label: "Caps Lock", hint: "Chấm nhỏ trên notch khi Caps Lock bật." },
    { key: "micCamera", label: "Micro / camera đang dùng", hint: "" },
    { key: "downloads", label: "Tiến độ tải file", hint: "Theo dõi thư mục Tải về. macOS có thể hỏi quyền lần đầu." },
  ] as const;

  let settings = $state<Record<string, boolean>>({});
  let loaded = $state(false);

  onMount(async () => {
    const list = await invoke<{ id: string; settings: any }[]>("module_list");
    const cur = list.find((m) => m.id === "indicators")?.settings ?? {};
    settings = Object.fromEntries(ITEMS.map((i) => [i.key, cur?.[i.key] !== false]));
    loaded = true;
  });

  async function set(key: string, v: boolean) {
    if (!loaded) return;
    settings = { ...settings, [key]: v };
    await invoke("module_set_settings", { id: "indicators", settings });
  }
</script>

<div class="s">
  {#each ITEMS as i}
    <div class="r">
      <div><div>{i.label}</div>{#if i.hint}<div class="hint">{i.hint}</div>{/if}</div>
      <Toggle checked={settings[i.key] ?? true} onchange={(v) => set(i.key, v)} label={i.label} />
    </div>
  {/each}
</div>

<style>
  .s { display: flex; flex-direction: column; gap: 10px; font-size: 13px; }
  .r { display: flex; justify-content: space-between; align-items: center; gap: 12px; }
  .hint { font-size: 11px; color: var(--s-dim); }
</style>
