---
phase: 1
title: Gỡ module Dev + migration hook Claude Code
status: completed
effort: 0.5–1 ngày
---

# Phase 1: Gỡ module Dev

## Hiện trạng
- Backend: `src-tauri/src/modules/dev/{mod,server,sessions,git,hooks_install}.rs`. `server.rs` chạy axum, nhận http hook.
- Hook trong `~/.claude/settings.json` nhận diện bằng `url` chứa `MARKER = "/claude/hook"` (`hooks_install::is_ours`). Header `X-Island-Token`, timeout 2s.
- `hooks_install.rs` đã có sẵn: `read`, `strip_ours`, `backup`, `write_atomic` (giữ symlink), `uninstall(path) -> Result<usize>`, có test dùng `tempfile`.
- Tham chiếu ngoài module: `modules/mod.rs:11`, `registry.rs:3,22`, `src/modules/index.ts:6,11`, `config.rs:169-172` (test dùng id "dev"), `commands.rs:84` (lọc token), `install.sh:25`, `About.svelte:19` (axum), README bảng Modules, i18n `about.privacy`.

## Cách làm

### 1. Tách phần gỡ hook thành module dọn dẹp riêng
Tạo `src-tauri/src/legacy/claude_hook.rs` (hoặc `src-tauri/src/migrations.rs`), **chỉ giữ** các hàm cần cho gỡ:
- `MARKER`, `default_settings_path`, `is_ours`, `read`, `hooks_obj`, `strip_ours`, `backup`, `write_atomic`, `uninstall`.
- Bỏ `install`, `preview`, `status`, `our_entry`, `merged`.
- Giữ nguyên test của `uninstall`/`strip_ours`, thêm test:
  - settings có hook của mình + hook khác cùng event → chỉ hook mình bị gỡ, group rỗng thì xóa group, event rỗng thì xóa key event.
  - không có hook của mình → không ghi file, không tạo backup.
  - file không tồn tại → Ok(0), không tạo file.
  - JSON hỏng → lỗi, không ghi.
  - settings.json là symlink → vẫn là symlink sau khi ghi.

### 2. Chạy migration một lần khi khởi động
- Thêm `legacy_dev_hook_removed: bool` (serde default false) vào `Config`.
- Trong `lib.rs::run` setup, sau khi load config: nếu cờ = false → chạy `uninstall` trên thread blocking (`spawn_blocking`), log số entry đã gỡ (không log nội dung file), set cờ = true **chỉ khi thành công** (lỗi thì thử lại ở lần mở sau).
- Xóa luôn key `modules.dev` khỏi config khi migrate (để Settings không còn hiện module lạ). Kiểm tra `Config::load` hiện tại có giữ id lạ không; nếu có thì `retain` theo danh sách module đang có.

```rust
// pseudo
if !cfg.legacy_dev_hook_removed {
    match legacy::claude_hook::default_settings_path().map(|p| legacy::claude_hook::uninstall(&p)) {
        Some(Ok(n)) => { log::info!("removed {n} legacy Claude hook entries"); cfg.legacy_dev_hook_removed = true; }
        None => cfg.legacy_dev_hook_removed = true,
        Some(Err(e)) => log::warn!("legacy hook cleanup failed: {e:#}"),
    }
    cfg.modules.remove("dev");
    cfg.save(&app);
}
```

### 3. Gỡ được cả khi người dùng gỡ app
- Thêm cờ CLI vào binary: `magic-notch --remove-claude-hook` → chạy `uninstall`, in số entry, exit 0, **không** mở cửa sổ. Xử lý trong `main.rs` trước `run()`.
- `install.sh --uninstall`: trước khi xóa app, gọi `"$APP_PATH/Contents/MacOS/<binary>" --remove-claude-hook || true`. Bỏ dòng nhắc ở `install.sh:25`.
- Không dùng jq/python trong install.sh (macOS 14 không có jq, python3 cần CLT).

### 4. Xóa code Dev
- Xóa `src-tauri/src/modules/dev/`, `src/modules/dev/`.
- Sửa `modules/mod.rs`, `registry.rs`, `src/modules/index.ts`.
- Bỏ dependency `axum` (và `rand` nếu chỉ Dev dùng: kiểm tra bằng grep). Cập nhật `About.svelte` và `THIRD_PARTY_LICENSES`.
- `commands.rs:84`: logic lọc `token` có thể giữ (vô hại) hoặc bỏ nếu không module nào còn token. Đồng thời `registry.rs` có logic giữ `token` trong `replace_config` và `set_settings`: bỏ nếu không còn module nào dùng.
- `config.rs` test 169-172: đổi id sang module khác hoặc giữ như test cho "id lạ".
- Onboarding/Settings: grep "dev", "Claude", "hook" trong `src/` và i18n, xóa chuỗi thừa. Sửa `about.privacy` bỏ "payload hook".
- README: xóa dòng Dev, sửa phần Privacy.

## Kiểm tra
- `cargo test --lib`, `cargo clippy`, `pnpm check`.
- Thủ công: cài bản 0.1.6, bật Dev + cài hook → update lên bản mới → mở `~/.claude/settings.json`: hook đã mất, file `.bak` có, các hook khác còn.
- Chạy `install.sh --uninstall` trên máy vẫn còn hook → hook bị gỡ.

## Rủi ro
- Người dùng tự sửa URL hook (đổi port): vẫn khớp vì so `MARKER`.
- Claude Code đang chạy giữ settings cũ trong bộ nhớ: hook chết chỉ gây lỗi non-blocking (timeout 2s). Ghi chú trong release notes: "khởi động lại Claude Code".
