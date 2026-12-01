use std::collections::{HashMap, HashSet};
use std::mem::{size_of, zeroed};
use std::path::PathBuf;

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
use windows::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_FILE_NOT_FOUND, ERROR_INSUFFICIENT_BUFFER,
    ERROR_SUCCESS, GetLastError, LPARAM, RECT,
};
use windows::Win32::Graphics::Gdi::{
    CreateDCW, DISPLAY_DEVICEW, DeleteDC, EnumDisplayDevicesW,
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFOEXW,
};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_SET_VALUE, REG_BINARY,
    REG_VALUE_TYPE, RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW,
};
use windows::Win32::System::Threading::WaitForSingleObject;
use windows::Win32::UI::ColorSystem::{
    CPST_NONE, CPT_ICC, ENUM_TYPE_VERSION, ENUMTYPEW, ET_DEVICECLASS, ET_DEVICENAME,
    GetColorDirectoryW, GetDeviceGammaRamp, InstallColorProfileW, SetDeviceGammaRamp,
    UninstallColorProfileW, WCS_PROFILE_MANAGEMENT_SCOPE,
    WCS_PROFILE_MANAGEMENT_SCOPE_CURRENT_USER, WCS_PROFILE_MANAGEMENT_SCOPE_SYSTEM_WIDE,
    WcsAssociateColorProfileWithDevice, WcsDisassociateColorProfileFromDevice,
    WcsEnumColorProfiles, WcsEnumColorProfilesSize, WcsGetCalibrationManagementState,
    WcsGetDefaultColorProfile, WcsGetDefaultColorProfileSize, WcsGetUsePerUserProfiles,
    WcsSetCalibrationManagementState, WcsSetDefaultColorProfile, WcsSetUsePerUserProfiles,
};
use windows::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
use windows::core::{BOOL, PCWSTR, PWSTR, w};

use crate::i18n;
use crate::icc;
use crate::settings::{Language, detect_windows_language};
use crate::types::{GammaRamp, LiveMonitor, parse_edid_identity, parse_pnp_id_from_path};

pub const LEGACY_APPLY_STARTUP_ARG: &str = "--apply-startup";
pub const ENABLE_WCS_CALIBRATION_ARG: &str = "--enable-wcs-calibration";

const LEGACY_STARTUP_RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const LEGACY_STARTUP_RUN_VALUE: &str = "GammaKeeper";
const MONITORINFOF_PRIMARY_FLAG: u32 = 1;
const EDD_GET_DEVICE_INTERFACE_NAME: u32 = 0x1;
const READBACK_TOLERANCE: u16 = 512;
const CLASS_MONITOR: u32 = u32::from_be_bytes(*b"mntr");
const STANDARD_SRGB_PROFILE: &str = "sRGB Color Space Profile.icm";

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

pub(crate) fn to_wide_null(s: &str) -> Vec<u16> {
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

fn query_enum_display_devices_fallback(gdi_device_name: &str) -> (String, String, String) {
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
    let (fallback_name, wcs_device_id) = unsafe {
        if EnumDisplayDevicesW(PCWSTR(wide_name.as_ptr()), 0, &mut dev_basic, 0).as_bool() {
            (
                from_wide_slice(&dev_basic.DeviceString),
                from_wide_slice(&dev_basic.DeviceID),
            )
        } else {
            (String::new(), String::new())
        }
    };

    (fallback_name, iface_path, wcs_device_id)
}

/// Removes any legacy `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\GammaKeeper`
/// startup entry left over from earlier versions (silently ignores missing/inaccessible keys).
pub fn remove_legacy_startup_run_entry() {
    let wide_subkey = to_wide_null(LEGACY_STARTUP_RUN_SUBKEY);
    let wide_name = to_wide_null(LEGACY_STARTUP_RUN_VALUE);
    let mut hkey = HKEY::default();
    let open_err = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(wide_subkey.as_ptr()),
            None,
            KEY_SET_VALUE,
            &mut hkey,
        )
    };
    if open_err != ERROR_SUCCESS || hkey.is_invalid() {
        return;
    }
    let guard = RegKeyGuard(hkey);
    let del_err = unsafe { RegDeleteValueW(guard.0, PCWSTR(wide_name.as_ptr())) };
    let _ = del_err == ERROR_SUCCESS || del_err == ERROR_FILE_NOT_FOUND;
}

