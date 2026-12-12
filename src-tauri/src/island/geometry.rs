//! Notch / screen geometry. macOS: per NSScreen, logical points, origin top-left of the primary
//! screen (the space Tauri uses for window positions). Windows/Linux: per Tauri monitor.

use serde::Serialize;

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct ScreenGeo {
    pub index: usize,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// Device pixels per logical point of this screen (1.0 on macOS, where Tauri positions in points).
    pub scale: f64,
    pub has_notch: bool,
    pub notch_width: f64,
    pub notch_height: f64,
    /// Menu bar hidden (fullscreen app / auto-hide menu bar).
    pub menu_bar_hidden: bool,
}

#[cfg(target_os = "macos")]
mod mac {
    use super::ScreenGeo;
    use objc2_app_kit::NSScreen;
    use objc2_foundation::MainThreadMarker;

    /// Must run on the main thread.
    pub fn all_screens(mtm: MainThreadMarker) -> Vec<ScreenGeo> {
        let screens = NSScreen::screens(mtm);
        let primary_h = screens.iter().next().map(|s| s.frame().size.height).unwrap_or(0.0);
        screens
            .iter()
            .enumerate()
            .map(|(index, s)| {
                let f = s.frame();
                let insets = s.safeAreaInsets();
                let has_notch = insets.top > 0.0;
                let (notch_width, notch_height) = if has_notch {
                    let l = s.auxiliaryTopLeftArea();
                    let r = s.auxiliaryTopRightArea();
                    // +4 like other notch apps: hides the hairline gap around the hardware notch
                    ((f.size.width - l.size.width - r.size.width + 4.0).max(0.0), insets.top)
                } else {
                    // Fake notch: menu bar height, typical notch width.
                    let vf = s.visibleFrame();
                    let bar = (f.origin.y + f.size.height) - (vf.origin.y + vf.size.height);
                    (185.0, bar.max(24.0))
                };
                let vf_top = s.visibleFrame().origin.y + s.visibleFrame().size.height;
                let menu_bar_hidden = (f.origin.y + f.size.height) - vf_top < 1.0;
                ScreenGeo {
                    index,
                    x: f.origin.x,
                    y: primary_h - (f.origin.y + f.size.height),
                    width: f.size.width,
                    height: f.size.height,
                    scale: 1.0,
                    has_notch,
                    notch_width,
                    notch_height,
                    menu_bar_hidden,
                }
            })
            .collect()
    }
}
#[cfg(target_os = "macos")]
pub use mac::all_screens;

/// Windows/Linux: no notch. Monitors come from Tauri (physical px ÷ scale = logical, origin at the
/// monitor's own top-left); the primary monitor is first. Fullscreen detection is not available.
#[cfg(not(target_os = "macos"))]
pub fn all_screens(app: &tauri::AppHandle) -> Vec<ScreenGeo> {
    let primary = app.primary_monitor().ok().flatten().map(|m| *m.position());
    let mut mons = app.available_monitors().unwrap_or_default();
    mons.sort_by_key(|m| Some(*m.position()) != primary);
    mons.iter()
        .enumerate()
        .map(|(index, m)| {
            let scale = m.scale_factor().max(0.1);
            let (p, s) = (m.position(), m.size());
            ScreenGeo {
                index,
                x: p.x as f64 / scale,
                y: p.y as f64 / scale,
                width: s.width as f64 / scale,
                height: s.height as f64 / scale,
                scale,
                has_notch: false,
                notch_width: 185.0,
                notch_height: 32.0,
                menu_bar_hidden: false,
            }
        })
        .collect()
}

/// `mode`: "main" | "notch" | "follow". `mouse` is a top-left global point.
pub fn pick(screens: &[ScreenGeo], mode: &str, mouse: (f64, f64)) -> Option<ScreenGeo> {
    let by_mouse = || {
        screens.iter().find(|s| {
            mouse.0 >= s.x && mouse.0 < s.x + s.width && mouse.1 >= s.y && mouse.1 < s.y + s.height
        })
    };
    match mode {
        "follow" => by_mouse().or(screens.first()),
        "notch" => screens.iter().find(|s| s.has_notch).or(screens.first()),
        _ => screens.first(),
    }
    .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(i: usize, x: f64, notch: bool) -> ScreenGeo {
        ScreenGeo { index: i, x, y: 0.0, width: 1000.0, height: 800.0, scale: 1.0, has_notch: notch, notch_width: 200.0, notch_height: 32.0, menu_bar_hidden: false }
    }

    #[test]
    fn picks_by_mode() {
        let v = vec![s(0, 0.0, false), s(1, 1000.0, true)];
        assert_eq!(pick(&v, "main", (0.0, 0.0)).unwrap().index, 0);
        assert_eq!(pick(&v, "notch", (0.0, 0.0)).unwrap().index, 1);
        assert_eq!(pick(&v, "follow", (1500.0, 10.0)).unwrap().index, 1);
        assert_eq!(pick(&v, "follow", (5.0, 10.0)).unwrap().index, 0);
    }
}
