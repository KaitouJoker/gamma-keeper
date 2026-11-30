use std::collections::HashMap;
use std::mem::{size_of, zeroed};

use windows::Win32::Devices::Display::{
    DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO, DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
    DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, DISPLAYCONFIG_DEVICE_INFO_HEADER,
    DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO, DISPLAYCONFIG_MODE_INFO,
    DISPLAYCONFIG_OUTPUT_TECHNOLOGY_COMPONENT_VIDEO,
    DISPLAYCONFIG_OUTPUT_TECHNOLOGY_COMPOSITE_VIDEO,
    DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED,
    DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EXTERNAL,
    DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_USB_TUNNEL, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DVI,
    DISPLAYCONFIG_OUTPUT_TECHNOLOGY_D_JPN, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_HD15,
    DISPLAYCONFIG_OUTPUT_TECHNOLOGY_HDMI, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INDIRECT_VIRTUAL,
    DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INDIRECT_WIRED, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL,
    DISPLAYCONFIG_OUTPUT_TECHNOLOGY_LVDS, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_MIRACAST,
    DISPLAYCONFIG_OUTPUT_TECHNOLOGY_OTHER, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_SDI,
    DISPLAYCONFIG_OUTPUT_TECHNOLOGY_SDTVDONGLE, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_SVIDEO,
    DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EMBEDDED, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EXTERNAL,
    DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_SOURCE_DEVICE_NAME, DISPLAYCONFIG_TARGET_DEVICE_NAME,
    DISPLAYCONFIG_VIDEO_OUTPUT_TECHNOLOGY, DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes,
    QDC_ONLY_ACTIVE_PATHS, QueryDisplayConfig,
};
use windows::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    CreateDCW, DISPLAY_DEVICEW, DeleteDC, EnumDisplayDevicesW,
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFOEXW,
};
use windows::Win32::System::Registry::{
    HKEY, HKEY_LOCAL_MACHINE, KEY_READ, REG_BINARY, REG_VALUE_TYPE, RegCloseKey, RegOpenKeyExW,
    RegQueryValueExW,
};
use windows::Win32::UI::ColorSystem::{GetDeviceGammaRamp, SetDeviceGammaRamp};
use windows::core::{BOOL, PCWSTR, w};

use crate::i18n;
use crate::settings::{Language, detect_windows_language};
use crate::types::{GammaRamp, LiveMonitor, parse_edid_identity, parse_pnp_id_from_path};

const MONITORINFOF_PRIMARY_FLAG: u32 = 1;
const EDD_GET_DEVICE_INTERFACE_NAME: u32 = 0x1;
const READBACK_TOLERANCE: u16 = 512;

/// RAII wrapper for a Win32 GDI Display Device Context (`CreateDCW` / `DeleteDC`).
struct DisplayDc {
    hdc: HDC,
}

impl DisplayDc {
    fn open(gdi_device_name: &str, lang: Language) -> Result<Self, String> {
        let wide = to_wide_null(gdi_device_name);
        let hdc = unsafe {
            CreateDCW(
                w!("DISPLAY"),
                PCWSTR(wide.as_ptr()),
                PCWSTR::null(),
                None,
            )
        };
        if hdc.is_invalid() {
            return Err(i18n::text(lang).dc_open_error(gdi_device_name));
        }
        Ok(Self { hdc })
    }
}

impl Drop for DisplayDc {
    fn drop(&mut self) {
        if !self.hdc.is_invalid() {
            unsafe {
                let _ = DeleteDC(self.hdc);
            }
        }
    }
}

/// RAII wrapper for a Win32 Registry key (`RegOpenKeyExW` / `RegCloseKey`).
struct RegKeyGuard(HKEY);

impl Drop for RegKeyGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = RegCloseKey(self.0);
            }
        }
    }
}

#[derive(Debug, Default, Clone)]
struct DisplayConfigMeta {
    friendly_name: String,
    monitor_device_path: String,
    connector_label: String,
    output_technology: Option<u32>,
    connector_instance: Option<u32>,
    hdr_enabled: bool,
}

