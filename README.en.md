<div align="center">

# ATK Status

**Native, ultra-lightweight cross-platform Rust tray monitor for the ATK A9 Ultra Max 2.0 mouse (8K Nano Dongle-L)**

[![Release](https://img.shields.io/github/v/release/muriloscolari/atk-status?style=flat-square&color=F07C38&label=Release)](https://github.com/muriloscolari/atk-status/releases/latest)
[![Platforms](https://img.shields.io/badge/Platforms-Linux%20%7C%20Windows-74AEF2?style=flat-square)](https://github.com/muriloscolari/atk-status/releases/latest)
[![Rust](https://img.shields.io/badge/Rust-GPUI-161512?style=flat-square&logo=rust)](https://github.com/muriloscolari/atk-status)
[![License](https://img.shields.io/badge/License-MIT-5CCB87?style=flat-square)](LICENSE)

<p>
  <a href="README.md"><img src="https://img.shields.io/badge/Ler%20em%20Portugu%C3%AAs-PT--BR-F07C38?style=flat-square" alt="Ler em Português" /></a>
  &nbsp;|&nbsp; <strong>🇺🇸 English</strong>
</p>

</div>

---

**ATK Status** is a native system-tray utility written in **Rust** that talks directly to the **ATK A9 Ultra Max 2.0** mouse over the **COMPX** HID protocol — supporting both **2.4GHz Wireless (8K Nano Dongle-L)** and **USB Wired** modes, with no browser tab, no Electron, and no bloated OEM suite.

It is engineered to run permanently in the background with **near-zero CPU and RAM usage** and **0 FPS impact** while gaming.

---

## Key Features

### Automatic Profile Switching (Desktop vs. Games)
- Assign a default **Desktop profile** and **Games profile**.
- **Automatic game detection:** recognizes games launched through Steam, Epic Games, Riot Games, Xbox/GOG/EA/Ubisoft, Lutris, Heroic, Wine/Proton, and Unreal Engine shipping binaries.
- **Custom per-app rules:** pick any currently running program (or type an executable name like `cs2.exe` or `blender`) and bind it to a dedicated profile.
- Preserves your gaming profile on `Alt+Tab` and automatically restores your Desktop profile when the game exits.

### Cross-OS Dual-Boot Battery Tracking (Linux + Windows)
- Tracks battery level, real awake active time (excluding mouse sleep and powered-off gaps), and charge cycles in an append-only `battery_history.jsonl` log.
- **Zero-config dual-boot sync:**
  - On **Windows**, logs are stored in `%APPDATA%\atk-status\battery_history.jsonl`.
  - On **Linux**, automatically detects mounted Windows partitions (e.g. `/mnt/Windows/Users/<user>/AppData/Roaming/atk-status`) and reads/writes **the exact same file** out of the box.
  - If the Windows partition is temporarily unmounted or read-only, Linux falls back to a local mirror and merges offline entries back automatically once writable again.
  - You can also configure any custom shared folder (shared data drive, Syncthing, OneDrive, etc.).
- **Dedicated Battery analytics tab:**
  - Estimated active drain rate (`%/h`).
  - Estimated remaining active runtime and full-charge (100%) projection.
  - Total active usage time with **Linux vs. Windows** split.
  - Day-of-week consumption bar chart (`Mon` – `Sun`) and last 7 days breakdown.
- **Zero gaming overhead:** 99.9% of background worker ticks perform only an in-memory integer check (zero allocations, zero disk I/O); writes a single ~100-byte line every 2 minutes or on a 1% battery drop. Statistics are only computed on demand when the settings window is open.

### Native On-Demand GPUI Settings Window
- Built with **GPUI** (`gpui` + `gpui-component`) using native GPU acceleration (Vulkan on Linux, Direct3D 11 on Windows) and an understated dark hardware-instrument theme (**Rim**).
- Launches as an on-demand subprocess (`--settings`) — closing the window frees **100% of GUI RAM/VRAM**.
- Customize profile names & colors (full HSLA/Hex picker + quick presets), game/app rules, battery telemetry, language, and updates in real time.

### Automatic System Language Detection (EN / PT-BR)
- Automatically detects your OS language (`LANG`/`LC_MESSAGES` on Linux, `GetUserDefaultUILanguage` on Windows).
- Can also be manually switched between **Auto**, **Português**, and **English** under **Profiles → Tray & system**.

### Native Linux (KDE Plasma) & Windows Integration
- **Multi-DPI vector icons** (`resvg` + `tiny-skia`) with two styles: *ATK Mouse + Battery Ring* or *Minimal Badge*.
- **Linux / KDE Plasma:** native `StatusNotifierItem` (`ksni`), Breeze icons, Plasma OSD on profile switch, low-battery notification (`≤ 15%`), `kdialog` quick pickers, and XDG autostart.
- **Windows 10 / 11:** native dark-mode tray context menus, crisp multi-size PNG-in-ICO rendering, Win32 color picker, and Registry autostart.

### Built-in Auto-Updater (GitHub Releases)
- Checks GitHub Releases in the background and installs new versions automatically (silent Inno Setup upgrade preserving your install path on Windows; atomic replacement / `pkexec` on Linux).

---

## Installation

### Windows (Recommended — Setup Installer)
1. Download **`ATK-Status-Setup.exe`** from the [Releases](https://github.com/muriloscolari/atk-status/releases/latest) page.
2. Run the installer: defaults to `C:\Program Files\ATK Status` (custom folder supported), creates Start Menu shortcuts, and offers autostart on Windows login.
3. Future updates are downloaded and installed automatically in the background.

*(A standalone portable binary `atk-status-windows-x86_64.exe` is also provided on each release.)*

### Linux (Automated Installer / Updater)
Run the command below — it lets you pick the install directory (default `/opt/atk-status`, or `~/.local/bin`), detects existing installs to upgrade in place, sets up the `udev` HID rule, creates desktop/autostart entries, and launches in the tray:

```bash
curl -fsSL https://raw.githubusercontent.com/muriloscolari/atk-status/main/install.sh | bash
```

Unattended install into a custom folder:
```bash
curl -fsSL https://raw.githubusercontent.com/muriloscolari/atk-status/main/install.sh | bash -s -- --dir ~/.local/bin --yes
```

---

## CLI Commands

```bash
atk-status                           # Launch the system tray app
atk-status --settings                # Open the GPUI settings window
atk-status --settings --tab battery  # Open directly on the Battery stats tab
atk-status --probe                   # Mouse/dongle HID & game-detection diagnostics
atk-status --battery-stats           # Print synced Linux/Windows battery stats
atk-status --check-update            # Check GitHub Releases for a newer version
```

---

## Legacy Edition (`egui` — No Vulkan Required)

If you run Linux on hardware or a VM without Vulkan support and prefer the smaller legacy `egui` interface, both source code and prebuilt binaries remain permanently available:

- **Source code:** [`legacy-egui`](https://github.com/muriloscolari/atk-status/tree/legacy-egui) branch
- **Legacy binaries (`v0.3.1`):** [Release v0.3.1 (egui)](https://github.com/muriloscolari/atk-status/releases/tag/v0.3.1) (`ATK-Status-Setup.exe`, `atk-status-windows-x86_64.exe`, and `atk-status-linux-x86_64`)

---

## Building from Source

```bash
# Requires latest Rust stable (1.100+)
# Linux: install libudev-dev, libhidapi-dev, libwayland-dev, libxkbcommon-dev, libfontconfig1-dev, libvulkan-dev
cargo build --release
```

Licensed under the [MIT](LICENSE) license.
