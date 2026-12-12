<script lang="ts">
  import { onMount } from "svelte";
  import { cmd, onModule } from "$lib/module-bus";

  type Kind = "text" | "link" | "image";
  interface Item {
    id: number; kind: Kind; text: string | null; truncated: boolean;
    hasImage: boolean; sourceApp: string | null; pinned: boolean; createdAt: number;
  }

  let items = $state<Item[]>([]);
  let query = $state("");
  let filter = $state<"all" | Kind>("all");
  let copiedId = $state<number | null>(null);
  let pausedUntil = $state(0);
  let now = $state(Date.now());
  let thumbs = $state<Record<number, string>>({});
  let error = $state("");
  let timer: ReturnType<typeof setTimeout> | undefined;

  const filters: { id: "all" | Kind; label: string }[] = [
    { id: "all", label: "Tất cả" }, { id: "text", label: "Văn bản" },
    { id: "link", label: "Liên kết" }, { id: "image", label: "Ảnh" },
  ];
  const paused = $derived(pausedUntil > now);

  async function load() {
    try {
      items = await cmd<Item[]>("clipboard", "list", { query, kind: filter === "all" ? null : filter });
      error = "";
      for (const it of items) {
        if (it.kind === "image" && !(it.id in thumbs)) {
          thumbs[it.id] = "";
          cmd<string>("clipboard", "thumb", { id: it.id }).then((u) => (thumbs[it.id] = u)).catch(() => {});
        }
      }
    } catch (e) { error = "Không tải được lịch sử"; }
  }
  function onSearch() { clearTimeout(timer); timer = setTimeout(load, 120); }

  async function copy(it: Item) {
    await cmd("clipboard", "copy", { id: it.id });
    copiedId = it.id;
    setTimeout(() => { if (copiedId === it.id) copiedId = null; }, 1200);
    load();
  }
  async function pin(it: Item) { await cmd("clipboard", "pin", { id: it.id, pinned: !it.pinned }); load(); }
  async function del(it: Item) { await cmd("clipboard", "delete", { id: it.id }); load(); }
  async function clearAll() { await cmd("clipboard", "clear", {}); load(); }
  async function togglePause() {
    const r = await cmd<{ pausedUntil: number }>("clipboard", "pause", { minutes: paused ? 0 : 5 });
    pausedUntil = r.pausedUntil; now = Date.now();
  }
  function ago(ms: number) {
    const s = Math.max(0, Math.floor((now - ms) / 1000));
    if (s < 60) return "vừa xong";
    if (s < 3600) return `${Math.floor(s / 60)} phút`;
    if (s < 86400) return `${Math.floor(s / 3600)} giờ`;
    return `${Math.floor(s / 86400)} ngày`;
  }

  onMount(() => {
    load();
    cmd<{ pausedUntil: number }>("clipboard", "status").then((s) => (pausedUntil = s.pausedUntil)).catch(() => {});
    const tick = setInterval(() => (now = Date.now()), 30000);
    const p = onModule("clipboard", () => load());
    return () => { clearInterval(tick); clearTimeout(timer); p.then((un) => un()); };
  });
</script>