#[derive(Debug, Clone)]
struct GdiMonitorEntry {
    gdi_device_name: String,
    desktop_origin: [i32; 2],
    resolution: [u32; 2],
    is_primary: bool,
}

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn from_wide_slice(slice: &[u16]) -> String {
    let end = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
    String::from_utf16_lossy(&slice[..end])
}

fn format_connector_label(
    tech: DISPLAYCONFIG_VIDEO_OUTPUT_TECHNOLOGY,
    connector_instance: Option<u32>,
) -> String {
    let base = match tech {
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EXTERNAL => "DisplayPort",
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED => "eDP",
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_USB_TUNNEL => "USB-C DP",
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_HDMI => "HDMI",
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DVI => "DVI",
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_HD15 => "VGA",
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL => "Internal",
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_LVDS => "LVDS",
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EXTERNAL => "UDI",
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EMBEDDED => "UDI (Internal)",
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_MIRACAST => "Miracast",
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INDIRECT_WIRED => "Indirect Wired",
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INDIRECT_VIRTUAL => "Virtual",
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_SDI => "SDI",
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_COMPONENT_VIDEO => "Component",
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_COMPOSITE_VIDEO => "Composite",
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_SVIDEO => "S-Video",
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_SDTVDONGLE => "SDTV",
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_D_JPN => "D-Terminal",
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_OTHER => return match connector_instance {
            Some(inst) => format!("Other #{inst}"),
            None => String::new(),
        },
        _ => "Display",
    };

    match connector_instance {
        Some(inst) => format!("{base} #{inst}"),
        None => base.to_string(),
    }
}

