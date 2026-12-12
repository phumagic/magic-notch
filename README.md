# Magic Notch for macOS

A lightweight Dynamic-Island-style widget that lives in your MacBook's notch (or at the top of the screen on Macs without one).
Hover, click or press **⌥ Space** to expand. Built with Tauri v2 + Svelte 5. Free, open source (MIT), no telemetry.

## Install

```bash
curl -fsSL https://raw.githubusercontent.com/phumagic/magic-notch/main/install.sh | bash
```

Uninstall (removes the app, LaunchAgent and data):

```bash
curl -fsSL https://raw.githubusercontent.com/phumagic/magic-notch/main/install.sh | bash -s -- --uninstall
```

Requires macOS 14 (Sonoma) or newer. No `sudo`: installs to `/Applications` if writable, otherwise `~/Applications`.

## Platforms

| Platform | Status |
|---|---|
| macOS 14+ (Apple Silicon & Intel) | Supported. |
| Windows 10/11 (x64) | Early build. Media and clipboard are not implemented yet; the Calendar module is macOS-only. |
| Linux (x86_64, X11 first) | Early build (AppImage + deb). Same gaps as Windows. Wayland has no reliable always-on-top overlay. |

### Windows (PowerShell)

```powershell
irm https://raw.githubusercontent.com/phumagic/magic-notch/main/install.ps1 | iex
```

Uninstall:

```powershell
& ([scriptblock]::Create((irm https://raw.githubusercontent.com/phumagic/magic-notch/main/install.ps1))) -Uninstall
```

Per-user install, no admin. The installer is not code-signed, so SmartScreen may warn; the script verifies SHA256.

### Linux

```bash
curl -fsSL https://raw.githubusercontent.com/phumagic/magic-notch/main/install.sh | bash
```

Installs the AppImage to `~/.local/bin` and adds a launcher entry (needs `libfuse2`; GNOME needs the AppIndicator
extension for the tray icon). Uninstall: same command with `bash -s -- --uninstall`. A `.deb` is also attached to each release.

## Modules

| Module | What it does | Permission |
|---|---|---|
| Media | Now playing, artwork, play/pause/next/prev (best effort, relies on a macOS workaround) | Automation (fallback only) |
| System | Battery & charging live activity, CPU, RAM, network, disk | none |
| Clipboard | Text/link/image history, search, pin, sensitive-data filtering | none |
| Timer | Pomodoro, countdown, stopwatch | Notifications |
| Calendar | Next events, meeting links, "starts in N min" | Calendar |
| Dev | Claude Code session monitor (running / waiting / done) + git status | none (installs a hook after you confirm the diff) |

Modules you turn off do not run in the background.

## About the "unsigned" app

This app is **not notarized by Apple** (no paid Apple Developer account yet). It is signed with a fixed self-signed
certificate so macOS keeps the permissions you grant across updates. Installing with the command above does not trigger
Gatekeeper (files downloaded with `curl` are not quarantined); the installer verifies SHA256 and the code signature.
The source is public and releases are built by public CI. Notarization and a Homebrew cask will follow when available.

## Privacy

No telemetry, no crash reporter, no network calls except checking GitHub for updates. Logs stay on your Mac
(`~/Library/Logs`) and never contain clipboard content or Claude hook payloads. Report bugs via Settings → About → "Báo lỗi".

## Development

```bash
pnpm install
./scripts/build-mediaremote.sh   # Media module framework
pnpm tauri dev
cd src-tauri && cargo test --lib
```

Release: push a tag `v*`. Required GitHub secrets: `SELF_SIGN_CERT_P12`, `SELF_SIGN_CERT_PASSWORD`,
`TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` (see `scripts/make-selfsigned-cert.sh`).

## License

MIT. See `LICENSE` and `THIRD_PARTY_LICENSES`.
