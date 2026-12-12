---
phase: 2
title: Module Indicators (bộ gõ, Caps Lock, mic/camera, tải file)
status: completed
effort: 1.5–2 ngày
---

# Phase 2: Module Indicators

## Quyết định
- Module mới `indicators` (tách khỏi System để bật/tắt riêng, và để từng indicator có setting on/off).
- Chỉ dùng activity hub, không có tab Expanded riêng (hoặc Expanded đơn giản liệt kê trạng thái hiện tại). `ModuleView.Expanded` bắt buộc → làm view nhỏ hiển thị trạng thái + toggle nhanh.
- Không cần quyền TCC nào.

## Settings
```json
{ "inputSource": true, "capsLock": true, "micCamera": true, "downloads": true }
```

## Từng indicator

### 1. Bộ gõ VI/EN
- Lắng nghe `NSDistributedNotificationCenter` tên `com.apple.Carbon.TISNotifySelectedKeyboardInputSourceChanged`.
- Đọc nguồn hiện tại: `TISCopyCurrentKeyboardInputSource` + `TISGetInputSourceProperty(kTISPropertyLocalizedName / kTISPropertyInputSourceID)` qua FFI tới framework Carbon (khai báo `extern "C"` thủ công, link `-framework Carbon`). Không có crate objc2 cho TIS.
- **Lưu ý tiếng Việt**: EVKey/OpenKey/GoTiengViet không phải input source TIS, chúng tự bật/tắt bên trong. Chỉ bắt được bộ gõ Vietnamese của Apple và các IME thật (Unikey dùng IMK như input source thì bắt được). Spike 1 giờ: kiểm tra EVKey có phát notification nào không (`defaults read` của EVKey / distributed notification). Nếu không bắt được thì ghi rõ hạn chế trong README. <!-- Updated: Validation Session 1 - chấp nhận hạn chế, không làm adapter riêng cho EVKey/OpenKey -->Không viết adapter riêng cho từng app gõ.
- Activity: `{key:"input", priority: High, ttl_ms: 1500, peek: false, compact: {kind:"input", label:"VI"}}`. Nhãn: lấy 2 ký tự từ ID (`com.apple.keylayout.ABC` → "EN", Vietnamese → "VI"), fallback tên localized cắt ngắn.
- Chống nhấp nháy: chỉ push khi ID thực sự khác lần trước.

### 2. Caps Lock
- `NSEvent.addGlobalMonitorForEventsMatchingMask(.flagsChanged)` **cần quyền Accessibility/Input Monitoring** → tránh.
- Thay bằng: poll `CGEventSourceFlagsState(kCGEventSourceStateHIDSystemState)` mỗi 250ms, kiểm tra `kCGEventFlagMaskAlphaShift`. Không cần quyền, rẻ. Chỉ poll khi indicator bật.
<!-- Updated: Validation Session 1 - Caps Lock là chấm nhỏ Ambient, hiện suốt lúc bật -->
- Activity: bật → `{key:"caps", priority: Ambient, ttl_ms: null}`: chấm nhỏ hiện suốt khi Caps bật, không đè media/timer. Tắt → `clear_activity("caps")`, không flash.

### 3. Mic / camera đang dùng
- Mic: CoreAudio `AudioObjectAddPropertyListenerBlock` trên default input device, property `kAudioDevicePropertyDeviceIsRunningSomewhere`. Đổi default device → đăng ký lại (listener `kAudioHardwarePropertyDefaultInputDevice`).
- Camera: CoreMediaIO `kCMIODevicePropertyDeviceIsRunningSomewhere` trên mọi device video, listener tương tự. Dùng FFI/`objc2-core-audio` nếu có (kiểm tra crates.io `objc2-core-audio`, `objc2-core-media-io`), không thì `extern "C"`.
- **Loại trừ chính mình**: khi Gương (phase 3) bật camera, không báo camera.
- Activity: `{key:"mic"|"cam", priority: High, ttl_ms: null}`, chấm cam (mic) / xanh (camera) ở compact phải. Clear khi tắt.
- Không cố lấy tên app dùng mic (API riêng / process tap) — YAGNI.

### 4. Tiến độ tải file
- FSEvents (crate `notify` với backend FSEvents, hoặc `fsevent-sys`) trên `~/Downloads`, không đệ quy.
- Theo dõi file `*.crdownload` (Chrome), `*.download` (Safari, là bundle thư mục), `*.part` (Firefox). Khi file tạm xuất hiện → activity "Đang tải tên-file". Khi biến mất và có file cùng tên gốc → flash "Đã tải xong" 3s (`peek: true`), click mở Reveal in Finder.
- **Không có % thật** (không biết tổng dung lượng), trừ Safari: `.download/Info.plist` có `DownloadEntryProgressBytesSoFar` / `DownloadEntryProgressTotalToLoad`. V1: Safari có %, còn lại hiện kích thước đang tăng.
- Quyền: đọc `~/Downloads` từ app không sandbox có thể hiện hộp thoại TCC "Downloads folder" lần đầu. Chấp nhận; chỉ đăng ký watcher khi setting bật. Tách watcher thành helper dùng chung để phase 4 dùng lại (screenshot folder).

## File cần tạo/sửa
- `src-tauri/src/modules/indicators/{mod.rs, input_source.rs, caps.rs, av_usage.rs, downloads.rs}`
- `src-tauri/src/platform/fswatch.rs` (helper FSEvents dùng chung) — hoặc trong `platform.rs` hiện có.
- `src/modules/indicators/{index.ts, Compact.svelte, Expanded.svelte, Settings.svelte}`
- `registry.rs`, `modules/mod.rs`, `src/modules/index.ts`, i18n vi/en, README bảng Modules.
- `build.rs` hoặc `#[link(name = "Carbon", kind = "framework")]`, `CoreAudio`, `CoreMediaIO`.

## Threading
- Callback từ CoreAudio/CMIO chạy thread riêng → gửi qua `tokio::sync::mpsc` vào task trong `ctx.spawn`. Khi `stop()`: gỡ listener (`AudioObjectRemovePropertyListenerBlock`) — task bị abort **không** tự gỡ listener, phải làm trong `Module::stop`.
- Distributed notification observer cần run loop: đăng ký trên main thread (`app.run_on_main_thread`), lưu token để remove khi stop.

## Kiểm tra
- Unit test: map input source ID → nhãn; parse tên file tải (`a.zip.crdownload` → `a.zip`); state machine download (xuất hiện/biến mất).
- Thủ công: đổi bộ gõ bằng Ctrl+Space; bật Caps; mở Photo Booth (camera), Voice Memos (mic); tải file bằng Chrome và Safari.
- Bật/tắt module 10 lần → `running_tasks("indicators") == 0` sau khi tắt, không rò listener (log đếm).
