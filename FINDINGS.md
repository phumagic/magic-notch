# Findings (Phase 0 gộp vào Phase 1, 2026-12-12)

Đo trên MacBook có notch, macOS 15.7.1, bản release bundle (`pnpm tauri build --bundles app`):
- Panel trong suốt ở notch, trên menu bar; hover mở / rời thì thu lại: ĐẠT (xem bằng screenshot).
- Notch rect đọc đúng (safeAreaInsets + auxiliaryTop*Area). Màn không notch: rect giả — chưa thử máy thật.
- Now Playing: perl + MediaRemoteAdapter nạp được trong bundle (macOS 15.7). Chưa test 6 nguồn phát.
- RAM idle (footprint): main 23MB + WebContent ~23-30MB + GPU 13MB + Networking 5MB ≈ 95MB (< 120MB). CPU idle 0.0%.
- Chưa kiểm: click menu bar ngoài vùng island, fullscreen/Spaces/Mission Control, self-signed giữ quyền TCC qua update, hook Claude thật.
- Gate: GO (không phải chuyển Swift).
