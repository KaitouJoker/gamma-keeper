# Release v1.1.0

Incremental feature and UI polish release for **Gamma Keeper** (semantic version `v1.1.0` for backward-compatible feature additions and a UI layout fix over `v1.0.0`).

## What's New

- **Custom Fluent 2 Application Icon**
  - Added a multi-resolution Fluent 2 Windows icon (`assets/gamma-keeper.ico` containing 16×16, 32×32, 48×48, and 256×256 frames) embedded directly into the Windows PE `.exe` via `build.rs` and `winresource`.
  - Embedded a matching 64×64 RGBA8888 icon (`assets/icon_64.rgba`) into `src/main.rs` (`eframe::NativeOptions` / `egui::IconData`) for crisp window titlebar, Alt+Tab, and taskbar rendering without runtime image-decoding dependencies.
- **Seconds in Default Profile Filenames**
  - Updated the default profile save filename format from `gamma-profile-YYYYMMDD-HHMM.json` to `gamma-profile-YYYYMMDD-HHMMSS.json` (`%Y%m%d-%H%M%S`), preventing filename collisions when saving multiple gamma snapshots within the same minute.

## Fixes & Documentation

- **Compact Status / Completion Banner Layout**
  - Fixed `status_banner` layout in `src/ui_widgets.rs` and its placement below the header bar in `src/app.rs` so the notification banner strictly sizes to its wrapped message height plus compact inner margins instead of expanding vertically to fill available window height, keeping the Dismiss button cleanly right-aligned.
- **README Cleanup**
  - Removed release-notes hyperlinks from `README.md` and `README_KR.md`.
  - Updated documented default profile filenames (`gamma-profile-YYYYMMDD-HHMMSS.json`) and project structure trees to include `build.rs`, `assets/`, and `Release/Release v1.1.0.md`.

## Build Artifact

- Target: Windows x86_64 (`target\release\gamma-keeper.exe`)
- Minimum OS: Windows 10 / Windows 11
- License: GNU General Public License v3.0 (`LICENSE.txt`)
