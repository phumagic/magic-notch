<script lang="ts">
  import { t } from "./i18n/index.svelte";
  let { value, onchange }: { value: string; onchange: (v: string) => void } = $props();
  let recording = $state(false);

  const pretty = (s: string) => s.replace("Alt", "⌥").replace("Shift", "⇧").replace("Control", "⌃").replace("Ctrl", "⌃").replace("Super", "⌘").replace("Cmd", "⌘").replace(/\+/g, " ");

  function keyName(e: KeyboardEvent): string | null {
    const c = e.code;
    if (/^Key[A-Z]$/.test(c)) return c.slice(3);
    if (/^Digit\d$/.test(c)) return c.slice(5);
    if (/^F\d{1,2}$/.test(c) || ["Space", "Enter", "Tab", "Backspace", "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight"].includes(c)) return c;
    return null;
  }

  function onkey(e: KeyboardEvent) {
    if (!recording) return;
    e.preventDefault();
    if (e.key === "Escape") { recording = false; return; }
    const key = keyName(e);
    const mods = [e.metaKey && "Super", e.ctrlKey && "Control", e.altKey && "Alt", e.shiftKey && "Shift"].filter(Boolean) as string[];
    if (!key || mods.length === 0) return;
    recording = false;
    onchange([...mods, key].join("+"));
  }
</script>

<svelte:window onkeydown={onkey} />
<button class="rec" class:recording onclick={() => (recording = !recording)}>
  {recording ? t("shortcuts.record") : pretty(value)}
</button>

<style>
  .rec { min-width: 140px; padding: 6px 12px; border-radius: 8px; background: var(--s-bg); border: 1px solid var(--s-line); color: var(--s-text); font-variant-numeric: tabular-nums; }
  .rec.recording { border-color: var(--accent); color: var(--accent); }
</style>