/// Returns whether Windows Display Calibration management is globally enabled in WCS.
pub fn is_wcs_calibration_management_enabled() -> bool {
    let mut enabled = BOOL(0);
    let ok = unsafe { WcsGetCalibrationManagementState(&mut enabled) };
    ok.as_bool() && enabled.as_bool()
}

/// Enables Windows Display Calibration management (`CalibrationManagementEnabled = 1`) in HKLM.
/// Returns a localized access-denied error if the current process is not elevated.
pub fn enable_wcs_calibration_management_in(lang: Language) -> Result<(), String> {
    let t = i18n::text(lang);
    let ok = unsafe { WcsSetCalibrationManagementState(true) };
    if ok.as_bool() {
        return Ok(());
    }
    let err = unsafe { GetLastError() };
    if err == ERROR_ACCESS_DENIED {
        Err(t.wcs_enable_cal_mgmt_access_denied())
    } else {
        Err(t.wcs_enable_cal_mgmt_failed(&format!("Win32 error {}", err.0)))
    }
}

/// Ensures Windows Display Calibration management is enabled, prompting for UAC elevation
/// (`runas --enable-wcs-calibration`) if standard-user permissions are insufficient.
pub fn enable_wcs_calibration_management_with_uac_in(lang: Language) -> Result<(), String> {
    if is_wcs_calibration_management_enabled() {
        return Ok(());
    }
    if enable_wcs_calibration_management_in(lang).is_ok() && is_wcs_calibration_management_enabled()
    {
        return Ok(());
    }

    let t = i18n::text(lang);
    let exe_path = std::env::current_exe()
        .map_err(|err| t.wcs_enable_cal_mgmt_failed(&err.to_string()))?;
    let wide_verb = to_wide_null("runas");
    let wide_exe = to_wide_null(&exe_path.to_string_lossy());
    let wide_params = to_wide_null(ENABLE_WCS_CALIBRATION_ARG);

    let mut sei: SHELLEXECUTEINFOW = unsafe { zeroed() };
    sei.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
    sei.fMask = SEE_MASK_NOCLOSEPROCESS;
    sei.lpVerb = PCWSTR(wide_verb.as_ptr());
    sei.lpFile = PCWSTR(wide_exe.as_ptr());
    sei.lpParameters = PCWSTR(wide_params.as_ptr());
    sei.nShow = SW_HIDE.0;

    if let Err(err) = unsafe { ShellExecuteExW(&mut sei) } {
        return Err(t.wcs_enable_cal_mgmt_failed(&err.to_string()));
    }

    if !sei.hProcess.is_invalid() {
        unsafe {
            let _ = WaitForSingleObject(sei.hProcess, 15_000);
            let _ = CloseHandle(sei.hProcess);
        }
    }

    if is_wcs_calibration_management_enabled() {
        Ok(())
    } else {
        Err(t.wcs_enable_cal_mgmt_access_denied())
    }
}

fn query_wcs_use_per_user(wcs_device_id: &str) -> bool {
    let wide_dev = to_wide_null(wcs_device_id);
    let mut per_user = BOOL(0);
    let ok = unsafe {
        WcsGetUsePerUserProfiles(PCWSTR(wide_dev.as_ptr()), CLASS_MONITOR, &mut per_user)
    };
    ok.as_bool() && per_user.as_bool()
}

