use std::cmp::Reverse;
use std::collections::HashMap;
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
                pnp_id: mon.pnp_id.clone(),
                edid_serial: mon.edid_serial.clone(),
                edid_hash: mon.edid_hash.clone(),
                connector_label: mon.connector_label.clone(),
                output_technology: mon.output_technology,
                connector_instance: mon.connector_instance,
                desktop_origin: mon.desktop_origin,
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
/// 1. Invariant `edid_serial` (with `pnp_id` check when both present)
/// 2. Persistent `monitor_device_path` (case-insensitive)
/// 3. Unambiguous `edid_hash` fingerprint (1:1 unique among remaining candidates)
/// 4. Same model + GPU connector port `(output_technology, connector_instance)` when unique
/// 5. EDID `friendly_name` (breaking ties via `desktop_origin`, `resolution`, `is_primary`)
/// 6. GDI display slot `gdi_device_name` (case-insensitive)
///
/// Higher-priority passes are never stolen by lower-priority matches, and each saved monitor
/// entry can be assigned at most once during auto-matching.
pub fn auto_match_monitors(
    live: &[LiveMonitor],
    saved: &[SavedMonitor],
) -> Vec<MonitorApplyMapping> {
    let mut assigned_saved = vec![false; saved.len()];
    let mut matches: Vec<Option<(usize, MatchKind)>> = vec![None; live.len()];

    // Pass 1: Invariant EDID serial number (+ PnP ID when both present)
    assign_pass(
        live,
        saved,
        &mut assigned_saved,
        &mut matches,
        MatchKind::EdidSerial,
        |l, s| {
            let Some(ls) = l.edid_serial.as_deref().map(str::trim).filter(|v| !v.is_empty()) else {
                return false;
            };
            let Some(ss) = s.edid_serial.as_deref().map(str::trim).filter(|v| !v.is_empty()) else {
                return false;
            };
            if !ls.eq_ignore_ascii_case(ss) {
                return false;
            }
            let lp = l.pnp_id.trim();
            let sp = s.pnp_id.trim();
            lp.is_empty() || sp.is_empty() || lp.eq_ignore_ascii_case(sp)
        },
    );

    // Pass 2: Persistent hardware device interface path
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

    // Pass 3: Unambiguous EDID fingerprint hash (skip identical-EDID duplicates)
    assign_unique_edid_hash_pass(live, saved, &mut assigned_saved, &mut matches);

    // Pass 4: Same model + GPU connector port `(output_technology, connector_instance)` when 1:1 unique
    assign_unique_connector_pass(live, saved, &mut assigned_saved, &mut matches);

    // Pass 5: EDID friendly model name with geometry/primary tie-breaking
    assign_friendly_name_pass(live, saved, &mut assigned_saved, &mut matches);

    // Pass 6: GDI display slot (e.g. \\.\DISPLAY1)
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

fn assign_unique_edid_hash_pass(
    live: &[LiveMonitor],
    saved: &[SavedMonitor],
    assigned_saved: &mut [bool],
    matches: &mut [Option<(usize, MatchKind)>],
) {
    let mut live_counts: HashMap<String, usize> = HashMap::new();
    let mut saved_counts: HashMap<String, usize> = HashMap::new();

    for (l_idx, l_mon) in live.iter().enumerate() {
        if matches[l_idx].is_some() {
            continue;
        }
        if let Some(hash) = normalized_non_empty(l_mon.edid_hash.as_deref()) {
            *live_counts.entry(hash).or_insert(0) += 1;
        }
    }
    for (s_idx, s_mon) in saved.iter().enumerate() {
        if assigned_saved[s_idx] {
            continue;
        }
        if let Some(hash) = normalized_non_empty(s_mon.edid_hash.as_deref()) {
            *saved_counts.entry(hash).or_insert(0) += 1;
        }
    }

    let mut pairs = Vec::new();
    for (l_idx, l_mon) in live.iter().enumerate() {
        if matches[l_idx].is_some() {
            continue;
        }
        let Some(l_hash) = normalized_non_empty(l_mon.edid_hash.as_deref()) else {
            continue;
        };
        if live_counts.get(&l_hash).copied() != Some(1)
            || saved_counts.get(&l_hash).copied() != Some(1)
        {
            continue;
        }
        if let Some((s_idx, _)) = saved.iter().enumerate().find(|(s_idx, s_mon)| {
            !assigned_saved[*s_idx]
                && normalized_non_empty(s_mon.edid_hash.as_deref()).as_deref() == Some(&l_hash)
        }) {
            pairs.push((l_idx, s_idx));
        }
    }

    for (l_idx, s_idx) in pairs {
        if matches[l_idx].is_none() && !assigned_saved[s_idx] {
            assigned_saved[s_idx] = true;
            matches[l_idx] = Some((s_idx, MatchKind::EdidFingerprint));
        }
    }
}

fn assign_unique_connector_pass(
    live: &[LiveMonitor],
    saved: &[SavedMonitor],
    assigned_saved: &mut [bool],
    matches: &mut [Option<(usize, MatchKind)>],
) {
    let mut pairs = Vec::new();
    for (l_idx, l_mon) in live.iter().enumerate() {
        if matches[l_idx].is_some() {
            continue;
        }
        let matching_saved: Vec<usize> = saved
            .iter()
            .enumerate()
            .filter(|(s_idx, s_mon)| !assigned_saved[*s_idx] && same_model_and_connector(l_mon, s_mon))
            .map(|(s_idx, _)| s_idx)
            .collect();
        if matching_saved.len() != 1 {
            continue;
        }
        let s_idx = matching_saved[0];
        let s_mon = &saved[s_idx];
        let matching_live_count = live
            .iter()
            .enumerate()
            .filter(|(other_l, other_mon)| {
                matches[*other_l].is_none() && same_model_and_connector(other_mon, s_mon)
            })
            .count();
        if matching_live_count == 1 {
            pairs.push((l_idx, s_idx));
        }
    }

    for (l_idx, s_idx) in pairs {
        if matches[l_idx].is_none() && !assigned_saved[s_idx] {
            assigned_saved[s_idx] = true;
            matches[l_idx] = Some((s_idx, MatchKind::ConnectorPort));
        }
    }
}

fn assign_friendly_name_pass(
    live: &[LiveMonitor],
    saved: &[SavedMonitor],
    assigned_saved: &mut [bool],
    matches: &mut [Option<(usize, MatchKind)>],
) {
    let mut scored_pairs: Vec<(u8, usize, usize)> = Vec::new();
    for (l_idx, l_mon) in live.iter().enumerate() {
        if matches[l_idx].is_some() {
            continue;
        }
        let ln = l_mon.friendly_name.trim();
        if ln.is_empty() {
            continue;
        }
        for (s_idx, s_mon) in saved.iter().enumerate() {
            if assigned_saved[s_idx] {
                continue;
            }
            let sn = s_mon.friendly_name.trim();
            if sn.is_empty() || !ln.eq_ignore_ascii_case(sn) {
                continue;
            }
            let origin_score = u8::from(l_mon.desktop_origin == s_mon.desktop_origin) * 4;
            let res_score =
                u8::from(l_mon.resolution == s_mon.resolution && l_mon.resolution != [0, 0]) * 2;
            let primary_score = u8::from(l_mon.is_primary == s_mon.is_primary);
            scored_pairs.push((origin_score + res_score + primary_score, l_idx, s_idx));
        }
    }

    scored_pairs.sort_by_key(|&(score, l_idx, s_idx)| (Reverse(score), l_idx, s_idx));
    for (_, l_idx, s_idx) in scored_pairs {
        if matches[l_idx].is_none() && !assigned_saved[s_idx] {
            assigned_saved[s_idx] = true;
            matches[l_idx] = Some((s_idx, MatchKind::FriendlyName));
        }
    }
}

fn normalized_non_empty(opt: Option<&str>) -> Option<String> {
    opt.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase)
}

