# Release v1.2.0

Feature release for **Gamma Keeper** (semantic version `v1.2.0` for new backward-compatible EDID and GPU connector hardware matching capabilities over `v1.1.0`).

## Why `v1.2.0`?

When performing an Nvidia clean driver reinstall (or using DDU / updating GPU drivers), Windows frequently regenerates the PnP device instance segment inside `monitor_device_path` (e.g., `\\?\DISPLAY#GBT270E#<new_instance_uid>#{guid}`) and reassigns GDI slot names (`gdi_device_name`, such as swapping `\\.\DISPLAY1` and `\\.\DISPLAY2`).

Previously, when `monitor_device_path` changed after a driver reinstall, multi-monitor setups—especially dual identical-model monitors sharing the same `friendly_name`—could no longer be distinguished reliably by `HardwareId` or `DisplaySlot` alone.

## What's New

### Invariant EDID & GPU Connector Hardware Identification
- **Direct Windows Registry EDID Extraction (`Win32_System_Registry`)**
  - Added `"Win32_System_Registry"` to the `windows` crate features in `Cargo.toml` (with zero new external crate dependencies).
  - `src/win32_gamma.rs` parses `<PnP>` and `<Instance>` segments from `monitor_device_path` and reads the raw VESA EDID binary blob directly from `HKLM\SYSTEM\CurrentControlSet\Enum\DISPLAY\<PnP>\<Inst>\Device Parameters\EDID` via `RegOpenKeyExW` / `RegQueryValueExW` / `RegCloseKey` (wrapped in an RAII `RegKeyGuard`). Missing or unreadable registry entries fall back gracefully to `None` without breaking display enumeration.
- **VESA EDID Identity Parsing (`parse_edid_identity` in `src/types.rs`)**
  - Extracts the 3-letter manufacturer + 4-hex-digit product PnP ID (`pnp_id`, from `edid[8..12]` or `parse_pnp_id_from_path`).
  - Extracts the monitor's invariant **EDID Serial** (`edid_serial`), preferring non-empty VESA `0xFF` ASCII serial descriptors in `edid[54..126]` over 32-bit numeric serials (`edid[12..16]`), while rejecting common firmware dummy placeholders (`0x00000000`, `0x01010101`, `0xFFFFFFFF`) and all-zero strings.
  - Computes a deterministic lowercase 64-character SHA-256 **EDID Fingerprint Hash** (`edid_hash`) over the raw EDID bytes.
- **DisplayConfig GPU Connector & Desktop Origin Metadata**
  - Captures `output_technology` (`outputTechnology`), `connector_instance` (`DISPLAYCONFIG_TARGET_DEVICE_NAME.connectorInstance`), and a human-readable `connector_label` (e.g., `DisplayPort #0`, `HDMI #0`, `eDP #0`, `USB-C DP #0`), along with `desktop_origin` (`MONITORINFOEXW.rcMonitor.{left, top}`).

### Upgraded 6-Pass Auto-Matching (`src/profile_io.rs`)
`auto_match_monitors` now matches live displays against saved profiles across 6 unique priority passes so higher-confidence hardware matches are never stolen by lower-priority heuristics:
1. **EDID Serial (`MatchKind::EdidSerial`):** Matches non-empty `edid_serial` (and `pnp_id` when both are present, case-insensitive). Reliably distinguishes identical-model monitors across GPU driver reinstalls and even physical port swaps.
2. **Hardware ID (`MatchKind::HardwareId`):** Exact case-insensitive `monitor_device_path` match.
3. **EDID Fingerprint (`MatchKind::EdidFingerprint`):** Matches `edid_hash` only when 1:1 unique among remaining unmatched live and saved monitors, preventing blind collisions when two identical units share identical EDID bytes.
4. **GPU Connector Port (`MatchKind::ConnectorPort`):** Matches same model (`pnp_id` or `friendly_name`) plus unique `(output_technology, connector_instance)`, distinguishing identical-EDID units with missing or dummy serials connected to different GPU ports.
5. **Model Name (`MatchKind::FriendlyName`):** Matches `friendly_name` with tie-breaking scored by `desktop_origin`, `resolution`, and `is_primary`.
6. **Display Slot (`MatchKind::DisplaySlot`):** Fallback match by GDI slot (`gdi_device_name`).

### Backward-Compatible JSON Schema (`format_version: 1`)
- `LiveMonitor` and `SavedMonitor` in `src/types.rs` add `pnp_id`, `edid_serial`, `edid_hash`, `connector_label`, `output_technology`, `connector_instance`, and `desktop_origin` annotated with `#[serde(default)]`.
- Profiles saved in `v1.0.0` and `v1.1.0` without these fields continue to load cleanly with zero breaking changes.

### UI Visibility & Bilingual Localization
- **Live Monitor & Restore Cards:** Displays `SN: <edid_serial>` (when present) and `connector_label` (e.g., `DisplayPort #0`, `HDMI #0`) directly in left-pane live monitor cards, right-pane restore mapping cards, and saved-monitor dropdown labels so identical-model monitors are immediately distinguishable even manually.
- **Hardware Hover Tooltips & Match Badges:** Hovering hardware metadata shows `PnP ID`, `EDID Serial`, `Connector`, shortened `EDID Hash`, and full `Device Path`. Added Korean and English labels and `MatchKind` badges (`EdidSerial`, `EdidFingerprint`, `ConnectorPort`) in `src/i18n.rs`.

## Fixes

- **Consistent Monitor Card Heights (`src/app.rs`):** Replaced `Layout::right_to_left(Align::Center)` inside `fluent_card` action rows with `Layout::right_to_left(Align::Min)` (plus `ui.set_width(ui.available_width())` and `Layout::left_to_right(Align::Min)`), preventing the first monitor card in both panes from expanding to fill the entire `ScrollArea` viewport height.
- **Saved Profile Summary Wrapping & Clipping (`src/app.rs`, `src/ui_widgets.rs`):** Switched the loaded profile's `Saved monitors` list to a vertical stack of full-width-bounded wrapping chips, added `.truncate()` to the per-monitor target profile `ComboBox`, and used `.extend()` in `status_badge_response` so short status pills never wrap mid-word.

## Build Artifact

- Target: Windows x86_64 (`target\release\gamma-keeper.exe`)
- Minimum OS: Windows 10 / Windows 11
- License: GNU General Public License v3.0 (`LICENSE.txt`)