fn query_wcs_default_profile(
    wcs_device_id: &str,
    scope: WCS_PROFILE_MANAGEMENT_SCOPE,
) -> Option<String> {
    let wide_dev = to_wide_null(wcs_device_id);
    let mut byte_size = 0u32;
    let size_ok = unsafe {
        WcsGetDefaultColorProfileSize(
            scope,
            PCWSTR(wide_dev.as_ptr()),
            CPT_ICC,
            CPST_NONE,
            0,
            &mut byte_size,
        )
    };
    if !size_ok.as_bool() || byte_size < 2 || byte_size > 65536 {
        return None;
    }

    let word_len = (byte_size as usize).div_ceil(2);
    let mut buf = vec![0u16; word_len];
    let byte_cap = (buf.len() * size_of::<u16>()) as u32;
    let ok = unsafe {
        WcsGetDefaultColorProfile(
            scope,
            PCWSTR(wide_dev.as_ptr()),
            CPT_ICC,
            CPST_NONE,
            0,
            byte_cap,
            PWSTR(buf.as_mut_ptr()),
        )
    };
    if !ok.as_bool() {
        return None;
    }

    let raw = from_wide_slice(&buf);
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn extract_profile_filename(profile_name_or_path: &str) -> String {
    let trimmed = profile_name_or_path.trim();
    std::path::Path::new(trimmed)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(trimmed)
        .trim()
        .to_string()
}

fn query_wcs_calibration_status(
    wcs_device_id: &str,
    cal_mgmt_enabled: bool,
) -> (bool, Option<String>) {
    let trimmed_id = wcs_device_id.trim();
    if trimmed_id.is_empty() {
        return (false, None);
    }

    let wcs_per_user = query_wcs_use_per_user(trimmed_id);
    if !cal_mgmt_enabled {
        return (wcs_per_user, None);
    }

    let primary_scope = if wcs_per_user {
        WCS_PROFILE_MANAGEMENT_SCOPE_CURRENT_USER
    } else {
        WCS_PROFILE_MANAGEMENT_SCOPE_SYSTEM_WIDE
    };

    let active = query_wcs_default_profile(trimmed_id, primary_scope).or_else(|| {
        if wcs_per_user {
            query_wcs_default_profile(trimmed_id, WCS_PROFILE_MANAGEMENT_SCOPE_SYSTEM_WIDE)
        } else {
            None
        }
    });

    let profile = active
        .map(|name| extract_profile_filename(&name))
        .filter(|filename| {
            !filename.is_empty() && !filename.eq_ignore_ascii_case(STANDARD_SRGB_PROFILE)
        });

    (wcs_per_user, profile)
}

fn enum_wcs_profiles_for_device(
    wcs_device_id: &str,
    scope: WCS_PROFILE_MANAGEMENT_SCOPE,
) -> Vec<String> {
    let wide_dev = to_wide_null(wcs_device_id);
    let enum_record = ENUMTYPEW {
        dwSize: size_of::<ENUMTYPEW>() as u32,
        dwVersion: ENUM_TYPE_VERSION,
        dwFields: ET_DEVICENAME | ET_DEVICECLASS,
        pDeviceName: PCWSTR(wide_dev.as_ptr()),
        dwDeviceClass: CLASS_MONITOR,
        ..Default::default()
    };

    let mut byte_size = 0u32;
    let size_ok = unsafe { WcsEnumColorProfilesSize(scope, &enum_record, &mut byte_size) };
    if !size_ok.as_bool() || byte_size < 2 || byte_size > 262_144 {
        return Vec::new();
    }

    let mut buf = vec![0u8; byte_size as usize];
    let mut count = 0u32;
    let enum_ok = unsafe { WcsEnumColorProfiles(scope, &enum_record, &mut buf, Some(&mut count)) };
    if !enum_ok.as_bool() {
        return Vec::new();
    }

    let wide: Vec<u16> = buf
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();

    let mut profiles = Vec::new();
    for segment in wide.split(|&ch| ch == 0) {
        if segment.is_empty() {
            break;
        }
        let s = String::from_utf16_lossy(segment).trim().to_string();
        if !s.is_empty() {
            profiles.push(s);
        }
    }
    profiles
}

fn get_color_directory() -> Option<PathBuf> {
    let mut byte_size = 0u32;
    let _ = unsafe { GetColorDirectoryW(PCWSTR::null(), None, &mut byte_size) };
    if byte_size < 2 || byte_size > 65_536 {
        return None;
    }
    let word_len = (byte_size as usize).div_ceil(2);
    let mut buf = vec![0u16; word_len];
    let ok = unsafe { GetColorDirectoryW(PCWSTR::null(), Some(PWSTR(buf.as_mut_ptr())), &mut byte_size) };
    if !ok.as_bool() {
        return None;
    }
    let s = from_wide_slice(&buf);
    let trimmed = s.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(PathBuf::from(trimmed))
    }
}