/// Parses `\\?\DISPLAY#<PnP>#<Instance>#{guid}` into `(<PnP>, <Instance>)`.
fn parse_display_interface_segments(monitor_device_path: &str) -> Option<(&str, &str)> {
    let trimmed = monitor_device_path.trim();
    if trimmed.is_empty() {
        return None;
    }
    let cleaned = trimmed
        .strip_prefix(r"\\?\")
        .or_else(|| trimmed.strip_prefix(r"\\.\"))
        .unwrap_or(trimmed);

    let mut parts = cleaned.split('#');
    let prefix = parts.next()?;
    let pnp = parts.next()?.trim();
    let inst = parts.next()?.trim();
    if !prefix.eq_ignore_ascii_case("DISPLAY") || pnp.is_empty() || inst.is_empty() {
        return None;
    }
    if [pnp, inst]
        .iter()
        .any(|seg| seg.contains('\\') || seg.contains('/') || seg.contains(".."))
    {
        return None;
    }
    Some((pnp, inst))
}

/// Reads the raw EDID binary blob from
/// `HKLM\SYSTEM\CurrentControlSet\Enum\DISPLAY\<PnP>\<Inst>\Device Parameters\EDID`.
fn read_edid_from_registry(monitor_device_path: &str) -> Option<Vec<u8>> {
    let (pnp, inst) = parse_display_interface_segments(monitor_device_path)?;
    let subkey = format!(r"SYSTEM\CurrentControlSet\Enum\DISPLAY\{pnp}\{inst}\Device Parameters");
    let wide_subkey = to_wide_null(&subkey);

    let mut hkey = HKEY::default();
    let open_err = unsafe {
        RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(wide_subkey.as_ptr()),
            None,
            KEY_READ,
            &mut hkey,
        )
    };
    if open_err != ERROR_SUCCESS || hkey.is_invalid() {
        return None;
    }
    let guard = RegKeyGuard(hkey);

    let mut value_type = REG_VALUE_TYPE::default();
    let mut byte_len = 0u32;
    let size_err = unsafe {
        RegQueryValueExW(
            guard.0,
            w!("EDID"),
            None,
            Some(&mut value_type),
            None,
            Some(&mut byte_len),
        )
    };
    if size_err != ERROR_SUCCESS
        || value_type != REG_BINARY
        || !(128..=4096).contains(&byte_len)
    {
        return None;
    }

    let mut buf = vec![0u8; byte_len as usize];
    let read_err = unsafe {
        RegQueryValueExW(
            guard.0,
            w!("EDID"),
            None,
            Some(&mut value_type),
            Some(buf.as_mut_ptr()),
            Some(&mut byte_len),
        )
    };
    if read_err != ERROR_SUCCESS || value_type != REG_BINARY {
        return None;
    }
    buf.truncate(byte_len as usize);
    Some(buf)
}

/// Queries active DisplayConfig paths for EDID friendly names, persistent device paths, and HDR status.
fn query_display_config_meta() -> HashMap<String, DisplayConfigMeta> {
    let mut map: HashMap<String, DisplayConfigMeta> = HashMap::new();

    let mut path_count = 0u32;
    let mut mode_count = 0u32;
    let mut paths: Vec<DISPLAYCONFIG_PATH_INFO>;
    let mut modes: Vec<DISPLAYCONFIG_MODE_INFO>;

    // Retry if display topology changes between GetDisplayConfigBufferSizes and QueryDisplayConfig.
    loop {
        let size_res = unsafe {
            GetDisplayConfigBufferSizes(
                QDC_ONLY_ACTIVE_PATHS,
                &mut path_count,
                &mut mode_count,
            )
        };
        if size_res != ERROR_SUCCESS {
            return map;
        }
        if path_count == 0 {
            return map;
        }

        paths = vec![unsafe { zeroed() }; path_count as usize];
        modes = vec![unsafe { zeroed() }; mode_count as usize];

        let query_res = unsafe {
            QueryDisplayConfig(
                QDC_ONLY_ACTIVE_PATHS,
                &mut path_count,
                paths.as_mut_ptr(),
                &mut mode_count,
                modes.as_mut_ptr(),
                None,
            )
        };

        if query_res == ERROR_SUCCESS {
            paths.truncate(path_count as usize);
            break;
        } else if query_res == ERROR_INSUFFICIENT_BUFFER {
            continue;
        } else {
            return map;
        }
    }

    for path in &paths {
        let mut source_name = DISPLAYCONFIG_SOURCE_DEVICE_NAME {
            header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                size: size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32,
                adapterId: path.sourceInfo.adapterId,
                id: path.sourceInfo.id,
            },
            ..unsafe { zeroed() }
        };

        let src_ok = unsafe { DisplayConfigGetDeviceInfo(&mut source_name.header) } == 0;
        if !src_ok {
            continue;
        }

        let gdi_name = from_wide_slice(&source_name.viewGdiDeviceName);
        if gdi_name.is_empty() {
            continue;
        }

        let mut target_name = DISPLAYCONFIG_TARGET_DEVICE_NAME {
            header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
                size: size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32,
                adapterId: path.targetInfo.adapterId,
                id: path.targetInfo.id,
            },
            ..unsafe { zeroed() }
        };

        let tgt_ok = unsafe { DisplayConfigGetDeviceInfo(&mut target_name.header) } == 0;
        let friendly_name = if tgt_ok {
            from_wide_slice(&target_name.monitorFriendlyDeviceName)
        } else {
            String::new()
        };
        let monitor_device_path = if tgt_ok {
            from_wide_slice(&target_name.monitorDevicePath)
        } else {
            String::new()
        };
        let output_tech = if tgt_ok {
            target_name.outputTechnology
        } else {
            path.targetInfo.outputTechnology
        };
        let connector_instance = if tgt_ok {
            Some(target_name.connectorInstance)
        } else {
            None
        };
        let connector_label = format_connector_label(output_tech, connector_instance);
        let output_technology = Some(output_tech.0 as u32);

        let mut adv_color = DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO {
            header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO,
                size: size_of::<DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO>() as u32,
                adapterId: path.targetInfo.adapterId,
                id: path.targetInfo.id,
            },
            ..unsafe { zeroed() }
        };
        let hdr_enabled = if unsafe { DisplayConfigGetDeviceInfo(&mut adv_color.header) } == 0 {
            // Bit 1 of Anonymous.value is `advancedColorEnabled`.
            (unsafe { adv_color.Anonymous.value } & 0x2) != 0
        } else {
            false
        };

        let key = gdi_name.to_ascii_uppercase();
        map.entry(key).or_insert(DisplayConfigMeta {
            friendly_name,
            monitor_device_path,
            connector_label,
            output_technology,
            connector_instance,
            hdr_enabled,
        });
    }

    map
}

