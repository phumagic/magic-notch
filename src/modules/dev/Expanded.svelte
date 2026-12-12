<script lang="ts">
  import { onMount } from "svelte";
  import { cmd, onModule } from "$lib/module-bus";

  type Sess = {
    id: string; cwd: string; project: string; state: string;
    running_secs: number; state_secs: number; last_msg: string | null;
  };
  type Git = { branch: string; ahead: number; behind: number; changed: number; untracked: number };

  let sessions = $state<Sess[]>([]);
  let git = $state<Record<string, Git | null>>({});
  let hooksInstalled = $state<boolean | null>(null);
  let fetchedAt = $state(Date.now());
  let tick = $state(Date.now());

  const LABEL: Record<string, string> = {
    running: "Đang chạy", waiting: "Chờ duyệt", done: "Xong", idle: "Rảnh", paused: "Tạm dừng", error: "Lỗi",
  };

  function setSessions(v: { sessions: Sess[] }) {
    sessions = v?.sessions ?? [];
    fetchedAt = Date.now();
  }

  async function pollGit() {
    const cwds = [...new Set(sessions.map((s) => s.cwd).filter(Boolean))];
    const res = await Promise.all(cwds.map((c) => cmd<Git | null>("dev", "git", { cwd: c }).catch(() => null)));
    const next: Record<string, Git | null> = {};
    cwds.forEach((c, i) => (next[c] = res[i]));
    git = next;
  }

  function fmt(secs: number) {
    const s = Math.max(0, Math.floor(secs));
    if (s < 60) return `${s}s`;
    if (s < 3600) return `${Math.floor(s / 60)}p ${s % 60}s`;
    return `${Math.floor(s / 3600)}g ${Math.floor((s % 3600) / 60)}p`;
  }
  const elapsed = (secs: number) => secs + (tick - fetchedAt) / 1000;

  function open(s: Sess) {
    if (s.state === "waiting" || s.state === "done") cmd("dev", "focus").catch(() => {});
  }

  onMount(() => {
    cmd<{ sessions: Sess[] }>("dev", "sessions").then((v) => { setSessions(v); pollGit(); }).catch(() => {});
    cmd<any>("dev", "status").then((s) => (hooksInstalled = s.hooks.installed_events.length > 0)).catch(() => {});
    const un = onModule<{ sessions: Sess[] }>("dev", (v) => { setSessions(v); pollGit(); });
    // Git is polled every 5s only while this tab is mounted (i.e. open).
    const g = setInterval(pollGit, 5000);
    const t = setInterval(() => (tick = Date.now()), 1000);
    return () => { un.then((f) => f()); clearInterval(g); clearInterval(t); };
  });
</script>

<div class="dev">
  {#if sessions.length === 0}
    <div class="empty dim">
      {#if hooksInstalled === false}
        Chưa cài hook Claude Code. Mở Cài đặt của module Dev để cài.
      {:else}
        Chưa có phiên Claude Code nào đang chạy.
      {/if}
    </div>
  {:else}
    <ul>
      {#each sessions as s (s.id)}
        {@const g = git[s.cwd]}
        <li>
          <button class="row {s.state}" onclick={() => open(s)}>
            <span class="dot {s.state}"></span>
            <span class="main">
              <span class="top">
                <b class="proj">{s.project}</b>
                {#if g}
                  <span class="git dim">
                    ⎇ {g.branch}
                    {#if g.changed}<span class="chg">+{g.changed}</span>{/if}
                    {#if g.untracked}<span class="unt">?{g.untracked}</span>{/if}
                    {#if g.ahead}<span>↑{g.ahead}</span>{/if}
                    {#if g.behind}<span>↓{g.behind}</span>{/if}
                  </span>
                {/if}
              </span>
              {#if s.last_msg}<span class="msg dim">{s.last_msg}</span>{/if}
            </span>
            <span class="meta">
              <span class="st {s.state}">{LABEL[s.state] ?? s.state}</span>
              <span class="dim">{fmt(elapsed(s.state === "running" ? s.running_secs : s.state_secs))}</span>
            </span>
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .dev { height: 100%; overflow-y: auto; }
  .empty { display: grid; place-items: center; height: 100%; text-align: center; padding: var(--space-4); }
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--space-2); }
  .row {
    all: unset; box-sizing: border-box; width: 100%; display: flex; align-items: center; gap: var(--space-3);
    background: var(--card); border-radius: var(--radius-card); padding: var(--space-3) var(--space-4);
    cursor: default; font-family: var(--font); color: var(--text);
  }
  .row.waiting, .row.done { cursor: pointer; }
  .row:hover { background: var(--card-hover); }
  .row.waiting { box-shadow: inset 0 0 0 1px var(--warn); }
  .row.error { box-shadow: inset 0 0 0 1px var(--danger); }
  .dot { flex: none; width: 10px; height: 10px; border-radius: 50%; background: var(--accent); }
  .dot.running { animation: pulse 1.1s ease-in-out infinite; }
  .dot.waiting { background: var(--warn); }
  .dot.done { background: var(--ok); }
  .dot.error { background: var(--danger); }
  .dot.idle, .dot.paused { background: var(--text-dim); }
  .main { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .top { display: flex; gap: var(--space-2); align-items: baseline; min-width: 0; }
  .proj { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .git { font-size: 12px; display: inline-flex; gap: 6px; white-space: nowrap; }
  .chg { color: var(--ok); }
  .unt { color: var(--warn); }
  .msg { font-size: 12px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .meta { flex: none; display: flex; flex-direction: column; align-items: flex-end; font-size: 12px; font-variant-numeric: tabular-nums; }
  .st.running { color: var(--accent); }
  .st.waiting { color: var(--warn); }
  .st.done { color: var(--ok); }
  .st.error { color: var(--danger); }
  @keyframes pulse { 50% { opacity: 0.35; } }
</style>