fn standard_srgb_profile_path() -> PathBuf {
    if let Some(dir) = get_color_directory() {
        return dir.join(STANDARD_SRGB_PROFILE);
    }
    let root = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    root.join("System32")
        .join("spool")
        .join("drivers")
        .join("color")
        .join(STANDARD_SRGB_PROFILE)
}

fn collect_all_associated_gamma_keeper_profiles() -> HashSet<String> {
    let mut active = HashSet::new();
    let mut gdi_entries: Vec<GdiMonitorEntry> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(enum_monitor_proc),
            LPARAM(&mut gdi_entries as *mut Vec<GdiMonitorEntry> as isize),
        );
    }
    for entry in gdi_entries {
        let (_, _, wcs_id) = query_enum_display_devices_fallback(&entry.gdi_device_name);
        let trimmed = wcs_id.trim();
        if trimmed.is_empty() {
            continue;
        }
        for prof in enum_wcs_profiles_for_device(trimmed, WCS_PROFILE_MANAGEMENT_SCOPE_CURRENT_USER)
        {
            let name = extract_profile_filename(&prof);
            if icc::is_gamma_keeper_profile_name(&name) {
                active.insert(name.to_ascii_lowercase());
            }
        }
    }
    active
}

fn uninstall_unused_gamma_keeper_profiles(candidates: &[String], keep_filename: Option<&str>) {
    if candidates.is_empty() {
        return;
    }
    let active_everywhere = collect_all_associated_gamma_keeper_profiles();
    let color_dir = get_color_directory();

    for cand in candidates {
        let filename = extract_profile_filename(cand);
        if !icc::is_gamma_keeper_profile_name(&filename) {
            continue;
        }
        if keep_filename.is_some_and(|k| k.eq_ignore_ascii_case(&filename)) {
            continue;
        }
        if active_everywhere.contains(&filename.to_ascii_lowercase()) {
            continue;
        }

        let wide_name = to_wide_null(&filename);
        let uninstalled = unsafe {
            UninstallColorProfileW(PCWSTR::null(), PCWSTR(wide_name.as_ptr()), true)
        };
        if !uninstalled.as_bool()
            && let Some(ref dir) = color_dir
        {
            let _ = std::fs::remove_file(dir.join(&filename));
        }
    }
}

struct TempIccDirGuard(PathBuf);

impl Drop for TempIccDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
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
    let cal_mgmt_enabled = is_wcs_calibration_management_enabled();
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
            let (fallback_name, fallback_path, wcs_device_id) =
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
            let (wcs_per_user, wcs_calibration_profile) =
                query_wcs_calibration_status(&wcs_device_id, cal_mgmt_enabled);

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
                wcs_calibration_profile,
                wcs_per_user,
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

