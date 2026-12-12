//! Island runtime: panel, geometry, pointer polling, state machine glue, IPC commands.

pub mod geometry;
pub mod panel;
pub mod state;

use crate::modules::activity::ActivityView;
use geometry::ScreenGeo;
use objc2_app_kit::NSEvent;
use objc2_foundation::MainThreadMarker;
use serde::Serialize;
use state::{IslandState, Mode};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager};

/// Fixed native window size (logical). The island is a div animated inside it (no native resize).
pub const WIN_W: f64 = 720.0;
pub const WIN_H: f64 = 380.0;

#[derive(Clone, Copy, Default, Debug)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Default)]
pub struct Island {
    pub state: Mutex<IslandState>,
    /// Island rect reported by the frontend (logical, relative to window top-left).
    pub rect: Mutex<Rect>,
    pub geo: Mutex<Option<ScreenGeo>>,
    pub primary_h: Mutex<f64>,
    pub activity: Mutex<Option<ActivityView>>,
    /// "main" | "notch" | "follow" (kept in sync from config)
    pub screen_mode: Mutex<String>,
    pub hover_open: Mutex<bool>,
    pub hide_in_fullscreen: Mutex<bool>,
}

pub type IslandHandle = Arc<Island>;

#[derive(Serialize, Clone)]
pub struct Snapshot {
    pub mode: Mode,
    pub geo: Option<ScreenGeo>,
    pub activity: Option<ActivityView>,
    pub win_w: f64,
    pub win_h: f64,
}

impl Island {
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            mode: self.state.lock().unwrap().mode(Instant::now()),
            geo: self.geo.lock().unwrap().clone(),
            activity: self.activity.lock().unwrap().clone(),
            win_w: WIN_W,
            win_h: WIN_H,
        }
    }
}

fn mouse_top_left(primary_h: f64) -> (f64, f64) {
    let p = NSEvent::mouseLocation();
    (p.x, primary_h - p.y)
}

/// Recompute the target screen and move the window. Runs on the main thread.
fn reposition(app: &AppHandle, island: &Island, mtm: MainThreadMarker) {
    let screens = geometry::all_screens(mtm);
    let primary_h = screens.first().map(|s| s.height).unwrap_or(0.0);
    *island.primary_h.lock().unwrap() = primary_h;
    let mode = island.screen_mode.lock().unwrap().clone();
    let Some(target) = geometry::pick(&screens, &mode, mouse_top_left(primary_h)) else { return };
    let hide = *island.hide_in_fullscreen.lock().unwrap() && target.menu_bar_hidden;
    panel::show(app, !hide);
    if island.geo.lock().unwrap().as_ref() == Some(&target) {
        return;
    }
    if let Some(w) = app.get_webview_window(panel::LABEL) {
        let x = target.x + (target.width - WIN_W) / 2.0;
        let _ = w.set_size(LogicalSize::new(WIN_W, WIN_H));
        let _ = w.set_position(LogicalPosition::new(x, target.y));
    }
    *island.geo.lock().unwrap() = Some(target);
    let _ = app.emit("island://snapshot", island.snapshot());
}

pub fn start(app: &AppHandle, island: IslandHandle) {
    let app = app.clone();
    // Initial placement on the main thread.
    {
        let (a, i) = (app.clone(), island.clone());
        let _ = app.run_on_main_thread(move || {
            if let Some(mtm) = MainThreadMarker::new() {
                reposition(&a, &i, mtm);
            }
        });
    }
    std::thread::Builder::new()
        .name("island-pointer".into())
        .spawn(move || pointer_loop(app, island))
        .expect("spawn pointer thread");
}

