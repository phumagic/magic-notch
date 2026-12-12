//! Notch / screen geometry per NSScreen. Coordinates are logical points, origin top-left
//! of the primary screen (the same space Tauri uses for window positions).

use objc2_app_kit::NSScreen;
use objc2_foundation::MainThreadMarker;
use serde::Serialize;

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct ScreenGeo {
    pub index: usize,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub has_notch: bool,
    pub notch_width: f64,
    pub notch_height: f64,
    /// Menu bar hidden (fullscreen app / auto-hide menu bar).
    pub menu_bar_hidden: bool,
}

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
                has_notch,
                notch_width,
                notch_height,
                menu_bar_hidden,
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
        ScreenGeo { index: i, x, y: 0.0, width: 1000.0, height: 800.0, has_notch: notch, notch_width: 200.0, notch_height: 32.0, menu_bar_hidden: false }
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
