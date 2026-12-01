# Release v1.3.0

Feature release for **Gamma Keeper** (semantic version `v1.3.0` adding native Windows ICC `vcgt` reboot/unlock persistence and Windows Display Calibration conflict detection/mitigation over `v1.2.0`, with zero startup apps and zero logon delay).

## Why `v1.3.0`?

Windows GDI `SetDeviceGammaRamp` updates the active display adapter gamma LUT for the current session only. On systems where Windows Display Color Calibration (`dccw.exe`) was previously run, Windows stores a calibration profile (such as `CalibratedDisplayProfile-4.icc`) in Windows Color System (WCS) and the `Calibration Loader` scheduled task re-applies that old curve at logon and screen unlock—reverting both custom profiles and **Reset to Default (1.0)** changes after a reboot.

Instead of registering a background startup app, `v1.3.0` solves this natively through Windows Color System (WCS) without requiring Administrator UAC elevation for normal calibration applies or resets:
1. **Native Windows ICC (`vcgt`) Persistence:** Applying a gamma LUT generates and activates a standard per-user `GammaKeeper_*.icc` profile containing the exact 256×3 16-bit `vcgt` LUT, while **Reset to Default (1.0)** restores `sRGB Color Space Profile.icm` in `CURRENT_USER` scope.
2. **WCS Calibration Conflict Detection, 1-Click Clearing & Calibration Management Check:** Detects active non-Gamma-Keeper calibration profiles (`CalibratedDisplayProfile-*`), clears them per-user without UAC (`Clear Windows Calib.`), and alerts if global Windows Calibration Management is turned off.

## What's New

### Native Windows ICC (`vcgt`) Generator & WCS Per-User Persistence (`src/icc.rs`, `src/win32_gamma.rs`, `src/types.rs`)
- **ICC v2.4 `vcgt` Profile Builder (`src/icc.rs`):**
  - Added `build_vcgt_icc_profile` / `build_vcgt_icc_profile_in` generating a 4-byte aligned, big-endian ICC v2.4 monitor profile (`clro` / `mntr` / `RGB ` / `XYZ `, D50 PCS, standard `desc`, `cprt`, `wtpt`, `rXYZ`, `gXYZ`, `bXYZ`, `rTRC`, `gTRC`, `bTRC`, and `vcgt` table `gammaType=0`, `channels=3`, `entryCount=256`, `entrySize=2`).
  - Explicitly omits the `MS00` private tag so Windows `mscms.dll` / `Calibration Loader` applies the `vcgt` 256×3 16-bit LUT natively.
  - Added deterministic naming & identification helpers: `ramp_short_hash`, `gamma_keeper_profile_filename` (`GammaKeeper_<id>_<hash8>.icc`), `format_icc_description`, and `is_gamma_keeper_profile_name` (exposed via `LiveMonitor::is_persistent_gamma_keeper_icc()`).
- **Per-User WCS Apply & 1.0 Reset (`src/win32_gamma.rs`):**
  - Added `apply_and_persist_monitor_gamma` / `apply_and_persist_monitor_gamma_in`: applies the GDI ramp immediately via `SetDeviceGammaRamp` (with read-back verification), switches the monitor to per-user WCS management (`WcsSetUsePerUserProfiles(..., true)`), installs the generated `.icc` via `InstallColorProfileW`, associates and sets it as the `CURRENT_USER` default (`WcsAssociateColorProfileWithDevice`, `WcsSetDefaultColorProfile`), disassociates/uninstalls superseded `GammaKeeper_*.icc` and `CalibratedDisplayProfile*` profiles, and verifies the GDI LUT remains intact.
  - Added `reset_and_persist_monitor_gamma` / `reset_and_persist_monitor_gamma_in`: resets the GDI ramp to `GammaRamp::identity()` (`1.0`) and switches the per-user WCS default back to `sRGB Color Space Profile.icm` (`clear_monitor_wcs_calibration_in`).
  - Zero startup apps, zero `HKCU\...\Run` entries, zero `startup_state.json` files, and zero logon delay.

### Windows Display Calibration Detection, Clearing & Calibration Management Helper (`src/win32_gamma.rs`, `src/main.rs`)
- **WCS Calibration Detection:**
  - Added `#[serde(default)] pub wcs_calibration_profile: Option<String>` and `#[serde(default)] pub wcs_per_user: bool` to `LiveMonitor` (`src/types.rs`).
  - During monitor enumeration (`enumerate_monitors_in`), queries `WcsGetCalibrationManagementState`, `WcsGetUsePerUserProfiles(dev_id, CLASS_MONITOR)`, and `WcsGetDefaultColorProfile` against the monitor's `MONITOR\...` device ID (`EnumDisplayDevicesW`).
- **Per-User Clearing Without Admin UAC (`clear_monitor_wcs_calibration_in`):**
  - Enables `WcsSetUsePerUserProfiles(..., true)`, disassociates `CalibratedDisplayProfile*` and `GammaKeeper_*` profiles in `CURRENT_USER` scope, sets `sRGB Color Space Profile.icm` as the per-user default profile, and preserves the monitor's active GDI LUT.
- **Calibration Management Check & Legacy Startup Cleanup (`src/main.rs`, `src/win32_gamma.rs`):**
  - Added `is_wcs_calibration_management_enabled`, `enable_wcs_calibration_management_in`, and `enable_wcs_calibration_management_with_uac_in` (invoking `runas --enable-wcs-calibration` via `ShellExecuteExW` only if global `CalibrationManagementEnabled` is `0`).
  - Added `remove_legacy_startup_run_entry()` called silently on GUI launch—and if launched with legacy `--apply-startup`, removes any leftover `HKCU\...\Run\GammaKeeper` value and exits immediately with `Ok(())` without opening a window.

### Fluent 2 UI & Bilingual Support (`src/app.rs`, `src/ui_widgets.rs`, `src/i18n.rs`)
- **Persistent ICC & Conflict Badges:**
  - Monitors using an active `GammaKeeper_*.icc` profile display a green **Persistent ICC Active** (`영구 ICC 프로필 적용됨`) badge with the active `.icc` filename and explanation in the hover tooltip.
  - Monitors with an external calibration profile (such as `CalibratedDisplayProfile-4.icc`) display a **Windows Calibration Active** (`Windows 색 교정 활성`) warning badge, a **Clear Windows Calib.** (`Windows 교정 해제`) button beside **Reset to Default (1.0)**, and a dismissible conflict warning banner.
- **Calibration Management Warning Banner (`action_status_banner`):**
  - When `!is_wcs_calibration_management_enabled()`, displays a top dismissible warning banner with an **Enable Calibration Management (Admin)** (`Windows 색 교정 관리 켜기 (관리자)`) button.
- Added full Korean and English localization strings in `src/i18n.rs` for persistent ICC feedback, WCS conflict controls, Calibration Management prompts, and Win32 ICC/WCS diagnostics.

## Build Artifact

- Target: Windows x86_64 (`target\release\gamma-keeper.exe`)
- Minimum OS: Windows 10 / Windows 11
- License: GNU General Public License v3.0 (`LICENSE.txt`)