pub(crate) fn max_ramp_diff(a: &GammaRamp, b: &GammaRamp) -> u16 {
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

/// Applies `ramp` immediately via GDI `SetDeviceGammaRamp` (with read-back check) and persists it
/// natively in Windows Color System (`CURRENT_USER`) as an ICC v2.4 `vcgt` profile.
pub fn apply_and_persist_monitor_gamma(mon: &LiveMonitor, ramp: &GammaRamp) -> Result<(), String> {
    apply_and_persist_monitor_gamma_in(mon, ramp, detect_windows_language())
}

/// Applies `ramp` immediately via GDI and persists it natively as a per-user WCS ICC `vcgt` profile.
/// If `ramp` is linear identity (`1.0`), clears any custom calibration and sets `sRGB` in `CURRENT_USER`.
pub fn apply_and_persist_monitor_gamma_in(
    mon: &LiveMonitor,
    ramp: &GammaRamp,
    lang: Language,
) -> Result<(), String> {
    let t = i18n::text(lang);
    apply_monitor_gamma_in(&mon.gdi_device_name, ramp, lang)?;

    if ramp.is_identity() {
        clear_monitor_wcs_calibration_in(&mon.gdi_device_name, lang)?;
        return Ok(());
    }

    let (_, _, wcs_device_id) = query_enum_display_devices_fallback(&mon.gdi_device_name);
    let wcs_id = wcs_device_id.trim();
    if wcs_id.is_empty() {
        return Err(t.wcs_device_not_found(&mon.gdi_device_name));
    }

    let pnp = if !mon.pnp_id.trim().is_empty() {
        mon.pnp_id.as_str()
    } else {
        "Display"
    };
    let serial_or_slot = mon
        .edid_serial
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| mon.gdi_device_name.trim());
    let filename = icc::gamma_keeper_profile_filename(pnp, serial_or_slot, ramp);
    let desc = icc::format_icc_description(&mon.friendly_name, pnp, ramp);
    let icc_bytes = icc::build_vcgt_icc_profile_in(ramp, &desc, lang)?;

    let temp_dir = std::env::temp_dir().join(format!(
        "gamma_keeper_icc_{}_{}",
        std::process::id(),
        icc::ramp_short_hash(ramp)
    ));
    std::fs::create_dir_all(&temp_dir)
        .map_err(|err| t.wcs_icc_write_failed(&mon.gdi_device_name, &err.to_string()))?;
    let _temp_guard = TempIccDirGuard(temp_dir.clone());
    let temp_icc_path = temp_dir.join(&filename);
    std::fs::write(&temp_icc_path, &icc_bytes)
        .map_err(|err| t.wcs_icc_write_failed(&mon.gdi_device_name, &err.to_string()))?;

    let wide_dev = to_wide_null(wcs_id);
    let set_per_user_ok = unsafe {
        WcsSetUsePerUserProfiles(PCWSTR(wide_dev.as_ptr()), CLASS_MONITOR, true)
    };
    if !set_per_user_ok.as_bool() {
        let err_code = unsafe { GetLastError().0 };
        return Err(t.wcs_set_per_user_failed(&mon.gdi_device_name, err_code));
    }

    let previous_associated =
        enum_wcs_profiles_for_device(wcs_id, WCS_PROFILE_MANAGEMENT_SCOPE_CURRENT_USER);

    let wide_temp_path = to_wide_null(&temp_icc_path.to_string_lossy());
    let install_ok = unsafe {
        InstallColorProfileW(PCWSTR::null(), PCWSTR(wide_temp_path.as_ptr()))
    };
    if !install_ok.as_bool() {
        let err_code = unsafe { GetLastError().0 };
        return Err(t.wcs_icc_install_failed(&mon.gdi_device_name, err_code));
    }

    let wide_filename = to_wide_null(&filename);
    let assoc_ok = unsafe {
        WcsAssociateColorProfileWithDevice(
            WCS_PROFILE_MANAGEMENT_SCOPE_CURRENT_USER,
            PCWSTR(wide_filename.as_ptr()),
            PCWSTR(wide_dev.as_ptr()),
        )
    };
    if !assoc_ok.as_bool() {
        let err_code = unsafe { GetLastError().0 };
        return Err(t.wcs_icc_associate_failed(&mon.gdi_device_name, err_code));
    }

    let set_default_ok = unsafe {
        WcsSetDefaultColorProfile(
            WCS_PROFILE_MANAGEMENT_SCOPE_CURRENT_USER,
            PCWSTR(wide_dev.as_ptr()),
            CPT_ICC,
            CPST_NONE,
            0,
            PCWSTR(wide_filename.as_ptr()),
        )
    };
    if !set_default_ok.as_bool() {
        let err_code = unsafe { GetLastError().0 };
        return Err(t.wcs_icc_set_default_failed(&mon.gdi_device_name, err_code));
    }

    // Disassociate any older GammaKeeper_*.icc or Windows CalibratedDisplayProfile* from CURRENT_USER.
    let mut old_gk_profiles = Vec::new();
    for associated in previous_associated {
        let old_name = extract_profile_filename(&associated);
        if old_name.eq_ignore_ascii_case(&filename) {
            continue;
        }
        let is_gk = icc::is_gamma_keeper_profile_name(&old_name);
        let is_dccw = old_name
            .to_ascii_lowercase()
            .starts_with("calibrateddisplayprofile");
        if is_gk || is_dccw {
            let wide_old = to_wide_null(&old_name);
            unsafe {
                let _ = WcsDisassociateColorProfileFromDevice(
                    WCS_PROFILE_MANAGEMENT_SCOPE_CURRENT_USER,
                    PCWSTR(wide_old.as_ptr()),
                    PCWSTR(wide_dev.as_ptr()),
                );
            }
            if is_gk {
                old_gk_profiles.push(old_name);
            }
        }
    }
    uninstall_unused_gamma_keeper_profiles(&old_gk_profiles, Some(&filename));

    // Preserve the exact GDI LUT in case WCS profile switching modified the adapter ramp.
    if read_monitor_gamma_in(&mon.gdi_device_name, lang)
        .map(|cur| max_ramp_diff(&cur, ramp) > READBACK_TOLERANCE)
        .unwrap_or(true)
    {
        let _ = apply_monitor_gamma_in(&mon.gdi_device_name, ramp, lang);
    }

    Ok(())
}

