use std::path::{Path, PathBuf};

use chrono::{Local, SecondsFormat};
use directories::{BaseDirs, UserDirs};

use crate::i18n;
use crate::settings::{Language, detect_windows_language};
use crate::types::{
    GammaProfile, LiveMonitor, MatchKind, MonitorApplyMapping, SavedMonitor,
};

/// Builds a portable `GammaProfile` from currently connected monitors with readable gamma ramps.
pub fn build_profile(monitors: &[LiveMonitor], note: String) -> Result<GammaProfile, String> {
    build_profile_in(monitors, note, detect_windows_language())
}

/// Builds a portable `GammaProfile` with localized validation/empty errors in `lang`.
pub fn build_profile_in(
    monitors: &[LiveMonitor],
    note: String,
    lang: Language,
) -> Result<GammaProfile, String> {
    let t = i18n::text(lang);
    let mut saved_monitors = Vec::new();
    for mon in monitors {
        if let Some(ref ramp) = mon.current_ramp {
            ramp.validate_in(lang)?;
            saved_monitors.push(SavedMonitor {
                friendly_name: mon.friendly_name.clone(),
                monitor_device_path: mon.monitor_device_path.clone(),
                gdi_device_name: mon.gdi_device_name.clone(),
                resolution: mon.resolution,
                is_primary: mon.is_primary,
                ramp: ramp.clone(),
            });
        }
    }

    if saved_monitors.is_empty() {
        return Err(t.no_saveable_monitors.to_string());
    }

    Ok(GammaProfile {
        format_version: GammaProfile::CURRENT_FORMAT_VERSION,
        created_at: Local::now().to_rfc3339_opts(SecondsFormat::Secs, true),
        note: note.trim().to_string(),
        monitors: saved_monitors,
    })
}

/// Validates and saves a `GammaProfile` as formatted JSON to `path`.
pub fn save_profile_to_file(path: &Path, profile: &GammaProfile) -> Result<(), String> {
    save_profile_to_file_in(path, profile, detect_windows_language())
}

/// Validates and saves a `GammaProfile` as formatted JSON to `path`, returning localized errors in `lang`.
pub fn save_profile_to_file_in(
    path: &Path,
    profile: &GammaProfile,
    lang: Language,
) -> Result<(), String> {
    let t = i18n::text(lang);
    validate_profile(profile, lang)?;

    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)
            .map_err(|e| t.create_profile_dir_error(parent, &e))?;
    }

    let json = serde_json::to_string_pretty(profile)
        .map_err(|e| t.serialize_profile_error(&e))?;

    std::fs::write(path, json).map_err(|e| t.write_profile_error(path, &e))
}

/// Loads and validates a `GammaProfile` JSON file from `path`.
pub fn load_profile_from_file(path: &Path) -> Result<GammaProfile, String> {
    load_profile_from_file_in(path, detect_windows_language())
}

/// Loads and validates a `GammaProfile` JSON file from `path`, returning localized errors in `lang`.
pub fn load_profile_from_file_in(path: &Path, lang: Language) -> Result<GammaProfile, String> {
    let t = i18n::text(lang);
    let content = std::fs::read_to_string(path).map_err(|e| t.read_profile_error(path, &e))?;

    let profile: GammaProfile =
        serde_json::from_str(&content).map_err(|e| t.parse_profile_error(&e))?;

    validate_profile(&profile, lang)?;
    Ok(profile)
}

fn validate_profile(profile: &GammaProfile, lang: Language) -> Result<(), String> {
    let t = i18n::text(lang);
    if profile.format_version != GammaProfile::CURRENT_FORMAT_VERSION {
        return Err(t.unsupported_profile_version(
            profile.format_version,
            GammaProfile::CURRENT_FORMAT_VERSION,
        ));
    }

    if profile.monitors.is_empty() {
        return Err(t.empty_profile_monitors.to_string());
    }

    for (idx, mon) in profile.monitors.iter().enumerate() {
        mon.ramp.validate_in(lang).map_err(|e| {
            t.corrupted_monitor_ramp(idx + 1, &mon.display_label_in(lang), &e)
        })?;
    }

    Ok(())
}

/// Returns the default directory for storing Gamma Keeper JSON profiles (`Documents\GammaKeeper`).
pub fn default_profiles_dir() -> Option<PathBuf> {
    UserDirs::new()
        .and_then(|u| u.document_dir().map(|d| d.join("GammaKeeper")))
        .or_else(|| BaseDirs::new().map(|b| b.data_local_dir().join("GammaKeeper")))
}