<div class="cb">
  <div class="bar">
    <input type="search" placeholder="Tìm trong lịch sử..." bind:value={query} oninput={onSearch} />
    <button class="ghost" class:on={paused} onclick={togglePause} title="Tạm dừng ghi 5 phút">
      {paused ? "Đang tạm dừng" : "Tạm dừng 5 phút"}
    </button>
    <button class="ghost danger" onclick={clearAll} title="Xóa tất cả (trừ mục đã ghim)">Xóa</button>
  </div>
  <div class="chips">
    {#each filters as f}
      <button class="chip" class:sel={filter === f.id} onclick={() => { filter = f.id; load(); }}>{f.label}</button>
    {/each}
  </div>

  <div class="list">
    {#if error}<div class="empty">{error}</div>
    {:else if items.length === 0}<div class="empty">{query ? "Không có kết quả" : "Chưa có mục nào. Hãy sao chép gì đó."}</div>{/if}
    {#each items as it (it.id)}
      <div class="row" class:pinned={it.pinned}>
        <button class="main" onclick={() => copy(it)} title="Bấm để chép lại">
          <span class="ico" aria-hidden="true">
            {#if it.kind === "link"}<svg viewBox="0 0 24 24"><path d="M10 14a4 4 0 005.7 0l3-3a4 4 0 00-5.7-5.7l-1 1M14 10a4 4 0 00-5.7 0l-3 3a4 4 0 005.7 5.7l1-1" /></svg>
            {:else if it.kind === "image"}<svg viewBox="0 0 24 24"><rect x="3" y="5" width="18" height="14" rx="2" /><circle cx="9" cy="10" r="1.5" /><path d="M21 16l-5-5-8 8" /></svg>
            {:else}<svg viewBox="0 0 24 24"><path d="M5 7h14M5 12h14M5 17h9" /></svg>{/if}
          </span>
          {#if it.kind === "image"}
            {#if thumbs[it.id]}<img src={thumbs[it.id]} alt="Ảnh đã chép" />{:else}<span class="dim">Ảnh</span>{/if}
          {:else}
            <span class="txt">{it.text}{it.truncated ? "…" : ""}</span>
          {/if}
          <span class="meta dim">{copiedId === it.id ? "Đã chép" : ago(it.createdAt)}</span>
        </button>
        <button class="act" class:on={it.pinned} onclick={() => pin(it)} title={it.pinned ? "Bỏ ghim" : "Ghim"} aria-label="Ghim">
          <svg viewBox="0 0 24 24"><path d="M12 17v5M8 3h8l-1 6 3 4H6l3-4z" /></svg>
        </button>
        <button class="act" onclick={() => del(it)} title="Xóa mục" aria-label="Xóa mục">
          <svg viewBox="0 0 24 24"><path d="M6 6l12 12M18 6L6 18" /></svg>
        </button>
      </div>
    {/each}
  </div>
</div>

<style>
  .cb { display: flex; flex-direction: column; gap: var(--space-2); height: 100%; min-height: 0; }
  .bar { display: flex; gap: var(--space-2); }
  input { flex: 1; min-width: 0; background: var(--card); color: var(--text); border: 0; border-radius: 10px; padding: 7px 10px; font: inherit; font-size: 12px; outline: none; }
  input:focus-visible { box-shadow: 0 0 0 2px var(--accent); }
  button { font: inherit; color: var(--text); background: none; border: 0; cursor: pointer; }
  .ghost { background: var(--card); border-radius: 10px; padding: 0 10px; font-size: 11px; color: var(--text-dim); white-space: nowrap; }
  .ghost:hover { background: var(--card-hover); }
  .ghost.on { color: var(--warn); }
  .ghost.danger:hover { color: var(--danger); }
  .chips { display: flex; gap: 6px; }
  .chip { font-size: 11px; padding: 3px 10px; border-radius: 999px; background: var(--card); color: var(--text-dim); }
  .chip.sel { background: var(--accent); color: #fff; }
  .list { flex: 1; min-height: 0; overflow-y: auto; display: flex; flex-direction: column; gap: 4px; }
  .row { display: flex; align-items: center; gap: 2px; background: var(--card); border-radius: var(--radius-card); }
  .row:hover { background: var(--card-hover); }
  .row.pinned { box-shadow: inset 2px 0 0 var(--accent); }
  .main { flex: 1; min-width: 0; display: flex; align-items: center; gap: var(--space-2); padding: 7px 10px; text-align: left; }
  .txt { flex: 1; min-width: 0; font-size: 12px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  img { height: 36px; max-width: 120px; object-fit: contain; border-radius: 6px; margin-right: auto; }
  .ico svg, .act svg { width: 14px; height: 14px; fill: none; stroke: currentColor; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; }
  .ico { color: var(--text-dim); display: grid; }
  .meta { font-size: 10px; white-space: nowrap; margin-left: auto; }
  .act { padding: 8px 6px; color: var(--text-dim); opacity: 0.5; }
  .row:hover .act { opacity: 1; }
  .act:hover { color: var(--text); }
  .act.on { color: var(--accent); opacity: 1; }
  .empty { text-align: center; color: var(--text-dim); font-size: 12px; padding: var(--space-5) 0; }
</style>
