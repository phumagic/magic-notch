---
title: Windows + Linux installers for Magic Notch
status: validated
mode: fast
created: 2026-12-12
---

# Mục tiêu

Phát hành bản cài đặt Windows (ưu tiên) và Linux cho Magic Notch, kèm auto-update, trên cùng pipeline release hiện tại (`.github/workflows/release.yml`).

# Hiện trạng (đã kiểm tra)

- Release chỉ build `macos-latest`, `universal-apple-darwin`, bundle `app`. `install.sh` chặn non-Darwin.
- `Cargo.toml` các dep macOS đang là **unconditional**: `tauri-nspanel`, `objc2*`, `objc2-event-kit`, `block2`, feature `macos-private-api`. => Win/Linux **không compile** hiện tại.
- Chỉ 1 chỗ `#[cfg(target_os = "macos")]` (`lib.rs:46`). Code macOS còn lại chưa được gate.

## Điểm phụ thuộc macOS cần xử lý

| File | Phụ thuộc | Hướng cho Win/Linux |
|---|---|---|
| `island/panel.rs` | NSPanel (non-activating, trên menu bar, mọi Space) | Tauri window: `decorations(false)`, `transparent`, `always_on_top`, `skip_taskbar`, `focus(false)` |
| `island/geometry.rs` | `NSScreen` (notch, safe area) | Dùng `Monitor` của Tauri; đặt giữa mép trên, không có notch thật |
| `island/mod.rs` | `NSEvent` (vị trí chuột) | Tauri `cursor_position()` |
| `modules/media/*` | MediaRemote adapter (perl), osascript, NSWorkspace icon | Win: SMTC (crate `windows`); Linux: MPRIS (crate `mpris`/`zbus`) |
| `modules/clipboard/pasteboard.rs` | NSPasteboard | Crate `arboard` hoặc `tauri-plugin-clipboard-manager` |
| `modules/productivity/calendar/eventkit.rs` | EventKit | **Tắt module** trên Win/Linux (V1) |
| `modules/dev/hooks_install.rs` | Hook Claude Code | Kiểm tra path/shell (`~/.claude`, bash) — Win cần PowerShell/path |
| `tray.rs`, autostart, updater | Tauri plugin (đa nền tảng) | Kiểm tra là đủ |
| `battery`, `stats`, timer, clock, activity | `sysinfo`, `starship-battery`, thuần Rust | Dự kiến chạy nguyên |

# Quyết định (YAGNI)

1. **Windows trước, Linux sau.** Linux/Wayland không hỗ trợ ổn định overlay trong suốt luôn-trên-cùng; chỉ nhắm X11 + GNOME/KDE best-effort, ghi rõ giới hạn.
2. **Không làm lại UX notch.** Win/Linux = "pill" nổi giữa mép trên màn hình; không giả lập notch.
3. **Module không có tương đương → ẩn** (calendar), không viết lại. Media + clipboard là 2 module phải có.
4. **Không code signing Windows ở V1** (SmartScreen sẽ cảnh báo). Ghi vào README. Updater vẫn dùng minisign key Tauri hiện có.
5. Tách code theo platform bằng `cfg` + trait mỏng (`island::platform`, `media::platform`), không dùng abstraction rộng.

# Phases

## Phase 1 — Làm cho compile được (Win + Linux)
- Chuyển dep macOS vào `[target.'cfg(target_os = "macos")'.dependencies]`; `macos-private-api` feature chỉ bật trên macOS.
- Gate các module macOS bằng `#[cfg(target_os = "macos")]` + stub `#[cfg(not(...))]` trả "unsupported".
- CI job `check` (matrix: `windows-latest`, `ubuntu-22.04`) chạy `cargo check` + `pnpm build`. Linux cần apt: `libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf libdbus-1-dev`.
- **Done khi:** `cargo check` xanh trên 3 OS, macOS build không đổi.

