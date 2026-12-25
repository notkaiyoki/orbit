# Orbit

A lightweight, ultra-low-RAM native Windows screen, window, game, and audio
recorder. Built in Rust with no Electron, no Tauri, and no WebView2.

Orbit captures via the Windows Graphics Capture API, encodes with Media
Foundation's hardware encoder, and records audio through WASAPI — all while
staying under ~40 MB idle and ~100–120 MB while recording 720p/1080p.

## Features

### Capture
- **Full screen** — capture the entire primary or secondary monitor.
- **Window / app** — lock capture to a single window (`HWND`), even when other
  windows cover it (WGC handles occluded windows cleanly).
- **Custom region** — record a specific area of the screen.
- **Game** — high-priority window capture with minimal FPS hit.
- **Audio-only** — record just mic, just system sound, or both mixed.

### Encoding
- **Hardware H.264** via Media Foundation (Intel QuickSync / NVENC / AMF when
  available), MP4 container.
- **Zero-copy** Direct3D frame path — frames go straight from the GPU to the
  encoder with no CPU round-trip.
- **Bounded pipeline** — drops frames instead of queuing them in RAM when the
  encoder falls behind.

### Audio
- **Independent toggles** for system (desktop) audio and microphone.
- **Live mute** mid-recording (injects silence to preserve A/V sync).
- **Per-app loopback** (Windows 10 2004+) to record only a specific app's audio.
- **Device selectors** and independent volume sliders.

### UI
- Modern, minimalist dark interface (shadcn-inspired).
- Compact control bar with a prominent record button and quick target picker.
- Collapsible settings panel with tabbed sections.
- Live recording timer and pause/resume controls.

### Extras (all off by default, zero cost when disabled)
- Cursor effects (click ripples, highlight circle).
- Watermark overlay.
- Webcam picture-in-picture.
- FPS overlay for game recording.
- Time limit with auto-stop.

### Auto-update
- Checks the GitHub repository for new releases on launch and shows an
  in-app banner with a download link when a newer version is available.

## Requirements

- Windows 10 (1903+) or Windows 11, x86_64
- A GPU with WDDM 2.0+ (integrated graphics is fine)

## Build

```powershell
cargo build --release
```

The binary is written to `target/release/orbit.exe`. It is a standalone GUI
application (no console window) with the Orbit icon embedded.

### Installer

An NSIS installer script is provided at `installer/orbit.nsi`. To build the
`Orbit-Setup-<version>.exe` installer:

```powershell
makensis installer/orbit.nsi
```

The installer places Orbit in `%LOCALAPPDATA%\Programs\Orbit` and creates Start
menu and desktop shortcuts.

### Releases

The GitHub Actions workflow (`.github/workflows/release.yml`) automatically
builds `orbit.exe` and the NSIS installer, then attaches both to a GitHub
Release whenever a version tag (`v*`) is pushed.

## Usage

1. Launch `orbit.exe`.
2. Pick a capture target (full screen, window, region, game, or audio-only).
3. Press **Record**. Press **Stop** when done.

Recordings are saved to `%USERPROFILE%\Videos\Orbit` by default.

## Hotkeys

| Action                    | Default     |
| ------------------------- | ----------- |
| Start / Stop recording    | `F2`        |
| Pause / Resume recording  | `Shift+F2`  |
| Toggle microphone mute    | `F4`        |
| Toggle system sound mute  | `F5`        |
| Take screenshot           | `F3`        |

## Configuration

Orbit stores its settings as JSON at `%APPDATA%\Orbit\config.json`. The schema
covers capture target, recording options, game overlay, resize presets, sound,
GIF, screenshots, cursor effects, hotkeys, watermark, webcam, time limit, and
save location.

## Performance targets

| State                    | RAM          |
| ------------------------ | ------------ |
| Idle                     | < 40 MB      |
| Recording 720p/1080p     | 100–120 MB   |

## License

[MIT](LICENSE)
