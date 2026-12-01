# Gamma Keeper

[한국어 문서 (README_KR.md)](README_KR.md)

**Gamma Keeper** is a lightweight, standalone Windows desktop utility written in Rust for backing up and selectively restoring per-monitor 256-entry RGB gamma lookup tables (LUTs).

It is designed for workflows where Windows Display Color Calibration (`dccw.exe`) or custom GPU gamma curves get wiped by GPU driver clean reinstalls, Windows updates, or monitor topology changes.

---

## Key Features

- **Per-Monitor Gamma Backup & Restore (`GetDeviceGammaRamp` / `SetDeviceGammaRamp`)**
  - Reads and writes 256-entry 16-bit per-channel (`R` / `G` / `B`) Windows GDI gamma LUTs for each active display.
  - Performs immediate **read-back verification** after `SetDeviceGammaRamp` to detect silent OS, HDR, Night Light, or driver rejections instead of reporting false success.
  - Includes a one-click **Reset to Default (1.0)** action per monitor (`GammaRamp::identity()`).
- **Multi-Tier EDID & GPU Connector Hardware Matching (`QueryDisplayConfig` + Registry EDID)**
  - Uses Win32 `QueryDisplayConfig` (`QDC_ONLY_ACTIVE_PATHS`), `DisplayConfigGetDeviceInfo`, `EnumDisplayMonitors`, `EnumDisplayDevicesW` (`EDD_GET_DEVICE_INTERFACE_NAME`), and `Win32_System_Registry` (`HKLM\SYSTEM\CurrentControlSet\Enum\DISPLAY\<PnP>\<Inst>\Device Parameters\EDID`) to gather each monitor's invariant hardware identity, GPU connector port (`DisplayPort #0`, `HDMI #0`, etc.), PnP Hardware ID (`pnp_id`), EDID friendly name, persistent device interface path (`\\?\DISPLAY#...`), GDI slot (`\\.\DISPLAY1`), desktop coordinates (`desktop_origin`), resolution, primary status, and HDR state.
  - Parses raw VESA EDID bytes (`parse_edid_identity`) to extract the monitor's invariant **EDID Serial**—preferring VESA `0xFF` ASCII serial descriptors over numeric `edid[12..16]` and rejecting dummy placeholders (`0x00000000`, `0x01010101`, `0xFFFFFFFF`)—alongside a deterministic 64-character SHA-256 **EDID Hash** fingerprint (`edid_hash`).
  - Automatically matches live monitors against saved profiles using a 6-pass unique assignment algorithm so higher-priority matches are never stolen by lower-priority rules, even when Nvidia/GPU driver reinstalls regenerate `monitor_device_path` instance UIDs or shift GDI display numbers:
    1. **EDID Serial** (`edid_serial` + `pnp_id` when present — uniquely distinguishes identical-model monitors across driver reinstalls and port swaps)
    2. **Hardware ID** (`monitor_device_path`, case-insensitive)
    3. **EDID Fingerprint** (1:1 unambiguous SHA-256 `edid_hash` among remaining candidates, skipping duplicate EDIDs)
    4. **GPU Connector Port** (same `pnp_id` / `friendly_name` + unique `(output_technology, connector_instance)` — distinguishes identical-EDID units with missing/dummy serials on different GPU ports)
    5. **Model Name** (EDID `friendly_name`, breaking ties among identical models by `desktop_origin`, `resolution`, and `is_primary`)
    6. **Display Slot** (`gdi_device_name`, e.g., `\\.\DISPLAY1`)
  - Displays EDID serial (`SN: ...`) and GPU connector port badges directly in monitor cards and restore dropdowns (with full PnP ID, EDID hash, and device path in hover tooltips) so even identical monitors can be identified at a glance.
- **Portable JSON Profiles & Selective Per-Monitor Restore**
  - Saves all readable monitors into a single human-readable JSON file (`format_version: 1`) with an RFC 3339 timestamp and optional user note.
  - Restores either all checked monitors in batch or an individual monitor on demand—even remapping a saved profile onto a different connected monitor.
- **Native Windows ICC (`vcgt`) Reboot & Unlock Persistence (Zero Startup Apps)**
  - Applying a gamma profile (single or batch) immediately applies the GDI LUT via `SetDeviceGammaRamp` (with read-back verification) **and** generates a standard big-endian ICC v2.4 monitor profile (`src/icc.rs`, `GammaKeeper_<id>_<hash8>.icc`) containing the exact 256×3 16-bit `vcgt` table (without an `MS00` tag so `mscms.dll` / Windows `Calibration Loader` applies `vcgt` natively).
  - Without requiring Administrator UAC, background services, or `HKCU\...\Run` startup entries—and with **zero logon delay**—Gamma Keeper enables per-user WCS management (`WcsSetUsePerUserProfiles(..., true)`), installs the profile (`InstallColorProfileW`), associates it (`WcsAssociateColorProfileWithDevice`), and activates it in `CURRENT_USER` scope (`WcsSetDefaultColorProfile`), while cleaning up older `GammaKeeper_*.icc` / `CalibratedDisplayProfile*` associations.
  - Clicking **Reset to Default (1.0)** restores the linear `1.0` GDI LUT and switches the monitor's per-user WCS default back to `sRGB Color Space Profile.icm` (`reset_and_persist_monitor_gamma_in`) so reboots and unlocks stay linear `1.0`.
  - Automatically checks `WcsGetCalibrationManagementState`: if Windows Display Calibration management is disabled on the PC, a top dismissible warning banner offers a 1-click button (`--enable-wcs-calibration` via UAC `runas` when needed) to enable it.
  - Any leftover legacy `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\GammaKeeper` entry from older versions is removed silently on launch (and if Windows invokes `--apply-startup`, it cleans the legacy entry and exits immediately with no GUI window).
