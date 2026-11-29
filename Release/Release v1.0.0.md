# Release v1.0.0

Initial public release of **Gamma Keeper** (`gamma-keeper` crate `v0.1.0`), a standalone Windows desktop utility built in Rust for backing up and selectively restoring per-monitor 256-entry RGB gamma LUTs.

## Highlights

- **Per-Monitor Win32 Gamma Backup & Restore**
  - Captures and applies 256-entry 16-bit per-channel (`R`/`G`/`B`) gamma LUTs via `GetDeviceGammaRamp` and `SetDeviceGammaRamp`.
  - Runs immediate read-back verification after `SetDeviceGammaRamp` (tolerance check and unchanged-ramp detection) to surface silent rejections caused by HDR, Windows Night Light, OS safety heuristics, or driver overrides.
  - Supports one-click per-monitor reset back to the linear `1.0` identity ramp (`GammaRamp::identity()`).
- **Persistent Hardware Identification & Auto-Matching**
  - Enumerates active displays using `QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS)`, `DisplayConfigGetDeviceInfo`, `EnumDisplayMonitors`, `GetMonitorInfoW`, and `EnumDisplayDevicesW` (`EDD_GET_DEVICE_INTERFACE_NAME`).
  - Automatically matches live monitors against saved profiles in 3 unique priority passes:
    1. Persistent hardware device interface path (`monitor_device_path`)
    2. EDID friendly monitor name (`friendly_name`)
    3. GDI display slot (`gdi_device_name`, e.g. `\\.\DISPLAY1`)
  - Allows manual dropdown overrides and per-monitor enable/disable checkboxes for selective or batch restoration.
- **Portable JSON Profile Format (`format_version: 1`)**
  - Exports all readable monitors with RFC 3339 timestamps and optional notes to human-readable JSON (defaulting to `%USERPROFILE%\Documents\GammaKeeper\gamma-profile-YYYYMMDD-HHMM.json`).
  - Validates schema version and 256-entry RGB LUT integrity on load.
- **Fluent 2 Light / Dark GUI & Gamma Curve Preview**
  - Built with `eframe` / `egui` `0.37.0` (`wgpu`) and native Windows `Segoe UI` + `Malgun Gothic` fonts.
  - Visualizes 256-step RGB LUT curves, midtone gamma estimates (`R γ / G γ / B γ`), deviation badges, and dashed-current vs. solid-target overlays.
  - Flags displays with Windows HDR (`advancedColorEnabled`) active.
- **Automatic Windows Language Detection & Bilingual UI (Korean / English)**
  - Detects the user's Windows UI language via `GetUserDefaultUILanguage` (with `GetUserDefaultLocaleName` fallback) on first run and provides a persistent in-app `한국어` / `English` switcher (alongside Light/Dark theme persistence) stored in `%APPDATA%\gamma-keeper\config\settings.json`.

## Build Artifact

- Target: Windows x86_64 (`target\release\gamma-keeper.exe`)
- Minimum OS: Windows 10 / Windows 11
- License: GNU General Public License v3.0 (`LICENSE.txt`)