unsafe extern "system" fn enum_monitor_proc(
    hmonitor: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    let entries = unsafe { &mut *(lparam.0 as *mut Vec<GdiMonitorEntry>) };
    let mut info: MONITORINFOEXW = unsafe { zeroed() };
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;

    if unsafe { GetMonitorInfoW(hmonitor, &mut info as *mut MONITORINFOEXW as *mut _) }.as_bool() {
        let gdi_device_name = from_wide_slice(&info.szDevice);
        let rc = info.monitorInfo.rcMonitor;
        let width = (rc.right - rc.left).max(0) as u32;
        let height = (rc.bottom - rc.top).max(0) as u32;
        let is_primary = (info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY_FLAG) != 0;

        entries.push(GdiMonitorEntry {
            gdi_device_name,
            desktop_origin: [rc.left, rc.top],
            resolution: [width, height],
            is_primary,
        });
    }

    BOOL(1)
}

fn query_enum_display_devices_fallback(gdi_device_name: &str) -> (String, String) {
    let wide_name = to_wide_null(gdi_device_name);

    let mut dev_iface: DISPLAY_DEVICEW = unsafe { zeroed() };
    dev_iface.cb = size_of::<DISPLAY_DEVICEW>() as u32;
    let iface_path = unsafe {
        if EnumDisplayDevicesW(
            PCWSTR(wide_name.as_ptr()),
            0,
            &mut dev_iface,
            EDD_GET_DEVICE_INTERFACE_NAME,
        )
        .as_bool()
        {
            from_wide_slice(&dev_iface.DeviceID)
        } else {
            String::new()
        }
    };

    let mut dev_basic: DISPLAY_DEVICEW = unsafe { zeroed() };
    dev_basic.cb = size_of::<DISPLAY_DEVICEW>() as u32;
    let fallback_name = unsafe {
        if EnumDisplayDevicesW(PCWSTR(wide_name.as_ptr()), 0, &mut dev_basic, 0).as_bool() {
            from_wide_slice(&dev_basic.DeviceString)
        } else {
            String::new()
        }
    };

    (fallback_name, iface_path)
}

/// Natural numeric suffix sort key for names like `\\.\DISPLAY1`, `\\.\DISPLAY2`, `\\.\DISPLAY10`.
fn display_slot_sort_key(gdi_name: &str) -> (u32, String) {
    let digits: String = gdi_name
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit())
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    let num = digits.parse::<u32>().unwrap_or(u32::MAX);
    (num, gdi_name.to_ascii_uppercase())
}

/// Enumerates all active Windows display monitors along with EDID metadata, HDR state, and current gamma ramp.
pub fn enumerate_monitors() -> Vec<LiveMonitor> {
    enumerate_monitors_in(detect_windows_language())
}