- **Windows Display Calibration (`CalibratedDisplayProfile-*`) Conflict Detection & 1-Click Clearing**
  - Queries Windows Color System (`WcsGetCalibrationManagementState`, `WcsGetUsePerUserProfiles`, `WcsGetDefaultColorProfile`) per monitor (`MONITOR\...`) to detect whether the active per-user/system ICC profile is a Gamma Keeper persistent profile (`GammaKeeper_*.icc`, shown as a **Persistent ICC Active** badge with filename tooltip) or an external calibration profile such as `CalibratedDisplayProfile-4.icc` (from `dccw.exe` / `Calibration Loader`).
  - When a non-Gamma-Keeper calibration profile like `CalibratedDisplayProfile-*` is active, Gamma Keeper shows a **Windows Calibration Active** warning badge, a dismissible conflict warning banner, and a 1-click **Clear Windows Calib.** button on affected monitor cards.
  - Clearing switches the monitor to per-user WCS management (`WcsSetUsePerUserProfiles`), disassociates `CalibratedDisplayProfile*` in `CURRENT_USER` scope, and overrides the per-user default with `sRGB Color Space Profile.icm` **without requiring Administrator UAC**.
- **Live RGB Gamma Curve Visualization**
  - Draws the 256-step R/G/B LUT curves against a 1.0 linear reference line, estimates per-channel midtone gamma (`R γ / G γ / B γ`), and previews saved vs. current curves (solid target curve overlaid on dashed current curve).
- **Fluent 2 GUI & Automatic Bilingual Support (English / Korean)**
  - Clean Fluent 2 Light and Dark themes using native Windows `Segoe UI` and `Malgun Gothic` fonts.
  - Automatically detects the Windows UI language (`GetUserDefaultUILanguage`) on first launch and provides an in-app **한국어 / English** language switcher persisted across restarts.

---

## Tech Stack

- **Language:** Rust (Edition 2024)
- **GUI:** `eframe` / `egui` `0.37.0` (`wgpu` renderer)
- **Win32 APIs:** `windows` `0.62.2` (`Win32_Foundation`, `Win32_Graphics_Gdi`, `Win32_Devices_Display`, `Win32_System_Registry`, `Win32_UI_ColorSystem`, `Win32_Globalization`)
- **File Dialogs & Config:** `rfd` `0.18.0`, `directories` `6.0.0`
- **Serialization & Time:** `serde`, `serde_json`, `chrono`

---

## Build & Run

### Prerequisites

- **OS:** Windows 10 or Windows 11
- **Toolchain:** Rust & Cargo (Edition 2024 compatible; tested with Rust 1.100.0)

### Commands

```powershell
git clone https://github.com/KaitouJoker/gamma-keeper.git
cd gamma-keeper

# Run unit tests (including non-destructive display enumeration smoke check)
cargo test

# Build optimized release binary
cargo build --release
```

The compiled executable is written to:

```text
target\release\gamma-keeper.exe
```

You can launch it directly or run:

```powershell
cargo run --release
```

---

## Usage Workflow

1. **Calibrate & Back Up:** Calibrate your displays (e.g., via Windows `dccw.exe`), open Gamma Keeper, optionally enter a note (e.g., *"Calibration before Nvidia driver reinstall"*), and click **Save Current...** to export a `.json` profile.
   - Default save folder: `%USERPROFILE%\Documents\GammaKeeper\`
   - Default filename format: `gamma-profile-YYYYMMDD-HHMMSS.json`
2. **Load Profile:** After reinstalling graphics drivers or changing monitor connections, click **Load Profile...** and select your saved `.json` file. Gamma Keeper automatically matches monitors across 6 priority tiers: EDID Serial, Hardware ID, EDID Fingerprint, GPU Connector Port, Model Name, and Display Slot.
3. **Inspect & Restore (With Native ICC Persistence):** Review the overlaid RGB gamma curves, adjust per-monitor checkboxes or dropdown mappings if desired, and click **Apply to This Monitor** (single) or **Apply Gamma to Selected** (batch). Gamma Keeper applies the LUT immediately and installs/activates a per-user `GammaKeeper_*.icc` (`vcgt`) profile in Windows Color System so it persists across reboots and unlocks with no startup app.
4. **Reset or Clear Old Windows Calibration:** Click **Reset to Default (1.0)** on any monitor card to restore a linear `1.0` ramp and switch Windows back to `sRGB Color Space Profile.icm`. If a monitor card shows **Windows Calibration Active** (`CalibratedDisplayProfile-*.icc`), you can click **Clear Windows Calib.** to override it per-user without UAC. If a top banner indicates Windows Calibration Management is disabled on your PC, click **Enable Calibration Management (Admin)** once so Windows loads ICC `vcgt` curves on sign-in.

---

## Profile JSON Format & App Settings

Saved profiles use schema `format_version: 1` (the hardware identity and connector metadata fields added in `v1.2.0` use `#[serde(default)]`, preserving full backward compatibility with profiles saved in `v1.0.0` and `v1.1.0`):