fn pointer_loop(app: AppHandle, island: IslandHandle) {
    let mut ignoring: Option<bool> = None;
    let mut last_screen_check = Instant::now();
    let mut last_prune = Instant::now();
    loop {
        let now = Instant::now();

        if now.duration_since(last_screen_check) > Duration::from_secs(2) {
            last_screen_check = now;
            let (a, i) = (app.clone(), island.clone());
            let _ = app.run_on_main_thread(move || {
                if let Some(mtm) = MainThreadMarker::new() {
                    reposition(&a, &i, mtm);
                }
            });
        }
        if now.duration_since(last_prune) > Duration::from_millis(500) {
            last_prune = now;
            // Expire activity TTLs.
            if let Some(hub) = app.try_state::<crate::modules::activity::ActivityHub>() {
                hub.prune();
            }
        }

        let primary_h = *island.primary_h.lock().unwrap();
        let geo = island.geo.lock().unwrap().clone();
        let mut sleep_ms = 100;
        if let Some(g) = geo {
            let (mx, my) = mouse_top_left(primary_h);
            let r = *island.rect.lock().unwrap();
            let ox = g.x + (g.width - WIN_W) / 2.0 + r.x;
            let oy = g.y + r.y;
            let pad = 2.0;
            let inside = r.w > 0.0
                && mx >= ox - pad
                && mx <= ox + r.w + pad
                && my >= oy - pad
                && my <= oy + r.h + pad;
            let dist = ((mx - (ox + r.w / 2.0)).abs() - r.w / 2.0)
                .max((my - (oy + r.h / 2.0)).abs() - r.h / 2.0);
            sleep_ms = if dist > 200.0 { 100 } else { 33 };

            let hover_ok = *island.hover_open.lock().unwrap();
            let changed = {
                let mut st = island.state.lock().unwrap();
                let expanded = st.mode(now) == Mode::Expanded;
                st.tick(inside && (hover_ok || expanded), now)
            };
            if ignoring != Some(!inside) {
                ignoring = Some(!inside);
                if let Some(w) = app.get_webview_window(panel::LABEL) {
                    let _ = w.set_ignore_cursor_events(!inside);
                }
            }
            if let Some(mode) = changed {
                let _ = app.emit("island://state", mode);
            }
        }
        std::thread::sleep(Duration::from_millis(sleep_ms));
    }
}

/// Apply a state mutation and broadcast the resulting mode if it changed.
pub fn mutate(app: &AppHandle, island: &Island, f: impl FnOnce(&mut IslandState, Instant)) {
    let now = Instant::now();
    let changed = {
        let mut st = island.state.lock().unwrap();
        f(&mut st, now);
        st.changed(now)
    };
    if let Some(mode) = changed {
        let _ = app.emit("island://state", mode);
    }
}

// ---- commands ------------------------------------------------------------------------------

#[tauri::command]
pub fn island_snapshot(island: tauri::State<IslandHandle>) -> Snapshot {
    island.snapshot()
}

#[tauri::command]
pub fn island_set_rect(island: tauri::State<IslandHandle>, x: f64, y: f64, w: f64, h: f64) {
    *island.rect.lock().unwrap() = Rect { x, y, w, h };
}

#[tauri::command]
pub fn island_toggle(app: AppHandle, island: tauri::State<IslandHandle>) {
    mutate(&app, &island, |s, now| s.toggle(now));
}

#[tauri::command]
pub fn island_click(app: AppHandle, island: tauri::State<IslandHandle>) {
    mutate(&app, &island, |s, now| s.click(now));
}

#[tauri::command]
pub fn island_collapse(app: AppHandle, island: tauri::State<IslandHandle>) {
    mutate(&app, &island, |s, _| s.collapse());
}

#[tauri::command]
pub fn island_set_dnd(app: AppHandle, island: tauri::State<IslandHandle>, hub: tauri::State<crate::modules::activity::ActivityHub>, dnd: bool) {
    hub.set_dnd(dnd);
    mutate(&app, &island, |s, _| s.set_dnd(dnd));
}

#[tauri::command]
pub fn island_set_paused(app: AppHandle, island: tauri::State<IslandHandle>, paused: bool) {
    mutate(&app, &island, |s, _| s.set_paused(paused));
}