/// Resets the specified monitor to linear `1.0` via GDI and restores `sRGB Color Space Profile.icm`
/// in `CURRENT_USER` WCS scope so Windows natively boots/unlocks to linear `1.0`.
pub fn reset_and_persist_monitor_gamma(mon: &LiveMonitor) -> Result<(), String> {
    reset_and_persist_monitor_gamma_in(mon, detect_windows_language())
}

/// Resets the specified monitor to linear `1.0` via GDI and clears per-user WCS calibration.
pub fn reset_and_persist_monitor_gamma_in(mon: &LiveMonitor, lang: Language) -> Result<(), String> {
    reset_monitor_gamma_in(&mon.gdi_device_name, lang)?;
    clear_monitor_wcs_calibration_in(&mon.gdi_device_name, lang)?;
    Ok(())
}

/// Clears Windows Display Calibration (`CalibratedDisplayProfile-*`) for `gdi_device_name`
/// in the current user's WCS scope (without Admin UAC) by enabling per-user profiles and
/// overriding with `sRGB Color Space Profile.icm` (or disassociating calibrated profiles).
pub fn clear_monitor_wcs_calibration(gdi_device_name: &str) -> Result<String, String> {
    clear_monitor_wcs_calibration_in(gdi_device_name, detect_windows_language())
}

