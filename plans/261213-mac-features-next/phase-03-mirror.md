---
phase: 3
title: Spike camera WKWebView + Gương trước cuộc họp
status: pending
effort: 0.5 ngày spike + 1.5 ngày
---

# Phase 3: Gương trước cuộc họp

## Bước 0 — Spike (bắt buộc, timebox 0.5 ngày)
Câu hỏi cần trả lời:
1. `navigator.mediaDevices.getUserMedia({video:true})` trong webview Tauri (WKWebView, origin `tauri://localhost`) có chạy không?
2. Có hỏi quyền mỗi lần mở không? (WKWebView mặc định hỏi theo origin; macOS 12+ có `WKUIDelegate webView:requestMediaCapturePermissionForOrigin:...` để tự grant.)
3. Đèn camera có tắt ngay khi `track.stop()` không?
4. RAM tăng bao nhiêu khi stream 640x360?

Cần thêm trước khi spike:
- `Info.plist`: `NSCameraUsageDescription` = "Magic Notch dùng camera để bạn soi lại mình trước cuộc họp. Hình ảnh không được lưu hay gửi đi."
- `entitlements.plist`: `com.apple.security.device.camera` = true (cần cho hardened runtime khi ký).

Kết quả:
- **OK** → làm bằng webview (đơn giản nhất).
- **Hỏi quyền liên tục** → set WKUIDelegate tự grant qua objc2 (Tauri v2 cho truy cập `WKWebView` qua `webview.with_webview`). Kiểm tra wry hiện có override delegate này chưa (wry ≥0.4x có sẵn grant cho media capture — xác minh).
- **Không chạy** → fallback AVCaptureSession + AVCaptureVideoPreviewLayer gắn vào NSPanel. Tốn hơn ~2 ngày; cân nhắc hoãn tính năng.

Ghi kết quả spike vào `FINDINGS.md`.

## Thiết kế
- Không làm module riêng: là **tính năng của Calendar** + một nút mở tay. Lý do: chỉ có ý nghĩa gắn với cuộc họp; tránh thêm tab.
  - Setting Calendar: `mirrorBeforeMeeting: true`, `mirrorLeadMinutes: 2`.
- Trigger tự động: Calendar backend đã biết sự kiện kế tiếp có meeting link. Khi còn ≤ `mirrorLeadMinutes` và chưa trigger cho event id đó → push activity `{key:"mirror:<eventId>", priority: High, peek: true, compact:{kind:"mirror-offer"}}`. <!-- Updated: Validation Session 1 - đã chốt chỉ hiện nút --> **Không tự bật camera** (đã chốt); island hiện nút "Soi gương" + "Tham gia". Bấm mới bật camera. (Tự bật camera khi chưa bấm gì là đáng sợ với người dùng.)
- Mở tay: nút gương trong Expanded của Calendar (và có thể phím tắt sau, YAGNI).
- View: `src/modules/calendar/Mirror.svelte`, video lật ngang (`transform: scaleX(-1)`), bo góc, kích thước vừa island mở rộng. Nút "Tham gia" (mở link) và "Đóng".
- Tắt camera: khi island thu lại, khi đóng, khi bấm Tham gia, hoặc sau 60s không tương tác. Gọi `stream.getTracks().forEach(t => t.stop())` trong `onDestroy`.
- Báo cho Indicators bỏ qua camera của chính app: emit event `mirror://active` true/false; indicators đọc cờ chung (AtomicBool trong state) trước khi push "cam".

## File cần sửa
- `src-tauri/Info.plist`, `src-tauri/entitlements.plist`
- `src-tauri/src/modules/productivity/calendar/*` (setting + push activity offer)
- `src/modules/calendar/{Expanded.svelte, Compact.svelte, Mirror.svelte}`
- Có thể `src-tauri/src/island/panel.rs` (nếu cần delegate WKUIDelegate)
- i18n vi/en

## Kiểm tra
- Đèn xanh camera tắt trong ≤ 1s sau khi thu island.
- Không trigger lại cho cùng event; event bị xóa/dời → không trigger.
- Từ chối quyền camera → hiện hướng dẫn mở System Settings, không lỗi trắng.
- RAM khi đang soi gương ghi vào FINDINGS; sau khi đóng phải về mức cũ (±10MB).
