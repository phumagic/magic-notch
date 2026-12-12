---
title: Magic Notch — bản tiếp theo (gỡ Dev, Indicators, Gương, File Shelf)
status: in-progress
created: 2026-12-13
source: plans/reports/brainstorm-261213-mac-features.md
---

# Plan: Magic Notch bản tiếp theo

## Mục tiêu
Gỡ module Dev an toàn cho người đang dùng. Thêm 3 tính năng Mac: Indicators, Gương trước cuộc họp, File Shelf + screenshot.

## Ràng buộc (không đổi)
- Chỉ macOS 14+, Tauri v2 + Svelte 5, island là NSPanel (`tauri-nspanel`).
- RAM tổng < 120MB khi bật đủ module. Module tắt thì không có listener hay task nào chạy (đã đảm bảo qua `ModuleCtx::spawn` / `abort_all`).
- Không telemetry. Chỉ gọi mạng để check update.
- Thêm module = folder `src-tauri/src/modules/<id>` + folder `src/modules/<id>` + 1 dòng trong `registry::all_modules` và `src/modules/index.ts`.

## Các phase
| # | Phase | File | Ước lượng | Phụ thuộc |
|---|---|---|---|---|
| 1 | Gỡ Dev + migration hook | [phase-01-remove-dev.md](phase-01-remove-dev.md) | 0.5–1 ngày | — |
| 2 | Module Indicators | [phase-02-indicators.md](phase-02-indicators.md) | 1.5–2 ngày | 1 |
| 3 | Spike camera + Gương trước cuộc họp | [phase-03-mirror.md](phase-03-mirror.md) | 0.5 ngày spike + 1.5 ngày | 1 |
| 4 | File Shelf + screenshot | [phase-04-file-shelf.md](phase-04-file-shelf.md) | 4–6 ngày | 1, 2 (dùng chung watcher FSEvents) |

Phát hành: gộp 1+2 thành một bản (0.2.0). Phase 3 và 4 có thể đi bản sau nếu spike gặp vấn đề.

## Tiến độ
- [x] Phase 1 — gỡ Dev, migration hook (khởi động + `--remove-claude-hook` + install.sh)
- [x] Phase 2 — Indicators (bộ gõ, Caps Lock, mic/camera, tải file). Lệch so với plan: mic/camera/Caps dùng polling (1s/250ms) thay listener để stop chỉ cần abort task; mic dùng process object CoreAudio (macOS 14) để không báo nhầm khi AirPods chỉ phát nhạc; mic + camera gộp 1 activity `av`.
- [x] Thêm: Clipboard bật mặc định cho người dùng mới.
- [ ] Phase 3 — Gương (cần spike camera thủ công)
- [ ] Phase 4 — File Shelf (cần spike kéo thả thủ công)

## Rủi ro chính
1. **Hook cũ treo lại sau khi gỡ Dev**: Claude Code sẽ gọi URL chết mỗi sự kiện. Phase 1 bắt buộc có migration và chạy được cả khi người dùng gỡ app.
2. **Camera trong WKWebView** (phase 3): có thể bị từ chối hoặc hỏi quyền liên tục. Spike quyết định đi tiếp hay chuyển sang AVFoundation native.
3. **Kéo thả với NSPanel nonactivating** (phase 4): drop vào panel không focus có thể không nhận sự kiện. Phải spike ngay đầu phase 4.
4. RAM tăng do thumbnail và camera: đo trước/sau mỗi phase.

## Validation Log

### Session 1 — 2026-12-13 (6 câu)
| Chủ đề | Quyết định |
|---|---|
| Phát hành | 0.2.0 = phase 1+2; Gương và File Shelf đi bản sau |
| Caps Lock | Chấm nhỏ hiện suốt lúc bật, priority Ambient, tắt thì mất |
| Gương | Trước họp chỉ hiện nút "Soi gương" + "Tham gia"; bấm mới bật camera |
| File Shelf lưu | Chỉ trong phiên, không persist qua khởi động lại |
| EVKey/OpenKey không bắt được | Chấp nhận, ghi hạn chế trong README |
| Screenshot tự thêm | Mặc định tắt |

## Tiêu chí hoàn thành
- `cargo test --lib` xanh, `pnpm check` sạch.
- Sau update, `~/.claude/settings.json` không còn hook có `/claude/hook`, các hook khác và các key khác giữ nguyên byte-for-byte về nội dung JSON.
- Đổi bộ gõ hiện trên notch < 200ms.
- Kéo file vào/ra shelf hoạt động với Finder, Slack, Mail, Chrome/Safari.
- RAM (Activity Monitor, Memory) < 120MB với mọi module bật, idle 5 phút.