/// Automatically matches each live monitor against saved profile entries in priority order:
/// 1. Persistent `monitor_device_path` (case-insensitive)
/// 2. EDID `friendly_name` (case-insensitive)
/// 3. GDI display slot `gdi_device_name` (case-insensitive)
///
/// Uses a 3-pass greedy assignment so higher-priority matches are never stolen by lower-priority
/// matches, and avoids assigning the same saved monitor index twice during auto-matching.
pub fn auto_match_monitors(
    live: &[LiveMonitor],
    saved: &[SavedMonitor],
) -> Vec<MonitorApplyMapping> {
    let mut assigned_saved = vec![false; saved.len()];
    let mut matches: Vec<Option<(usize, MatchKind)>> = vec![None; live.len()];

    // Pass 1: Persistent hardware device interface path
    assign_pass(
        live,
        saved,
        &mut assigned_saved,
        &mut matches,
        MatchKind::HardwareId,
        |l, s| {
            let lp = l.monitor_device_path.trim();
            let sp = s.monitor_device_path.trim();
            !lp.is_empty() && !sp.is_empty() && lp.eq_ignore_ascii_case(sp)
        },
    );

    // Pass 2: EDID friendly model name
    assign_pass(
        live,
        saved,
        &mut assigned_saved,
        &mut matches,
        MatchKind::FriendlyName,
        |l, s| {
            let ln = l.friendly_name.trim();
            let sn = s.friendly_name.trim();
            !ln.is_empty() && !sn.is_empty() && ln.eq_ignore_ascii_case(sn)
        },
    );

    // Pass 3: GDI display slot (e.g. \\.\DISPLAY1)
    assign_pass(
        live,
        saved,
        &mut assigned_saved,
        &mut matches,
        MatchKind::DisplaySlot,
        |l, s| {
            let lg = l.gdi_device_name.trim();
            let sg = s.gdi_device_name.trim();
            !lg.is_empty() && !sg.is_empty() && lg.eq_ignore_ascii_case(sg)
        },
    );

    live.iter()
        .enumerate()
        .map(|(idx, mon)| {
            let (selected_saved_index, match_kind) = match matches[idx] {
                Some((s_idx, kind)) => (Some(s_idx), kind),
                None => (None, MatchKind::Unmatched),
            };
            MonitorApplyMapping {
                target_gdi_name: mon.gdi_device_name.clone(),
                enabled: selected_saved_index.is_some(),
                selected_saved_index,
                match_kind,
                last_status: None,
            }
        })
        .collect()
}