/// Clears Windows Display Calibration for `gdi_device_name` in `CURRENT_USER` scope with localized messages.
pub fn clear_monitor_wcs_calibration_in(
    gdi_device_name: &str,
    lang: Language,
) -> Result<String, String> {
    let t = i18n::text(lang);
    let (_, _, wcs_device_id) = query_enum_display_devices_fallback(gdi_device_name);
    let wcs_id = wcs_device_id.trim();
    if wcs_id.is_empty() {
        return Err(t.wcs_device_not_found(gdi_device_name));
    }

    let (_, previous_profile) =
        query_wcs_calibration_status(wcs_id, is_wcs_calibration_management_enabled());
    let preserved_ramp = read_monitor_gamma_in(gdi_device_name, lang).ok();

    let wide_dev = to_wide_null(wcs_id);
    let set_per_user_ok = unsafe {
        WcsSetUsePerUserProfiles(PCWSTR(wide_dev.as_ptr()), CLASS_MONITOR, true)
    };
    if !set_per_user_ok.as_bool() {
        let err_code = unsafe { GetLastError().0 };
        return Err(t.wcs_set_per_user_failed(gdi_device_name, err_code));
    }

    // Disassociate any Windows-generated CalibratedDisplayProfile* or GammaKeeper_* entries from CURRENT_USER.
    let mut old_gk_profiles = Vec::new();
    for associated in enum_wcs_profiles_for_device(wcs_id, WCS_PROFILE_MANAGEMENT_SCOPE_CURRENT_USER) {
        let filename = extract_profile_filename(&associated);
        let is_gk = icc::is_gamma_keeper_profile_name(&filename);
        let is_dccw = filename
            .to_ascii_lowercase()
            .starts_with("calibrateddisplayprofile");
        if is_gk || is_dccw {
            let wide_prof = to_wide_null(&filename);
            unsafe {
                let _ = WcsDisassociateColorProfileFromDevice(
                    WCS_PROFILE_MANAGEMENT_SCOPE_CURRENT_USER,
                    PCWSTR(wide_prof.as_ptr()),
                    PCWSTR(wide_dev.as_ptr()),
                );
            }
            if is_gk {
                old_gk_profiles.push(filename);
            }
        }
    }

    if standard_srgb_profile_path().is_file() {
        let wide_srgb = to_wide_null(STANDARD_SRGB_PROFILE);
        unsafe {
            let _ = WcsAssociateColorProfileWithDevice(
                WCS_PROFILE_MANAGEMENT_SCOPE_CURRENT_USER,
                PCWSTR(wide_srgb.as_ptr()),
                PCWSTR(wide_dev.as_ptr()),
            );
        }
        let set_default_ok = unsafe {
            WcsSetDefaultColorProfile(
                WCS_PROFILE_MANAGEMENT_SCOPE_CURRENT_USER,
                PCWSTR(wide_dev.as_ptr()),
                CPT_ICC,
                CPST_NONE,
                0,
                PCWSTR(wide_srgb.as_ptr()),
            )
        };
        if !set_default_ok.as_bool() {
            let err_code = unsafe { GetLastError().0 };
            return Err(t.wcs_clear_profile_failed(gdi_device_name, err_code));
        }
    } else if let Some(ref prev) = previous_profile {
        let wide_prev = to_wide_null(prev);
        let disassoc_ok = unsafe {
            WcsDisassociateColorProfileFromDevice(
                WCS_PROFILE_MANAGEMENT_SCOPE_CURRENT_USER,
                PCWSTR(wide_prev.as_ptr()),
                PCWSTR(wide_dev.as_ptr()),
            )
        };
        if !disassoc_ok.as_bool() {
            let err_code = unsafe { GetLastError().0 };
            return Err(t.wcs_clear_profile_failed(gdi_device_name, err_code));
        }
    }

    uninstall_unused_gamma_keeper_profiles(&old_gk_profiles, None);

    // Preserve the active LUT in case Windows WCS touched the adapter ramp on profile change.
    if let Some(ramp) = preserved_ramp {
        let _ = apply_monitor_gamma_in(gdi_device_name, &ramp, lang);
    }

    let cleared_name = previous_profile.as_deref().unwrap_or("Windows Calibration");
    Ok(t.wcs_clear_ok(gdi_device_name, cleared_name))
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
                "  {} | pnp={} | sn={:?} | hash={:?} | conn={} (tech={:?}, inst={:?}) | origin={:?} | path={} | res={}x{} | primary={} | hdr={} | wcs_per_user={} | wcs_cal={:?} | gamma={:?} | max_dev={:?} | err={:?}",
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
                mon.wcs_per_user,
                mon.wcs_calibration_profile,
                mon.current_ramp.as_ref().map(|r| r.estimate_rgb_gamma()),
                mon.current_ramp.as_ref().map(|r| r.max_deviation_from_linear()),
                mon.read_error
            );
            assert!(!mon.gdi_device_name.is_empty());
            if mon.pnp_id.eq_ignore_ascii_case("GBT270E") {
                assert_eq!(mon.edid_serial.as_deref(), Some("20490B002169"));
                assert!(mon.edid_hash.as_deref().is_some_and(|h| h.len() == 64));
                assert!(!mon.connector_label.is_empty());
                assert!(mon.wcs_per_user);
                if let Some(ref prof) = mon.wcs_calibration_profile {
                    assert!(
                        !prof.eq_ignore_ascii_case(STANDARD_SRGB_PROFILE),
                        "sRGB default should be filtered to None"
                    );
                }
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

    #[test]
    fn color_directory_and_srgb_profile_exist_and_wcs_state_is_readable() {
        let dir = get_color_directory().expect("Windows color directory should resolve");
        assert!(dir.is_dir(), "expected color dir to exist: {}", dir.display());
        let srgb = standard_srgb_profile_path();
        assert!(srgb.is_file(), "expected sRGB profile to exist: {}", srgb.display());
        let _enabled = is_wcs_calibration_management_enabled();
    }
}
