<script lang="ts">
  let { checked, onchange, label }: { checked: boolean; onchange: (v: boolean) => void; label?: string } = $props();
</script>

<button class="tg" class:on={checked} role="switch" aria-checked={checked} aria-label={label} onclick={() => onchange(!checked)}><i></i></button>

<style>
  .tg { width: 40px; height: 24px; border-radius: 999px; background: var(--s-line); position: relative; transition: background .15s; flex: none; }
  .tg i { position: absolute; top: 3px; left: 3px; width: 18px; height: 18px; border-radius: 50%; background: #fff; transition: transform .15s; }
  .tg.on { background: var(--accent); }
  .tg.on i { transform: translateX(16px); }
</style>
