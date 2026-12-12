<script lang="ts">
  import { onMount } from "svelte";
  import { Spring } from "svelte/motion";
  import { invoke } from "@tauri-apps/api/core";
  import { island, initIslandState } from "./state.svelte";
  import { views, viewById } from "../../modules";
  import TabBar from "./TabBar.svelte";
  import { initAppearance } from "../theme/appearance";

  const SIZES = { s: [480, 216], m: [560, 230], l: [640, 270] } as const;
  const expanded = $derived(SIZES[island.size] ?? SIZES.m);

  let activeTab = $state("");

  onMount(() => {
    initIslandState();
    initAppearance((a) => { island.size = a.size; island.reduced = a.reduced_motion || matchMedia("(prefers-reduced-motion: reduce)").matches; });
  });

  const geo = $derived(island.geo);
  const notchW = $derived(geo?.notch_width ?? 185);
  const notchH = $derived(geo?.notch_height ?? 32);
  const hasNotch = $derived(geo?.has_notch ?? false);
  const gap = $derived(hasNotch ? notchW : 12);

  const tabs = $derived(
    island.modules.filter((m) => m.enabled).map((m) => viewById(m.id)).filter((v) => !!v),
  );
  $effect(() => {
    if (!tabs.some((t) => t.id === activeTab)) activeTab = tabs[0]?.id ?? "";
  });
  const activeView = $derived(viewById(activeTab));
  const compactView = $derived(island.activity ? viewById(island.activity.module) : undefined);

  // Target size per mode. Idle on a non-notch screen is invisible.
  const target = $derived.by(() => {
    switch (island.mode) {
      case "expanded": return { w: expanded[0], h: expanded[1], r: 28, visible: true };
      case "peek": return { w: notchW + 220, h: notchH + 34, r: 22, visible: true };
      case "compact": return { w: notchW + 150, h: notchH, r: notchH / 2, visible: true };
      default: return { w: notchW, h: notchH, r: notchH / 2, visible: hasNotch };
    }
  });

  const size = new Spring({ w: 185, h: 32, r: 16 }, { stiffness: 0.14, damping: 0.78 });
  $effect(() => { size.stiffness = island.reduced ? 1 : 0.14; size.damping = island.reduced ? 1 : 0.78; });
  $effect(() => { size.target = { w: target.w, h: target.h, r: target.r }; });

  // Report target rect (centered horizontally) so Rust can hit-test the pointer.
  $effect(() => {
    const w = target.visible ? target.w : 0;
    invoke("island_set_rect", { x: (island.winW - w) / 2, y: 0, w, h: target.visible ? target.h : 0 });
  });

  function onClick() { if (island.mode !== "expanded") invoke("island_click"); }
</script>

<div class="stage" style:width="{island.winW}px" style:height="{island.winH}px">
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div
    class="island"
    class:hidden={!target.visible}
    style:width="{size.current.w}px"
    style:height="{size.current.h}px"
    style:border-radius="0 0 {size.current.r}px {size.current.r}px"
    onclick={onClick}
  >
    {#if island.mode === "expanded"}
      <div class="expanded" style:padding-top="{hasNotch ? notchH : 8}px">
        {#if tabs.length > 1}
          <TabBar {tabs} active={activeTab} onselect={(id) => (activeTab = id)} />
        {/if}
        <div class="body">
          {#if activeView}
            {@const View = activeView.Expanded}
            <View />
          {:else}
            <div class="empty dim">Chưa bật module nào. Mở Cài đặt từ menu bar.</div>
          {/if}
        </div>
      </div>
    {:else if (island.mode === "compact" || island.mode === "peek") && compactView && island.activity}
      {@const C = compactView.Compact}
      <div class="compact" style:height="{notchH}px" style:gap="{gap}px" style:padding="0 {Math.min(18, notchH / 2)}px">
        <div class="side left"><C data={island.activity.compact} side="left" /></div>
        <div class="side right"><C data={island.activity.compact} side="right" /></div>
      </div>
    {/if}
  </div>
</div>

<style>
  .stage { position: fixed; top: 0; left: 0; display: flex; justify-content: center; align-items: flex-start; pointer-events: none; }
  .island { background: var(--surface); overflow: hidden; pointer-events: auto; transition: opacity .2s; will-change: width, height; }
  .island.hidden { opacity: 0; pointer-events: none; }
  .expanded { height: 100%; display: flex; flex-direction: column; padding: 0 16px 14px; animation: fade .18s ease both; }
  .body { flex: 1; min-height: 0; }
  .empty { display: grid; place-items: center; height: 100%; }
  .compact { display: flex; align-items: center; justify-content: space-between; animation: fade .18s ease both; }
  .side { display: flex; align-items: center; min-width: 0; }
  .side.right { justify-content: flex-end; }
  @keyframes fade { from { opacity: 0; } to { opacity: 1; } }
</style>
