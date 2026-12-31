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

## Supported Compositors & Distros

PixelPerch works on **any Linux distro** running a Wayland compositor that implements `wlr-layer-shell` (`zwlr_layer_shell_v1`):

| Compositor | Status | Notes |
|---|---|---|
| **Niri** | Full support | Includes automatic fullscreen dodge via `$NIRI_SOCKET` |
| **Hyprland** | Supported | Full layer-shell overlay & click-through |
| **Sway / River / LabWC / Wayfire** | Supported | Full layer-shell overlay & click-through |
| **KDE Plasma (Wayland)** | Supported | Supports `wlr-layer-shell` |
| **GNOME (Mutter)** | Not supported | GNOME does not implement `wlr-layer-shell` |

## Build & Install

### 1. Install dependencies

- **Arch Linux:** `sudo pacman -S rust gtk4 libadwaita`
- **Fedora:** `sudo dnf install rust cargo gtk4-devel libadwaita-devel libxkbcommon-devel`
- **Ubuntu / Debian:** `sudo apt install cargo libgtk-4-dev libadwaita-1-dev libxkbcommon-dev`
- **openSUSE Tumbleweed:** `sudo zypper install rust cargo gtk4-devel libadwaita-devel libxkbcommon-devel`

*(Optional runtime tools: `wl-clipboard` for the Clipboard tab; `wireplumber` / `brightnessctl` / `networkmanager` / `bluez` for the Controls tab.)*

### 2. Build & install

```bash
git clone https://github.com/eliasdevsxd/PixelPerch-linux
cd PixelPerch-linux
./packaging/install.sh
```

This builds `pixelperch` and `pixelperch-settings`, installs both to `~/.local/bin/`, installs the systemd user unit, and adds **PixelPerch Settings** to your app launcher.

*(Make sure `~/.local/bin` is in your `$PATH`, or run `~/.local/bin/pixelperch` directly.)*

### Prebuilt Release (no Rust toolchain needed)

Download `pixelperch-linux-x86_64.tar.gz` from [Releases](https://github.com/eliasdevsxd/PixelPerch-linux/releases) (when published), extract it, and copy `pixelperch` and `pixelperch-settings` into `~/.local/bin/`.

## Autostart

Pick the one that matches your compositor (or use systemd on any desktop):

- **Niri** (`~/.config/niri/config.kdl`):
  ```kdl
  spawn-at-startup "pixelperch"
  ```
- **Hyprland** (`~/.config/hypr/hyprland.conf`):
  ```ini
  exec-once = pixelperch
  ```
- **Sway** (`~/.config/sway/config`):
  ```
  exec pixelperch
  ```
- **KDE Plasma / Any distro (systemd):**
  ```bash
  systemctl --user enable --now pixelperch
  ```

## Configuration

Open **PixelPerch Settings** from your app launcher, click the **⚙** icon inside the expanded island, or edit `~/.config/pixelperch/config.toml` directly (edits reload live).

## Distribution Packaging

- **Arch Linux:** [`packaging/arch/PKGBUILD`](packaging/arch/PKGBUILD)
- **Systemd user unit:** [`packaging/pixelperch.service`](packaging/pixelperch.service)

## Licence

[MIT](LICENSE). Brand logos in `assets/brands/` belong to their respective owners (see [`assets/brands/LICENSE.txt`](assets/brands/LICENSE.txt)).
