---
phase: 4
title: File Shelf + screenshot
status: pending
effort: 4–6 ngày
---

# Phase 4: File Shelf

## Bước 0 — Spike kéo thả (timebox 1 ngày, làm đầu tiên)
Island là NSPanel nonactivating (`tauri-nspanel`), `focus: false`, `transparent`. Cần xác minh:
1. **Kéo vào**: `onDragDropEvent` của Tauri (window `dragDropEnabled` mặc định true) có nhận `enter/over/drop` khi panel không active không? Lúc island đang compact (vùng nhỏ) có nhận drag-enter để mở rộng không? Nếu cửa sổ 720x380 trong suốt nhưng `ignoresMouseEvents` ở vùng ngoài island → drag có bị bỏ qua không?
2. **Kéo ra**: `tauri-plugin-drag` (crabnebula) `startDrag({item:[path], icon})` từ panel nonactivating có chạy không? Thả vào Finder/Slack/Mail/Chrome.
3. Nếu (1) hỏng: tự đăng ký `registerForDraggedTypes([NSPasteboardTypeFileURL])` trên content view của panel qua objc2.

Kết quả ghi vào `FINDINGS.md`. Nếu cả hai hướng đều không ổn → dừng phase, báo lại.

## Hành vi
- Kéo file lại gần notch → island mở rộng, hiện vùng "Thả vào đây". Thả → thêm vào shelf (tab Shelf).
- Shelf: lưới thumbnail + tên. Mỗi mục: kéo ra, Copy (file URL vào pasteboard), Share/AirDrop, Reveal in Finder, Xóa khỏi shelf. "Xóa hết".
- **Chỉ lưu đường dẫn**, không copy/move file. Mục có path không còn tồn tại → tự gỡ khi mở shelf.
- Tối đa 20 mục (FIFO, mục ghim không bị đẩy ra — YAGNI: bỏ ghim ở V1).
<!-- Updated: Validation Session 1 - shelf chỉ trong phiên; screenshot mặc định tắt -->
- Shelf **chỉ sống trong phiên** (giữ trong bộ nhớ backend), không persist. Thoát app là mất.
- Screenshot: setting `autoAddScreenshots: false` (mặc định tắt, người dùng tự bật trong Settings). Vị trí: `defaults read com.apple.screencapture location` (fallback `~/Desktop`), đọc lại khi module start. Watcher FSEvents dùng chung helper từ phase 2. File mới khớp tên screenshot (tiền tố localized "Screenshot"/"Ảnh màn hình", đuôi png/jpg/heic/mov) → thêm vào shelf + activity `{key:"shot", priority: Normal, ttl_ms: 4000, peek: true}` với thumbnail.
  - Bỏ qua file tạm `.Screenshot ...` (macOS ghi file ẩn trước rồi rename).
  - Không dựa vào tên: dùng metadata `kMDItemIsScreenCapture` (xattr `com.apple.metadata:kMDItemIsScreenCapture`) nếu đọc được — chính xác hơn tên localized.

## Thumbnail và RAM
- Dùng QuickLook `QLThumbnailGenerator` (objc2-quick-look-thumbnailing, kiểm tra crate) tạo ảnh 128px → PNG nhỏ → trả cho frontend qua command dạng base64 hoặc custom protocol. Cache trong bộ nhớ ≤ 20 ảnh nhỏ.
- **Không** nạp ảnh gốc vào webview (screenshot 5K sẽ tăng RAM mạnh). Fallback: icon file từ `NSWorkspace.iconForFile`.

## AirDrop / Share
- `NSSharingServicePicker` initWithItems:[NSURL] → `showRelativeToRect:ofView:preferredEdge:` với view của panel. Chạy trên main thread.
- Hoặc nút AirDrop trực tiếp: `NSSharingService(named: .sendViaAirDrop).perform(withItems:)`.
- Rủi ro: picker gắn với panel nonactivating có thể không hiện/không nhận click → spike cùng bước 0. Fallback: chỉ AirDrop trực tiếp.

## Quyền
- Đọc file người dùng kéo vào: không cần quyền (drag cấp quyền truy cập).
- Đọc thư mục screenshot (Desktop) để watch: có thể hiện TCC "Desktop folder" lần đầu. Chỉ xin khi bật `autoAddScreenshots`; giải thích trong onboarding/settings.
- (Không còn rủi ro đọc lại path cũ sau khởi động lại vì shelf chỉ trong phiên.)

## File cần tạo/sửa
- `src-tauri/src/modules/shelf/{mod.rs, store.rs (in-memory), screenshots.rs, thumbs.rs, share.rs}`
- `src/modules/shelf/{index.ts, Compact.svelte, Expanded.svelte, Settings.svelte, DropZone.svelte}`
- `src-tauri/src/island/*` nếu cần mở rộng island khi drag-enter (state machine trong `state.rs`).
- `Cargo.toml`: `tauri-plugin-drag`, crate objc2 cho QuickLook nếu cần. `package.json`: `@crabnebula/tauri-plugin-drag`.
- `capabilities/default.json`: quyền `drag:default`.
- `registry.rs`, `modules/mod.rs`, `src/modules/index.ts`, i18n, README, THIRD_PARTY_LICENSES.

## Kiểm tra
- Unit test: store FIFO 20, dedupe cùng path, gỡ path mất; nhận diện tên screenshot; parse `defaults` output.
- Thủ công: kéo vào từ Finder, Chrome (ảnh), Mail (attachment — có thể là file promise, ghi nhận nếu không hỗ trợ); kéo ra vào Finder, Slack, Mail, Chrome upload; AirDrop tới iPhone; Cmd+Shift+4 → hiện trên notch.
- RAM với 20 mục (có screenshot 5K) < 120MB tổng.

## Ngoài phạm vi
- File promise (kéo từ Mail/Photos có thể không có path thật): V1 bỏ qua, hiện thông báo "Không hỗ trợ nguồn này".
- Ghim mục, nhóm, đổi tên, nén zip.
