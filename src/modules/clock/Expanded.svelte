<script lang="ts">
  import { onMount } from "svelte";
  import { cmd, onModule } from "$lib/module-bus";

  let now = $state({ time: "--:--", date: "" });
  onMount(() => {
    cmd<typeof now>("clock", "now").then((v) => (now = v)).catch(() => {});
    const p = onModule<typeof now>("clock", (v) => (now = v));
    return () => { p.then((un) => un()); };
  });
</script>

<div class="clock">
  <div class="time">{now.time}</div>
  <div class="dim">{now.date}</div>
</div>

<style>
  .clock { display: grid; place-items: center; height: 100%; gap: 4px; }
  .time { font-size: 44px; font-weight: 700; font-variant-numeric: tabular-nums; letter-spacing: -1px; }
</style>