fn assign_pass<F>(
    live: &[LiveMonitor],
    saved: &[SavedMonitor],
    assigned_saved: &mut [bool],
    matches: &mut [Option<(usize, MatchKind)>],
    kind: MatchKind,
    predicate: F,
) where
    F: Fn(&LiveMonitor, &SavedMonitor) -> bool,
{
    for (l_idx, l_mon) in live.iter().enumerate() {
        if matches[l_idx].is_some() {
            continue;
        }
        if let Some((s_idx, _)) = saved
            .iter()
            .enumerate()
            .find(|(s_idx, s_mon)| !assigned_saved[*s_idx] && predicate(l_mon, s_mon))
        {
            assigned_saved[s_idx] = true;
            matches[l_idx] = Some((s_idx, kind));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::GammaRamp;

    fn make_live(gdi: &str, name: &str, path: &str, with_ramp: bool) -> LiveMonitor {
        LiveMonitor {
            gdi_device_name: gdi.to_string(),
            friendly_name: name.to_string(),
            monitor_device_path: path.to_string(),
            resolution: [1920, 1080],
            is_primary: gdi.ends_with('1'),
            hdr_enabled: false,
            current_ramp: if with_ramp {
                Some(GammaRamp::identity())
            } else {
                None
            },
            read_error: None,
        }
    }

    fn make_saved(gdi: &str, name: &str, path: &str) -> SavedMonitor {
        SavedMonitor {
            friendly_name: name.to_string(),
            monitor_device_path: path.to_string(),
            gdi_device_name: gdi.to_string(),
            resolution: [1920, 1080],
            is_primary: gdi.ends_with('1'),
            ramp: GammaRamp::identity(),
        }
    }

    #[test]
    fn build_save_and_load_profile_roundtrip() {
        let mut ramp = GammaRamp::identity();
        ramp.red[128] = 28000;

        let mut live1 = make_live(r"\\.\DISPLAY1", "LG ULTRAGEAR", r"\\?\DISPLAY#GSM5B9F#1", true);
        live1.current_ramp = Some(ramp.clone());
        let live2 = make_live(r"\\.\DISPLAY2", "Unreadable", "", false);

        let profile = build_profile(&[live1, live2], "  드라이버 재설치 전 백업  ".to_string())
            .expect("should build profile from readable monitor");
        assert_eq!(profile.format_version, 1);
        assert_eq!(profile.note, "드라이버 재설치 전 백업");
        assert_eq!(profile.monitors.len(), 1);
        assert_eq!(profile.monitors[0].ramp, ramp);

        let temp_path = std::env::temp_dir().join(format!(
            "gamma_keeper_test_{}.json",
            std::process::id()
        ));
        save_profile_to_file(&temp_path, &profile).expect("save should succeed");
        let loaded = load_profile_from_file(&temp_path).expect("load should succeed");
        let _ = std::fs::remove_file(&temp_path);

        assert_eq!(loaded, profile);
    }

    #[test]
    fn load_rejects_bad_version_and_bad_lut_len() {
        let bad_version = GammaProfile {
            format_version: 99,
            created_at: "2026-01-01T00:00:00Z".to_string(),
            note: String::new(),
            monitors: vec![make_saved(r"\\.\DISPLAY1", "M1", "p1")],
        };
        let path = std::env::temp_dir().join(format!(
            "gamma_keeper_bad_ver_{}.json",
            std::process::id()
        ));
        std::fs::write(&path, serde_json::to_string(&bad_version).unwrap()).unwrap();
        assert!(load_profile_from_file(&path).is_err());
        let _ = std::fs::remove_file(&path);

        let mut bad_lut = make_saved(r"\\.\DISPLAY1", "M1", "p1");
        bad_lut.ramp.blue.pop();
        let bad_profile = GammaProfile {
            format_version: 1,
            created_at: "2026-01-01T00:00:00Z".to_string(),
            note: String::new(),
            monitors: vec![bad_lut],
        };
        let path2 = std::env::temp_dir().join(format!(
            "gamma_keeper_bad_lut_{}.json",
            std::process::id()
        ));
        std::fs::write(&path2, serde_json::to_string(&bad_profile).unwrap()).unwrap();
        assert!(load_profile_from_file(&path2).is_err());
        let _ = std::fs::remove_file(&path2);
    }

    #[test]
    fn auto_match_respects_priority_and_uniqueness() {
        let saved = vec![
            make_saved(r"\\.\DISPLAY1", "DELL U2723QE", r"\\?\DISPLAY#DELA1B2#1"),
            make_saved(r"\\.\DISPLAY2", "LG ULTRAGEAR", r"\\?\DISPLAY#GSM5B9F#2"),
        ];

        // Live 0 is a swapped slot with DELL name but different hardware ID,
        // Live 1 has the exact DELL hardware ID (case-insensitive) -> HardwareId must win for Live 1!
        // Live 2 matches DISPLAY2 only by slot.
        let live = vec![
            make_live(r"\\.\DISPLAY1", "DELL U2723QE", r"\\?\DISPLAY#DELA1B2#NEW", true),
            make_live(r"\\.\DISPLAY3", "DELL U2723QE", r"\\?\display#dela1b2#1", true),
            make_live(r"\\.\DISPLAY2", "New Monitor", r"\\?\DISPLAY#NEW9999#3", true),
        ];

        let mappings = auto_match_monitors(&live, &saved);
        assert_eq!(mappings.len(), 3);

        // Live 1 got Saved 0 via HardwareId
        assert_eq!(mappings[1].selected_saved_index, Some(0));
        assert_eq!(mappings[1].match_kind, MatchKind::HardwareId);
        assert!(mappings[1].enabled);

        // Live 2 got Saved 1 via DisplaySlot
        assert_eq!(mappings[2].selected_saved_index, Some(1));
        assert_eq!(mappings[2].match_kind, MatchKind::DisplaySlot);
        assert!(mappings[2].enabled);

        // Live 0 couldn't reuse Saved 0 (already taken by HardwareId), and Saved 1 was taken by DisplaySlot,
        // Wait: Pass 2 (FriendlyName) runs BEFORE Pass 3 (DisplaySlot)!
        // Let's check: Live 0 has name "DELL U2723QE" (Saved 0 already taken in Pass 1), so Live 0 is Unmatched!
        assert_eq!(mappings[0].selected_saved_index, None);
        assert_eq!(mappings[0].match_kind, MatchKind::Unmatched);
        assert!(!mappings[0].enabled);
    }

    #[test]
    fn auto_match_friendly_name_beats_display_slot() {
        let saved = vec![make_saved(r"\\.\DISPLAY1", "ASUS ProArt", r"\\?\DISPLAY#AUS1234#1")];
        let live = vec![
            make_live(r"\\.\DISPLAY1", "Other Monitor", r"\\?\DISPLAY#OTH0000#1", true),
            make_live(r"\\.\DISPLAY2", "asus proart", r"\\?\DISPLAY#AUS1234#NEW", true),
        ];

        let mappings = auto_match_monitors(&live, &saved);
        assert_eq!(mappings[0].selected_saved_index, None);
        assert_eq!(mappings[0].match_kind, MatchKind::Unmatched);
        assert_eq!(mappings[1].selected_saved_index, Some(0));
        assert_eq!(mappings[1].match_kind, MatchKind::FriendlyName);
    }

    #[test]
    fn localized_build_profile_error_differs_between_ko_and_en() {
        let ko_err = build_profile_in(&[], String::new(), Language::Ko).unwrap_err();
        let en_err = build_profile_in(&[], String::new(), Language::En).unwrap_err();
        assert_ne!(ko_err, en_err);
    }
}
