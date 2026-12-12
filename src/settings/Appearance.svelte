<script lang="ts">
  import { t } from "./i18n/index.svelte";
  import { cfg, saveAppearance } from "./store.svelte";
  import { ACCENTS } from "../lib/theme/appearance";
  import Row from "./Row.svelte";
  import Toggle from "./Toggle.svelte";
</script>

{#if cfg.appearance}
  {@const a = cfg.appearance}
  <div class="card">
    <Row label={t("appearance.theme")}>
      <div class="seg">
        {#each ["dark", "light", "auto"] as v}
          <button class:on={a.theme === v} onclick={() => saveAppearance({ theme: v as any })}>{t(`appearance.theme.${v}`)}</button>
        {/each}
      </div>
    </Row>
    <Row label={t("appearance.accent")}>
      {#each ACCENTS as c}
        <button class="dot" class:on={a.accent === c} style:background={c} aria-label={c} onclick={() => saveAppearance({ accent: c })}></button>
      {/each}
    </Row>
    <Row label={t("appearance.size")}>
      <div class="seg">
        {#each ["s", "m", "l"] as v}
          <button class:on={a.size === v} onclick={() => saveAppearance({ size: v as any })}>{v.toUpperCase()}</button>
        {/each}
      </div>
    </Row>
    <Row label={t("appearance.motion")}><Toggle checked={a.reduced_motion} onchange={(v) => saveAppearance({ reduced_motion: v })} label={t("appearance.motion")} /></Row>
    <Row label={t("appearance.language")}>
      <div class="seg">
        {#each [["vi", "Tiếng Việt"], ["en", "English"]] as [v, l]}
          <button class:on={a.language === v} onclick={() => saveAppearance({ language: v as any })}>{l}</button>
        {/each}
      </div>
    </Row>
  </div>
  <p class="note">{t("appearance.note")}</p>
{/if}

<style>
  .seg { display: flex; background: var(--s-bg); border: 1px solid var(--s-line); border-radius: 8px; padding: 2px; }
  .seg button { padding: 4px 12px; border-radius: 6px; color: var(--s-dim); }
  .seg button.on { background: var(--accent); color: #fff; }
  .dot { width: 22px; height: 22px; border-radius: 50%; border: 2px solid transparent; }
  .dot.on { border-color: var(--s-text); }
  .note { margin-top: 10px; color: var(--s-dim); font-size: 12px; }
</style>
