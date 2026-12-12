use crate::island::{self, IslandHandle};
use tauri::{
    AppHandle, Manager,
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem},
    tray::TrayIconBuilder,
};

pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    let settings = MenuItem::with_id(app, "settings", "Cài đặt…", true, Some("Cmd+,"))?;
    let pause = CheckMenuItem::with_id(app, "pause", "Tạm ẩn island", true, false, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Thoát", true, Some("Cmd+Q"))?;
    let menu = Menu::with_items(app, &[&settings, &pause, &PredefinedMenuItem::separator(app)?, &quit])?;

    TrayIconBuilder::with_id("tray")
        .icon(app.default_window_icon().unwrap().clone())
        .icon_as_template(true)
        .menu(&menu)
        .on_menu_event(move |app, ev| match ev.id().as_ref() {
            "settings" => crate::open_settings(app),
            "pause" => {
                if let Some(i) = app.try_state::<IslandHandle>() {
                    island::mutate(app, &i, |s, _| s.set_paused(!s.is_paused()));
                }
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .build(app)?;
    Ok(())
}