/// Enumerates all active Windows display monitors with localized read errors in `lang`.
pub fn enumerate_monitors_in(lang: Language) -> Vec<LiveMonitor> {
    let config_meta = query_display_config_meta();
    let mut gdi_entries: Vec<GdiMonitorEntry> = Vec::new();

    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(enum_monitor_proc),
            LPARAM(&mut gdi_entries as *mut Vec<GdiMonitorEntry> as isize),
        );
    }

    let mut monitors: Vec<LiveMonitor> = gdi_entries
        .into_iter()
        .map(|entry| {
            let key = entry.gdi_device_name.to_ascii_uppercase();
            let meta = config_meta.get(&key);
            let (fallback_name, fallback_path) =
                query_enum_display_devices_fallback(&entry.gdi_device_name);

            let friendly_name = meta
                .map(|m| m.friendly_name.clone())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(fallback_name);

            let monitor_device_path = meta
                .map(|m| m.monitor_device_path.clone())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(fallback_path);

            let edid_identity = read_edid_from_registry(&monitor_device_path)
                .map(|bytes| parse_edid_identity(&bytes));
            let mut pnp_id = parse_pnp_id_from_path(&monitor_device_path);
            if pnp_id.is_empty()
                && let Some(ref id) = edid_identity
                && let Some(ref edid_pnp) = id.pnp_id
            {
                pnp_id = edid_pnp.clone();
            }
            let edid_serial = edid_identity.as_ref().and_then(|id| id.serial.clone());
            let edid_hash = edid_identity
                .as_ref()
                .filter(|id| !id.hash.is_empty())
                .map(|id| id.hash.clone());

            let connector_label = meta.map(|m| m.connector_label.clone()).unwrap_or_default();
            let output_technology = meta.and_then(|m| m.output_technology);
            let connector_instance = meta.and_then(|m| m.connector_instance);
            let hdr_enabled = meta.map(|m| m.hdr_enabled).unwrap_or(false);

            let (current_ramp, read_error) = match read_monitor_gamma_in(&entry.gdi_device_name, lang) {
                Ok(ramp) => (Some(ramp), None),
                Err(err) => (None, Some(err)),
            };

            LiveMonitor {
                gdi_device_name: entry.gdi_device_name,
                friendly_name,
                monitor_device_path,
                pnp_id,
                edid_serial,
                edid_hash,
                connector_label,
                output_technology,
                connector_instance,
                desktop_origin: entry.desktop_origin,
                resolution: entry.resolution,
                is_primary: entry.is_primary,
                hdr_enabled,
                current_ramp,
                read_error,
            }
        })
        .collect();

    monitors.sort_by(|a, b| {
        b.is_primary
            .cmp(&a.is_primary)
            .then_with(|| display_slot_sort_key(&a.gdi_device_name).cmp(&display_slot_sort_key(&b.gdi_device_name)))
    });

    monitors
}

fn read_ramp_on_dc(hdc: HDC, gdi_device_name: &str, lang: Language) -> Result<GammaRamp, String> {
    let mut buf = [[0u16; GammaRamp::LEN]; 3];
    let ok = unsafe { GetDeviceGammaRamp(hdc, buf.as_mut_ptr().cast()) };
    if !ok.as_bool() {
        return Err(i18n::text(lang).read_ramp_error(gdi_device_name));
    }
    Ok(GammaRamp {
        red: buf[0].to_vec(),
        green: buf[1].to_vec(),
        blue: buf[2].to_vec(),
    })
}

fn max_ramp_diff(a: &GammaRamp, b: &GammaRamp) -> u16 {
    let mut max_diff = 0u16;
    for (ca, cb) in [
        (&a.red, &b.red),
        (&a.green, &b.green),
        (&a.blue, &b.blue),
    ] {
        for (&va, &vb) in ca.iter().zip(cb.iter()) {
            max_diff = max_diff.max(va.abs_diff(vb));
        }
    }
    max_diff
}

/// Reads the current 256x3 16-bit GDI gamma ramp from the specified display device (e.g. `\\.\DISPLAY1`).
pub fn read_monitor_gamma(gdi_device_name: &str) -> Result<GammaRamp, String> {
    read_monitor_gamma_in(gdi_device_name, detect_windows_language())
}

/// Reads the current 256x3 16-bit GDI gamma ramp from the specified display device with localized errors.
pub fn read_monitor_gamma_in(gdi_device_name: &str, lang: Language) -> Result<GammaRamp, String> {
    let dc = DisplayDc::open(gdi_device_name, lang)?;
    read_ramp_on_dc(dc.hdc, gdi_device_name, lang)
}

/// Validates and applies a 256x3 gamma ramp to the specified display device, then reads it back
/// to detect silent OS/HDR/driver rejections.
pub fn apply_monitor_gamma(gdi_device_name: &str, ramp: &GammaRamp) -> Result<(), String> {
    apply_monitor_gamma_in(gdi_device_name, ramp, detect_windows_language())
}