fn same_model_and_connector(l: &LiveMonitor, s: &SavedMonitor) -> bool {
    let same_connector = l.output_technology.is_some()
        && l.output_technology == s.output_technology
        && l.connector_instance.is_some()
        && l.connector_instance == s.connector_instance;
    if !same_connector {
        return false;
    }

    let lp = l.pnp_id.trim();
    let sp = s.pnp_id.trim();
    if !lp.is_empty() && !sp.is_empty() {
        return lp.eq_ignore_ascii_case(sp);
    }

    let ln = l.friendly_name.trim();
    let sn = s.friendly_name.trim();
    !ln.is_empty() && !sn.is_empty() && ln.eq_ignore_ascii_case(sn)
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
            pnp_id: String::new(),
            edid_serial: None,
            edid_hash: None,
            connector_label: String::new(),
            output_technology: None,
            connector_instance: None,
            desktop_origin: [0, 0],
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
            pnp_id: String::new(),
            edid_serial: None,
            edid_hash: None,
            connector_label: String::new(),
            output_technology: None,
            connector_instance: None,
            desktop_origin: [0, 0],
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

    #[test]
    fn auto_match_distinguishes_identical_models_by_edid_serial_after_driver_reinstall() {
        let mut s0 = make_saved(
            r"\\.\DISPLAY1",
            "AORUS FI27Q-X",
            r"\\?\DISPLAY#GBT270E#5&fa7c712&13&UID4353#{e6f07b5f}",
        );
        s0.pnp_id = "GBT270E".to_string();
        s0.edid_serial = Some("20490B002169".to_string());
        s0.edid_hash = Some("hash_unit_a".to_string());
        s0.connector_label = "DisplayPort #0".to_string();
        s0.output_technology = Some(10);
        s0.connector_instance = Some(0);

        let mut s1 = make_saved(
            r"\\.\DISPLAY2",
            "AORUS FI27Q-X",
            r"\\?\DISPLAY#GBT270E#5&fa7c712&13&UID4354#{e6f07b5f}",
        );
        s1.pnp_id = "GBT270E".to_string();
        s1.edid_serial = Some("20490B009999".to_string());
        s1.edid_hash = Some("hash_unit_b".to_string());
        s1.connector_label = "DisplayPort #1".to_string();
        s1.output_technology = Some(10);
        s1.connector_instance = Some(1);

        // Simulate Nvidia driver reinstall: bus-instance & UID changed AND GDI slots swapped!
        let mut l0 = make_live(
            r"\\.\DISPLAY1",
            "AORUS FI27Q-X",
            r"\\?\DISPLAY#GBT270E#5&fa7c712&14&UID0#{e6f07b5f}",
            true,
        );
        l0.pnp_id = "GBT270E".to_string();
        l0.edid_serial = Some("20490b009999".to_string()); // unit B now on DISPLAY1
        l0.edid_hash = Some("hash_unit_b".to_string());

        let mut l1 = make_live(
            r"\\.\DISPLAY2",
            "AORUS FI27Q-X",
            r"\\?\DISPLAY#GBT270E#5&fa7c712&14&UID1#{e6f07b5f}",
            true,
        );
        l1.pnp_id = "GBT270E".to_string();
        l1.edid_serial = Some("20490B002169".to_string()); // unit A now on DISPLAY2
        l1.edid_hash = Some("hash_unit_a".to_string());

        let mappings = auto_match_monitors(&[l0, l1], &[s0, s1]);
        assert_eq!(mappings[0].selected_saved_index, Some(1));
        assert_eq!(mappings[0].match_kind, MatchKind::EdidSerial);
        assert_eq!(mappings[1].selected_saved_index, Some(0));
        assert_eq!(mappings[1].match_kind, MatchKind::EdidSerial);
    }

    #[test]
    fn auto_match_distinguishes_identical_edids_by_connector_port_not_ambiguous_hash() {
        let identical_hash = "9c63b853f5164542691e906f0aaad31fc173cb4d9f8a4c4d04b0a89fc664bcc7";

        let mut s0 = make_saved(
            r"\\.\DISPLAY1",
            "M2352D",
            r"\\?\DISPLAY#GSM58DE#5&fa7c712&13&UID4352#{e6f07b5f}",
        );
        s0.pnp_id = "GSM58DE".to_string();
        s0.edid_hash = Some(identical_hash.to_string());
        s0.connector_label = "HDMI #0".to_string();
        s0.output_technology = Some(5);
        s0.connector_instance = Some(0);

        let mut s1 = make_saved(
            r"\\.\DISPLAY2",
            "M2352D",
            r"\\?\DISPLAY#GSM58DE#5&fa7c712&13&UID4355#{e6f07b5f}",
        );
        s1.pnp_id = "GSM58DE".to_string();
        s1.edid_hash = Some(identical_hash.to_string());
        s1.connector_label = "DisplayPort #1".to_string();
        s1.output_technology = Some(10);
        s1.connector_instance = Some(1);

        // After driver reinstall, DISPLAY1/2 swapped and device paths changed, but GPU ports remain!
        let mut l0 = make_live(
            r"\\.\DISPLAY1",
            "M2352D",
            r"\\?\DISPLAY#GSM58DE#5&fa7c712&14&UID100#{e6f07b5f}",
            true,
        );
        l0.pnp_id = "GSM58DE".to_string();
        l0.edid_hash = Some(identical_hash.to_string());
        l0.output_technology = Some(10);
        l0.connector_instance = Some(1);

        let mut l1 = make_live(
            r"\\.\DISPLAY2",
            "M2352D",
            r"\\?\DISPLAY#GSM58DE#5&fa7c712&14&UID101#{e6f07b5f}",
            true,
        );
        l1.pnp_id = "GSM58DE".to_string();
        l1.edid_hash = Some(identical_hash.to_string());
        l1.output_technology = Some(5);
        l1.connector_instance = Some(0);

        let mappings = auto_match_monitors(&[l0, l1], &[s0, s1]);
        assert_eq!(mappings[0].selected_saved_index, Some(1));
        assert_eq!(mappings[0].match_kind, MatchKind::ConnectorPort);
        assert_eq!(mappings[1].selected_saved_index, Some(0));
        assert_eq!(mappings[1].match_kind, MatchKind::ConnectorPort);
    }

    #[test]
    fn auto_match_unique_edid_fingerprint_and_friendly_name_tie_break() {
        // Unique EDID hash beats FriendlyName even when path, port, and GDI slot all changed.
        let mut s_unique = make_saved(r"\\.\DISPLAY1", "Model X", r"\\?\DISPLAY#MOD0001#OLD");
        s_unique.edid_hash = Some("unique_edid_hash_1234".to_string());

        let mut l_unique = make_live(r"\\.\DISPLAY4", "Model X", r"\\?\DISPLAY#MOD0001#NEW", true);
        l_unique.edid_hash = Some("UNIQUE_EDID_HASH_1234".to_string());

        let m_unique = auto_match_monitors(&[l_unique], &[s_unique]);
        assert_eq!(m_unique[0].selected_saved_index, Some(0));
        assert_eq!(m_unique[0].match_kind, MatchKind::EdidFingerprint);

        // Two identical models with no serial/hash/connector break ties via desktop_origin + primary.
        let mut s_left = make_saved(r"\\.\DISPLAY1", "Twin Display", r"\\?\DISPLAY#TWN0001#1");
        s_left.desktop_origin = [0, 0];
        s_left.is_primary = true;
        let mut s_right = make_saved(r"\\.\DISPLAY2", "Twin Display", r"\\?\DISPLAY#TWN0001#2");
        s_right.desktop_origin = [2560, 0];
        s_right.is_primary = false;

        let mut l_right = make_live(r"\\.\DISPLAY1", "Twin Display", r"\\?\DISPLAY#TWN0001#NEW1", true);
        l_right.desktop_origin = [2560, 0];
        l_right.is_primary = false;
        let mut l_left = make_live(r"\\.\DISPLAY2", "Twin Display", r"\\?\DISPLAY#TWN0001#NEW2", true);
        l_left.desktop_origin = [0, 0];
        l_left.is_primary = true;

        let m_ties = auto_match_monitors(&[l_right, l_left], &[s_left, s_right]);
        assert_eq!(m_ties[0].selected_saved_index, Some(1));
        assert_eq!(m_ties[0].match_kind, MatchKind::FriendlyName);
        assert_eq!(m_ties[1].selected_saved_index, Some(0));
        assert_eq!(m_ties[1].match_kind, MatchKind::FriendlyName);
    }

    #[test]
    fn loads_legacy_v1_json_without_edid_or_connector_fields() {
        let ramp_json = serde_json::to_string(&GammaRamp::identity()).unwrap();
        let legacy_json = format!(
            r#"{{
  "format_version": 1,
  "created_at": "2026-01-15T12:00:00Z",
  "note": "Legacy v1.1 profile",
  "monitors": [
    {{
      "friendly_name": "AORUS FI27Q-X",
      "monitor_device_path": "\\\\?\\DISPLAY#GBT270E#old",
      "gdi_device_name": "\\\\.\\DISPLAY1",
      "resolution": [2560, 1440],
      "is_primary": true,
      "ramp": {ramp_json}
    }}
  ]
}}"#
        );

        let temp_path = std::env::temp_dir().join(format!(
            "gamma_keeper_legacy_v1_{}.json",
            std::process::id()
        ));
        std::fs::write(&temp_path, legacy_json).unwrap();
        let profile = load_profile_from_file(&temp_path).expect("legacy v1 JSON should load");
        let _ = std::fs::remove_file(&temp_path);

        assert_eq!(profile.monitors.len(), 1);
        let mon = &profile.monitors[0];
        assert_eq!(mon.pnp_id, "");
        assert_eq!(mon.edid_serial, None);
        assert_eq!(mon.edid_hash, None);
        assert_eq!(mon.connector_label, "");
        assert_eq!(mon.output_technology, None);
        assert_eq!(mon.connector_instance, None);
        assert_eq!(mon.desktop_origin, [0, 0]);
        assert_eq!(mon.resolution, [2560, 1440]);
    }
}
