# Brainstorm: tính năng Mac cho bản tiếp theo (2026-12-13)

## Bối cảnh
- Magic Notch v0.1.6, chỉ macOS, Tauri v2 + Svelte 5. Module hiện có: Media, System, Clipboard, Timer, Calendar, Dev.
- Ràng buộc giữ nguyên: RAM < 120MB, không telemetry, chỉ gọi mạng để check update, không Notification Center/Quick Launcher/Marketplace.

## Đã chốt
1. **Indicators hệ thống** (thêm mới)
2. **File Shelf + screenshot** (thêm mới)
3. **Gương trước cuộc họp** (thêm mới)
4. **Gỡ module Dev** (Claude Code monitor + git status)

## Đã loại
- Duyệt quyền Claude Code trên notch: bỏ, vì gỡ luôn Dev.
- Thay HUD âm lượng/độ sáng: cần CGEventTap + API riêng + hack OSDUIHelper, dễ hỏng.
- Hiện trên màn hình khóa: API riêng SkyLight, mong manh.
- Thời tiết: phải gọi mạng, trái cam kết privacy.
- Pin AirPods: API riêng, hoãn.

## Chi tiết

### 1. Indicators (module mới hoặc gộp vào System)
| Indicator | API | Quyền |
|---|---|---|
| Đổi bộ gõ VI/EN | `kTISNotifySelectedKeyboardInputSourceChanged` (distributed notification) + `TISCopyCurrentKeyboardInputSource` | không |
| Caps Lock | `NSEvent.modifierFlags` poll nhẹ hoặc IOHID | không |
| Mic đang dùng | CoreAudio `kAudioDevicePropertyDeviceIsRunningSomewhere` (listener) | không |
| Camera đang dùng | CoreMediaIO `kCMIODevicePropertyDeviceIsRunningSomewhere` | không |
| Tiến độ tải file | FSEvents trên ~/Downloads, theo dõi `.download`/`.crdownload`/`.part` | không (có thể cần quyền truy cập Downloads) |
- Hiện tạm khoảng 1.5s rồi thu lại, dùng chung activity queue có sẵn (`activity.rs`).
- Lưu ý: chỉ biết app nào đang dùng mic qua API riêng (macOS 14+ có `kAudioProcessProperty...`), V1 chỉ cần báo "mic đang bật".
- Ước lượng: 1–2 ngày.

### 2. File Shelf + screenshot
- Kéo vào: dùng sự kiện drag-drop của cửa sổ Tauri; island tự mở ra khi đang kéo file lại gần.
- Kéo ra: `tauri-plugin-drag` (CrabNebula) hoặc tự viết NSDraggingSource.
- Screenshot: đọc vị trí lưu bằng `defaults read com.apple.screencapture location` (mặc định là Desktop), FSEvents bắt file mới, đẩy lên shelf.
- Hành động: AirDrop/Share qua `NSSharingServicePicker` (objc2), Copy, Reveal in Finder, Xóa khỏi shelf.
- Shelf chỉ lưu đường dẫn, không copy file. Giới hạn khoảng 20 mục, tự dọn đường dẫn đã mất.
- Rủi ro: tương tác kéo thả với cửa sổ nonactivating panel trong notch; thumbnail ảnh lớn làm tăng RAM (dùng QLThumbnail, cache nhỏ).
- Ước lượng: 4–6 ngày.

### 3. Gương trước cuộc họp
- Kích hoạt: sự kiện Calendar có link họp, còn ≤ 2 phút; hoặc mở thủ công từ island.
- Cài đặt: dùng `getUserMedia` trong WKWebView (cần `NSCameraUsageDescription` + entitlement camera).
- Tắt camera ngay khi thu island lại, không giữ stream chạy nền (vì CPU/RAM và đèn xanh camera).
- Rủi ro: WKWebView trong Tauri có thể hỏi quyền camera mỗi lần; nếu vậy phải xử lý delegate `WKUIDelegate` media capture. Spike trước.
- Ước lượng: 1–2 ngày (+ spike).

### 4. Gỡ module Dev
- Xóa `src/modules/dev`, `src-tauri/src/modules/dev`, đăng ký trong registry, phần onboarding/settings liên quan, dòng Dev trong README.
- **Bắt buộc: migration cho người đang dùng.** Bản cũ đã cài hook vào `~/.claude/settings.json`. Bản mới khi khởi động lần đầu phải tự gỡ đúng hook của Magic Notch (khớp theo command/marker, không đụng hook khác), backup file trước khi sửa. Bản uninstall trong `install.sh` cũng phải gỡ hook này.
- Xóa socket/script hook nếu có.

## Thứ tự đề xuất
1. Gỡ Dev + migration hook (nhỏ, dọn đường)
2. Indicators
3. Spike camera WKWebView → Gương
4. File Shelf (lớn nhất, làm cuối)

## Tiêu chí thành công
- RAM tổng vẫn < 120MB khi bật đủ module; Indicators tắt thì không có listener nào chạy.
- Đổi bộ gõ hiện trên notch < 200ms.
- Kéo file vào/ra shelf hoạt động với Finder, Slack, Mail, trình duyệt.
- Sau update, `~/.claude/settings.json` không còn hook của Magic Notch, các hook khác giữ nguyên.
