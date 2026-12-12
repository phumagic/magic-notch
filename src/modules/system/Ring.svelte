<script lang="ts">
  let { value, label, text, size = 64 }: { value: number; label: string; text: string; size?: number } = $props();
  const r = 26;
  const c = 2 * Math.PI * r;
  const pct = $derived(Math.max(0, Math.min(100, value)));
  const color = $derived(pct >= 90 ? "var(--danger)" : pct >= 70 ? "var(--warn)" : "var(--accent)");
</script>

<div class="ring" style:width="{size}px">
  <svg viewBox="0 0 64 64" width={size} height={size}>
    <circle cx="32" cy="32" r={r} fill="none" stroke="var(--card-hover)" stroke-width="6" />
    <circle
      cx="32" cy="32" r={r} fill="none" stroke={color} stroke-width="6" stroke-linecap="round"
      stroke-dasharray="{(c * pct) / 100} {c}" transform="rotate(-90 32 32)"
    />
    <text x="32" y="36" text-anchor="middle" font-size="13" font-weight="600" fill="var(--text)">{text}</text>
  </svg>
  <span class="dim">{label}</span>
</div>

<style>
  .ring { display: flex; flex-direction: column; align-items: center; gap: 2px; font-size: 11px; }
  circle { transition: stroke-dasharray 0.4s ease; }
</style>