## Phase 2 — Island window (Windows)
- Implement `panel` + `geometry` + cursor theo bảng trên cho Win.
- Kiểm tra: không cướp focus, hiện trên fullscreen app (giới hạn: game exclusive fullscreen), multi-monitor, DPI scaling.
- **Rủi ro cao nhất** — làm spike 1 ngày trước, quyết định tiếp phần còn lại.

## Phase 3 — Media + Clipboard (Windows)
- SMTC cho now-playing + điều khiển play/pause/seek. Artwork -> base64 như hiện tại.
- Clipboard: đổi `pasteboard.rs` sang crate đa nền tảng, giữ `store.rs` (SQLite) không đổi.
- Dev hooks: xác nhận cài/gỡ hook Claude Code chạy trên Windows path.

## Phase 4 — Packaging + release Windows
- Thêm job `build-windows` (`windows-latest`): `pnpm tauri build --bundles nsis` (+ `msi` tùy chọn). NSIS = 1 file `.exe`, hỗ trợ per-user, không cần admin.
- Upload `*-setup.exe` + `.sig`; thêm `windows-x86_64` vào `latest.json` (hiện `latest.json` do job macOS tạo → tách bước "publish" gộp artifact từ các job build).
- Thay `gh release create` ở job macOS bằng job `publish` `needs: [build-macos, build-windows, ...]`.
- `install.ps1` (tùy chọn, tương đương `install.sh`): tải bản mới nhất, verify SHA256, chạy per-user.

## Phase 5 — Linux
- Panel/geometry cho X11; Wayland: fallback cửa sổ thường always-on-top, ghi giới hạn.
- Media qua MPRIS (D-Bus). Clipboard qua crate đa nền tảng (X11/Wayland).
- Bundle: `appimage` + `deb` trên `ubuntu-22.04`; thêm `linux-x86_64` vào `latest.json`. `install.sh` mở rộng nhánh Linux (tải AppImage vào `~/.local/bin`, tạo `.desktop`).
- Tray trên GNOME cần AppIndicator extension — ghi vào README.

## Phase 6 — Tài liệu & kiểm thử
- README: bảng nền tảng + tính năng hỗ trợ + giới hạn.
- Test thủ công trên Win 10/11 và Ubuntu 22.04/24.04 (X11 + Wayland). Unit test hiện có chạy trong CI matrix.

# Rủi ro

| Rủi ro | Mức | Giảm thiểu |
|---|---|---|
| Overlay không cướp focus / trên fullscreen không đạt như NSPanel | Cao | Spike Phase 2 trước; nếu fail, hạ kỳ vọng thành "pill luôn-trên" |
| Wayland không hỗ trợ always-on-top | Cao (Linux) | Chỉ cam kết X11; Wayland best-effort |
| SmartScreen cảnh báo vì chưa ký | Trung bình | Ghi rõ README; ký sau khi có cert |
| `latest.json` hỏng khi nhiều job ghi | Trung bình | Một job `publish` duy nhất tổng hợp |
| Thời gian CI tăng (3 OS) | Thấp | `rust-cache` theo OS; chỉ build khi version mới (đã có) |

# Quyết định đã chốt (validate 2026-12-12)

1. Linux V1: **AppImage + deb** (build trên ubuntu-22.04). Không rpm, không Flatpak.
2. Windows V1: **chỉ x64, không code signing**. Chấp nhận cảnh báo SmartScreen, ghi README. Không ARM64.
3. Calendar trên Win/Linux: **ẩn module**, không làm tích hợp Google/Outlook ở V1.
4. Nếu spike Phase 2 không đạt hành vi như NSPanel (cướp focus, không nằm trên fullscreen): **hạ kỳ vọng thành pill always-on-top thông thường, vẫn phát hành**, ghi giới hạn trong README.

# Ước lượng thô

Phase 1: 0.5–1 ngày. Phase 2: 1–3 ngày (spike). Phase 3: 2–3 ngày. Phase 4: 1 ngày. Phase 5: 3–5 ngày. Phase 6: 1 ngày.
=> Windows hoàn chỉnh ~1 tuần; thêm Linux ~1 tuần nữa.
