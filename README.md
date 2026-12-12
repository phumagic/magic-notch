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

## Modules

| Module | What it does | Permission |
|---|---|---|
| Media | Now playing, artwork, play/pause/next/prev (best effort, relies on a macOS workaround) | Automation (fallback only) |
| System | Battery & charging live activity, CPU, RAM, network, disk | none |
| Indicators | Keyboard input source (VI/EN), Caps Lock, mic/camera in use, download progress. EVKey/OpenKey/GoTiengViet are not system input sources, so their VI/EN toggle is not shown | none (Downloads folder prompt once) |
| Clipboard | Text/link/image history, search, pin, sensitive-data filtering | none |
| Timer | Pomodoro, countdown, stopwatch | Notifications |
| Calendar | Next events, meeting links, "starts in N min" | Calendar |

Modules you turn off do not run in the background.

Upgrading from 0.1.x: the Dev module was removed. On first launch the app removes the Claude Code hook it
may have added to `~/.claude/settings.json` (a backup is kept next to it); restart Claude Code afterwards.
`install.sh --uninstall` also removes it.

## About the "unsigned" app

This app is **not notarized by Apple** (no paid Apple Developer account yet). It is signed with a fixed self-signed
certificate so macOS keeps the permissions you grant across updates. Installing with the command above does not trigger
Gatekeeper (files downloaded with `curl` are not quarantined); the installer verifies SHA256 and the code signature.
The source is public and releases are built by public CI. Notarization and a Homebrew cask will follow when available.

## Privacy

No telemetry, no crash reporter, no network calls except checking GitHub for updates. Logs stay on your Mac
(`~/Library/Logs`) and never contain clipboard content. Report bugs via Settings → About → "Báo lỗi".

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
