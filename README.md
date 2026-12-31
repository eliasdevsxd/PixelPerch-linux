<div align="center">

<img src="assets/logo.png" width="84" alt="PixelPerch logo">

# PixelPerch (Linux / Wayland)

**A pure-Rust Dynamic-Island-style notch for Linux Wayland compositors (`niri`, Hyprland, Sway, River, KDE Plasma).**

Inspired by and adapted from [Rover1218/PixelPerch](https://github.com/Rover1218/PixelPerch) (MIT).

</div>

## Screenshots

| | |
|---|---|
| **Music & Album Cover**<br>![Music](Docs/Screenshots/Screenshot%202026-12-31%205.52.16%20PM.png) | **Quick Controls**<br>![Controls](Docs/Screenshots/Screenshot%202026-12-31%205.53.22%20PM.png) |
| **AI Launcher**<br>![AI](Docs/Screenshots/Screenshot%202026-12-31%205.53.07%20PM.png) | **Todo List**<br>![Todo](Docs/Screenshots/Screenshot%202026-12-31%205.52.31%20PM.png) |
| **Notes**<br>![Notes](Docs/Screenshots/Screenshot%202026-12-31%205.53.17%20PM.png) | **Closed Notch**<br>![Closed](Docs/Screenshots/Screenshot%202026-12-31%205.52.01%20PM.png) |
| **GTK4 Settings (Appearance)**<br>![Settings Appearance](Docs/Screenshots/Screenshot%202026-12-31%205.53.41%20PM.png) | **GTK4 Settings (Tabs & AI)**<br>![Settings Tabs](Docs/Screenshots/Screenshot%202026-12-31%205.53.54%20PM.png) |

## Features

- **Pure Rust, single binary:** Built on `smithay-client-toolkit` (`wlr-layer-shell`), `tiny-skia`, `cosmic-text`, `resvg`, and `zbus`—no Electron, no GTK runtime dependency.
- **Click-through outside the pill:** Dynamically updates Wayland `wl_region` input masks so windows underneath stay responsive.
- **Spring physics & hanging notch shoulders:** Under-damped spring resize animations and concave top-edge shoulders.
- **Compositor-aware (`niri` IPC):** Listens to `$NIRI_SOCKET` to dodge fullscreen windows automatically (gracefully falls back on other Wayland compositors).
- **Tabs included:**
  - **Music:** MPRIS D-Bus playback info, fetched album cover art (`mpris:artUrl`), vector play/pause/prev/next controls, animated equalizer bars & sine-wave progress bar.
  - **Todo:** Interactive task checklist persisted to `~/.local/share/pixelperch/todo.json`.
  - **Clipboard:** Wayland clipboard history (`wl-paste` / `wl-copy`) persisted to `~/.local/share/pixelperch/clipboard.json`.
  - **AI:** Customizable quick-launch grid of 14 assistants using bundled brand SVGs (`assets/brands/`) plus custom URLs.
  - **Notes:** Click-to-type scratchpad auto-saved to `~/.local/share/pixelperch/notes.json`.
  - **Controls:** Quick toggles & steppers for PipeWire volume, brightness, Wi-Fi, Bluetooth, and battery status.
- **Native GTK4 + libadwaita Settings App (`pixelperch-settings` or ⚙ button):** Theme presets, native colour pickers, opacity slider, hanging/floating shape, behaviour, tab toggles, and AI customization with instant live reload.
- **Live Dictation Pill:** Integrates with local `whisper.cpp` push-to-talk (`Listening...` → `Transcribing...` → `Copied`).

## Build & Install

### Option 1: From source (recommended)

Requirements:
- Rust toolchain (`rustup` or distro `rust`/`cargo` package)
- `gtk4` and `libadwaita` development libraries (for `pixelperch-settings`)
  - **Arch Linux:** `sudo pacman -S rust gtk4 libadwaita`
  - **Fedora:** `sudo dnf install rust cargo gtk4-devel libadwaita-devel`
  - **Ubuntu / Debian:** `sudo apt install cargo libgtk-4-dev libadwaita-1-dev libxkbcommon-dev`
- Optional runtime tools: `wl-clipboard` (Clipboard tab), `wireplumber` / `brightnessctl` / `networkmanager` / `bluez-utils` (Controls tab)

```bash
git clone https://github.com/eliasdevsxd/PixelPerch-linux
cd PixelPerch-linux
./packaging/install.sh
```

This builds both `pixelperch` and `pixelperch-settings`, installs them to `~/.local/bin/`, and adds **PixelPerch Settings** to your app launcher.

### Option 2: Prebuilt Release (no Rust needed)

Download `pixelperch-linux-x86_64.tar.gz` from [Releases](https://github.com/eliasdevsxd/PixelPerch-linux/releases), extract it, and copy `pixelperch` and `pixelperch-settings` to `~/.local/bin/`.

### Autostart in `niri` (`~/.config/niri/config.kdl`)

```kdl
spawn-at-startup "pixelperch"
```

### Configuration

Created automatically on first run at `~/.config/pixelperch/config.toml`.

## Distribution Packaging

- **Arch Linux:** `packaging/arch/PKGBUILD`
- **All distros:** Prebuilt static/release tarballs or AppImage via GitHub Releases (`target/release/pixelperch`), plus `cargo install`.
- **Systemd user unit:** `packaging/pixelperch.service`

## Licence

[MIT](LICENSE). Brand logos in `assets/brands/` belong to their respective owners (see `assets/brands/LICENSE.txt`).