/// Validates and applies a 256x3 gamma ramp to the specified display device with localized errors.
pub fn apply_monitor_gamma_in(
    gdi_device_name: &str,
    ramp: &GammaRamp,
    lang: Language,
) -> Result<(), String> {
    let t = i18n::text(lang);
    ramp.validate_in(lang)?;
    let dc = DisplayDc::open(gdi_device_name, lang)?;
    let before = read_ramp_on_dc(dc.hdc, gdi_device_name, lang).ok();

    let mut buf = [[0u16; GammaRamp::LEN]; 3];
    buf[0].copy_from_slice(&ramp.red);
    buf[1].copy_from_slice(&ramp.green);
    buf[2].copy_from_slice(&ramp.blue);

    let set_ok = unsafe { SetDeviceGammaRamp(dc.hdc, buf.as_ptr().cast()) };
    if !set_ok.as_bool() {
        return Err(t.set_ramp_failed(gdi_device_name));
    }

    let after = read_ramp_on_dc(dc.hdc, gdi_device_name, lang)
        .map_err(|_| t.apply_readback_failed(gdi_device_name))?;

    if max_ramp_diff(&after, ramp) > READBACK_TOLERANCE {
        return Err(t.apply_ignored(gdi_device_name));
    }

    if let Some(prev) = before
        && max_ramp_diff(&prev, ramp) > 256
        && after == prev
    {
        return Err(t.apply_unchanged(gdi_device_name));
    }

    Ok(())
}

/// Resets the specified display device back to the linear (gamma 1.0) identity ramp.
pub fn reset_monitor_gamma(gdi_device_name: &str) -> Result<(), String> {
    reset_monitor_gamma_in(gdi_device_name, detect_windows_language())
}

/// Resets the specified display device back to the linear (gamma 1.0) identity ramp with localized errors.
pub fn reset_monitor_gamma_in(gdi_device_name: &str, lang: Language) -> Result<(), String> {
    apply_monitor_gamma_in(gdi_device_name, &GammaRamp::identity(), lang)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enumerate_monitors_non_destructive_smoke() {
        let monitors = enumerate_monitors();
        println!("Detected {} monitor(s):", monitors.len());
        for mon in &monitors {
            println!(
                "  {} | pnp={} | sn={:?} | hash={:?} | conn={} (tech={:?}, inst={:?}) | origin={:?} | path={} | res={}x{} | primary={} | hdr={} | gamma={:?} | max_dev={:?} | err={:?}",
                mon.display_label(),
                mon.pnp_id,
                mon.edid_serial,
                mon.edid_hash,
                mon.connector_label,
                mon.output_technology,
                mon.connector_instance,
                mon.desktop_origin,
                mon.monitor_device_path,
                mon.resolution[0],
                mon.resolution[1],
                mon.is_primary,
                mon.hdr_enabled,
                mon.current_ramp.as_ref().map(|r| r.estimate_rgb_gamma()),
                mon.current_ramp.as_ref().map(|r| r.max_deviation_from_linear()),
                mon.read_error
            );
            assert!(!mon.gdi_device_name.is_empty());
            if mon.pnp_id.eq_ignore_ascii_case("GBT270E") {
                assert_eq!(mon.edid_serial.as_deref(), Some("20490B002169"));
                assert!(mon.edid_hash.as_deref().is_some_and(|h| h.len() == 64));
                assert!(!mon.connector_label.is_empty());
            }
            if let Some(ref ramp) = mon.current_ramp {
                assert!(ramp.validate().is_ok());
            }
        }
    }

    #[test]
    fn localized_error_for_invalid_display_differs_between_ko_and_en() {
        let ko_err = read_monitor_gamma_in(r"\\.\DISPLAY9999", Language::Ko).unwrap_err();
        let en_err = read_monitor_gamma_in(r"\\.\DISPLAY9999", Language::En).unwrap_err();
        assert_ne!(ko_err, en_err);
        assert!(ko_err.contains(r"\\.\DISPLAY9999"));
        assert!(en_err.contains(r"\\.\DISPLAY9999"));
    }
}