```json
{
  "format_version": 1,
  "created_at": "2026-11-30T18:15:00+09:00",
  "note": "Before NVIDIA driver reinstall",
  "monitors": [
    {
      "friendly_name": "AORUS FI27Q-X",
      "monitor_device_path": "\\\\?\\DISPLAY#GBT270E#...",
      "gdi_device_name": "\\\\.\\DISPLAY1",
      "pnp_id": "GBT270E",
      "edid_serial": "20490B002169",
      "edid_hash": "a3f1c8...64-char-sha256-hex...",
      "connector_label": "DisplayPort #0",
      "output_technology": 10,
      "connector_instance": 0,
      "desktop_origin": [0, 0],
      "resolution": [2560, 1440],
      "is_primary": true,
      "ramp": {
        "red": [0, 257, "... 256 u16 entries ..."],
        "green": [0, 257, "... 256 u16 entries ..."],
        "blue": [0, 257, "... 256 u16 entries ..."]
      }
    }
  ]
}
```

User preferences (selected UI language and Light/Dark theme mode) are stored in:

```text
%APPDATA%\gamma-keeper\config\settings.json
```

Persistent per-monitor `vcgt` ICC profiles (`GammaKeeper_*.icc`) are installed into the Windows Color directory (`%SystemRoot%\System32\spool\drivers\color\`) and associated per-user via Windows Color System (`CURRENT_USER` scope).

---

## Windows Limitations & Caveats

- **HDR Mode (`advancedColorEnabled`):** When Windows HDR is active on a monitor, Windows and display drivers generally block or ignore GDI `GetDeviceGammaRamp` / `SetDeviceGammaRamp`. Gamma Keeper detects HDR via `DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO` and displays an **HDR On** warning badge. Turn off HDR before backing up or restoring GDI gamma LUTs.
- **Volatile Raw GDI LUT vs. Native ICC `vcgt` & Calibration Loader:** Raw `SetDeviceGammaRamp` calls alone are volatile across reboots, sleep/wake cycles, UAC prompts, or unlocks, and an older `dccw.exe` profile (`CalibratedDisplayProfile-*.icc`) will overwrite your ramp when Windows `Calibration Loader` runs. Gamma Keeper eliminates this by installing and activating a native `GammaKeeper_*.icc` (`vcgt`) profile in per-user WCS—so Windows itself maintains your curve across reboots and unlocks with zero startup apps. (Note: exclusive fullscreen games or Windows Night Light may still temporarily override adapter LUTs while active; Windows Calibration Management must also be enabled on the PC for `vcgt` loading at logon.)
- **OS Safety Validation:** Windows rejects flat, non-monotonic, or extreme gamma curves in `SetDeviceGammaRamp`. Gamma Keeper verifies the resulting LUT via read-back and reports any silent rejection.

---

## Project Structure

```text
├── Cargo.toml
├── Cargo.lock
├── LICENSE
├── LICENSE.txt
├── README.md
├── README_KR.md
├── Release/
│   ├── Release v1.0.0.md
│   ├── Release v1.1.0.md
│   ├── Release v1.2.0.md
│   └── Release v1.3.0.md
├── assets/
│   ├── gamma-keeper.ico  # Multi-resolution Fluent 2 Windows application icon
│   └── icon_64.rgba      # Raw 64x64 RGBA8888 icon for eframe window/taskbar
├── build.rs              # Embeds Windows PE icon resource into the executable
└── src/
    ├── main.rs         # Win32 subsystem entry point, --enable-wcs-calibration & legacy cleanup
    ├── lib.rs          # Library module exports
    ├── app.rs          # Main two-pane Fluent 2 GUI, persistent ICC status & WCS banners
    ├── ui_widgets.rs   # Cards, badges, action banners & 256-step RGB curve renderer
    ├── theme.rs        # Fluent 2 Light/Dark palettes & Windows font loading
    ├── settings.rs     # Windows UI language detection & JSON settings persistence
    ├── icc.rs          # Big-endian ICC v2.4 monitor profile & vcgt 256x3 LUT generator
    ├── i18n.rs         # Korean / English localization strings
    ├── types.rs        # GammaRamp, LiveMonitor, SavedMonitor, GammaProfile & EDID parsing
    ├── win32_gamma.rs  # DisplayConfig/GDI/Registry EDID, WCS ICC persistence & gamma read/write
    └── profile_io.rs   # JSON profile validation, file I/O & 6-pass monitor matching
```

---

## License

Licensed under the [GNU General Public License v3.0](LICENSE.txt).
