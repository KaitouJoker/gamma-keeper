use serde::{Deserialize, Serialize};

use crate::i18n;
use crate::settings::Language;

/// 256-entry per-channel 16-bit Windows GDI gamma LUT.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GammaRamp {
    pub red: Vec<u16>,
    pub green: Vec<u16>,
    pub blue: Vec<u16>,
}

impl GammaRamp {
    /// Expected number of LUT entries per RGB channel.
    pub const LEN: usize = 256;

    /// Returns an exact linear (gamma 1.0) identity ramp.
    pub fn identity() -> Self {
        let linear: Vec<u16> = (0..Self::LEN)
            .map(|i| ((i * 65535 + 127) / 255) as u16)
            .collect();
        Self {
            red: linear.clone(),
            green: linear.clone(),
            blue: linear,
        }
    }

    /// Validates that each RGB channel has exactly 256 entries, returning a localized error message.
    pub fn validate_in(&self, lang: Language) -> Result<(), String> {
        if self.red.len() != Self::LEN
            || self.green.len() != Self::LEN
            || self.blue.len() != Self::LEN
        {
            return Err(i18n::text(lang).ramp_len_error(
                self.red.len(),
                self.green.len(),
                self.blue.len(),
            ));
        }
        Ok(())
    }

    /// Validates that each RGB channel has exactly 256 entries.
    pub fn validate(&self) -> Result<(), String> {
        self.validate_in(Language::En)
    }

    /// Returns true if the ramp is valid and matches a linear identity ramp
    /// (either `((i * 65535 + 127) / 255)` or Windows' `i << 8` linear ramp).
    pub fn is_identity(&self) -> bool {
        if self.validate().is_err() {
            return false;
        }
        if *self == Self::identity() {
            return true;
        }
        // Some Windows display drivers report an uncalibrated linear LUT as `i * 256`.
        [&self.red, &self.green, &self.blue].into_iter().all(|ch| {
            ch.iter()
                .enumerate()
                .all(|(i, &v)| v == ((i as u16) << 8))
        })
    }

    /// Estimates effective gamma exponent `[R, G, B]` around midtones (`i = 32..=224`)
    /// by fitting `lut[i] / 65535.0 ≈ (i / 255.0)^gamma` via least squares in log-log space.
    pub fn estimate_rgb_gamma(&self) -> [f32; 3] {
        [
            estimate_channel_gamma(&self.red),
            estimate_channel_gamma(&self.green),
            estimate_channel_gamma(&self.blue),
        ]
    }

    /// Returns the maximum absolute deviation from the linear identity ramp across all channels.
    pub fn max_deviation_from_linear(&self) -> u16 {
        let mut max_dev = 0u16;
        for channel in [&self.red, &self.green, &self.blue] {
            for (i, &val) in channel.iter().take(Self::LEN).enumerate() {
                let linear = ((i * 65535 + 127) / 255) as u16;
                max_dev = max_dev.max(val.abs_diff(linear));
            }
        }
        max_dev
    }
}

fn estimate_channel_gamma(channel: &[u16]) -> f32 {
    if channel.len() != GammaRamp::LEN {
        return 1.0;
    }

    let mut sum_xx = 0.0f64;
    let mut sum_xy = 0.0f64;

    for i in 32..=224 {
        let x = i as f64 / 255.0;
        let y = channel[i] as f64 / 65535.0;
        if y <= 0.0 || y >= 1.0 {
            continue;
        }
        let lx = x.ln();
        let ly = y.ln();
        sum_xx += lx * lx;
        sum_xy += lx * ly;
    }

    if sum_xx <= f64::EPSILON {
        return 1.0;
    }

    let gamma = (sum_xy / sum_xx) as f32;
    if gamma.is_finite() && gamma > 0.0 {
        gamma.clamp(0.1, 10.0)
    } else {
        1.0
    }
}

/// Shared display label formatting for live and saved monitors.
fn format_display_label(friendly_name: &str, gdi_device_name: &str, lang: Language) -> String {
    let friendly = friendly_name.trim();
    let gdi = gdi_device_name.trim();
    match (friendly.is_empty(), gdi.is_empty()) {
        (false, false) => format!("{friendly} ({gdi})"),
        (false, true) => friendly.to_string(),
        (true, false) => gdi.to_string(),
        (true, true) => i18n::text(lang).unknown_display.to_string(),
    }
}

/// Extracts the PnP monitor identifier (e.g. `GBT270E`) from a Windows device interface path
/// such as `\\?\DISPLAY#GBT270E#5&fa7c712&13&UID4353#{...}`.
pub fn parse_pnp_id_from_path(monitor_device_path: &str) -> String {
    let trimmed = monitor_device_path.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    let cleaned = trimmed
        .strip_prefix(r"\\?\")
        .or_else(|| trimmed.strip_prefix(r"\\.\"))
        .unwrap_or(trimmed);

    let mut parts = cleaned.split('#');
    match (parts.next(), parts.next()) {
        (Some(prefix), Some(pnp))
            if prefix.eq_ignore_ascii_case("DISPLAY") && !pnp.trim().is_empty() =>
        {
            pnp.trim().to_ascii_uppercase()
        }
        _ => String::new(),
    }
}

/// Extracts a concise hardware identifier from a Windows device interface path.
/// Example: `\\?\DISPLAY#GSM5B9F#5&2c7e3b1f&0&UID4356#{e6f07b5f-...}` -> `GSM5B9F · UID4356`.
fn format_short_hardware_id(monitor_device_path: &str, fallback_gdi: &str) -> String {
    let trimmed = monitor_device_path.trim();
    if trimmed.is_empty() {
        return if fallback_gdi.trim().is_empty() {
            "N/A".to_string()
        } else {
            fallback_gdi.trim().to_string()
        };
    }

    let cleaned = trimmed
        .strip_prefix(r"\\?\")
        .or_else(|| trimmed.strip_prefix(r"\\.\"))
        .unwrap_or(trimmed);

    let parts: Vec<&str> = cleaned.split('#').collect();
    if parts.len() >= 3 && parts[0].eq_ignore_ascii_case("DISPLAY") {
        let model = parts[1];
        let instance = parts[2];
        if let Some(uid_pos) = instance.rfind("UID") {
            return format!("{model} · {}", &instance[uid_pos..]);
        }
        let short_inst: String = instance.chars().take(12).collect();
        return format!("{model} · {short_inst}");
    }

    cleaned.chars().take(28).collect()
}

/// Hardware identity extracted from raw VESA EDID bytes.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EdidIdentity {
    pub pnp_id: Option<String>,
    pub serial: Option<String>,
    pub hash: String,
}

/// Parses invariant monitor identity fields from raw EDID bytes (128+ bytes).
///
/// - Rejects truncated/malformed buffers shorter than 128 bytes.
/// - Extracts PnP ID (`edid[8..12]`: 3-letter compressed manufacturer + 4-hex product code).
/// - Prefers a non-empty `0xFF` ASCII serial descriptor in `edid[54..126]`, falling back to
///   numeric serial `edid[12..16]` while rejecting dummy placeholders (`0x00000000`,
///   `0x01010101`, `0xFFFFFFFF`).
/// - Computes a deterministic SHA-256 hex fingerprint over the raw EDID bytes.
pub fn parse_edid_identity(edid: &[u8]) -> EdidIdentity {
    if edid.len() < 128 {
        return EdidIdentity::default();
    }

    let pnp_id = parse_edid_pnp_id(edid);
    let serial = parse_edid_ascii_serial(edid).or_else(|| parse_edid_numeric_serial(edid));
    let hash = sha256_hex(edid);

    EdidIdentity {
        pnp_id,
        serial,
        hash,
    }
}

fn parse_edid_pnp_id(edid: &[u8]) -> Option<String> {
    if edid.len() < 12 {
        return None;
    }
    let raw_mfg = u16::from_be_bytes([edid[8], edid[9]]);
    let c1 = ((raw_mfg >> 10) & 0x1F) as u8;
    let c2 = ((raw_mfg >> 5) & 0x1F) as u8;
    let c3 = (raw_mfg & 0x1F) as u8;
    if !(1..=26).contains(&c1) || !(1..=26).contains(&c2) || !(1..=26).contains(&c3) {
        return None;
    }
    let mfg = [b'A' + c1 - 1, b'A' + c2 - 1, b'A' + c3 - 1];
    let prod = u16::from_le_bytes([edid[10], edid[11]]);
    Some(format!(
        "{}{}{}{:04X}",
        mfg[0] as char, mfg[1] as char, mfg[2] as char, prod
    ))
}

fn parse_edid_ascii_serial(edid: &[u8]) -> Option<String> {
    for block in edid[54..126].chunks_exact(18) {
        if block[0] == 0x00 && block[1] == 0x00 && block[2] == 0x00 && block[3] == 0xFF {
            let mut bytes = Vec::with_capacity(13);
            for &b in &block[5..18] {
                if b == 0x00 || b == 0x0A {
                    break;
                }
                if (0x20..=0x7E).contains(&b) {
                    bytes.push(b);
                }
            }
            let text = String::from_utf8_lossy(&bytes).trim().to_string();
            if !text.is_empty() && !text.bytes().all(|b| b == b'0') {
                return Some(text);
            }
        }
    }
    None
}

fn parse_edid_numeric_serial(edid: &[u8]) -> Option<String> {
    if edid.len() < 16 {
        return None;
    }
    let numeric = u32::from_le_bytes([edid[12], edid[13], edid[14], edid[15]]);
    match numeric {
        0x0000_0000 | 0x0101_0101 | 0xFFFF_FFFF => None,
        _ => Some(format!("{numeric:08X}")),
    }
}

/// Computes a lowercase SHA-256 hex digest with zero external crate dependencies.
pub(crate) fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];

    let mut state: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(data.len() + 72);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
        state[5] = state[5].wrapping_add(f);
        state[6] = state[6].wrapping_add(g);
        state[7] = state[7].wrapping_add(h);
    }

    let mut out = String::with_capacity(64);
    for word in state {
        use std::fmt::Write;
        let _ = write!(out, "{word:08x}");
    }
    out
}

/// Currently active display monitor discovered via Win32 APIs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveMonitor {
    pub gdi_device_name: String,
    pub friendly_name: String,
    pub monitor_device_path: String,
    #[serde(default)]
    pub pnp_id: String,
    #[serde(default)]
    pub edid_serial: Option<String>,
    #[serde(default)]
    pub edid_hash: Option<String>,
    #[serde(default)]
    pub connector_label: String,
    #[serde(default)]
    pub output_technology: Option<u32>,
    #[serde(default)]
    pub connector_instance: Option<u32>,
    #[serde(default)]
    pub desktop_origin: [i32; 2],
    pub resolution: [u32; 2],
    pub is_primary: bool,
    pub hdr_enabled: bool,
    #[serde(default)]
    pub wcs_calibration_profile: Option<String>,
    #[serde(default)]
    pub wcs_per_user: bool,
    pub current_ramp: Option<GammaRamp>,
    pub read_error: Option<String>,
}

impl LiveMonitor {
    /// Human-friendly label combining model name and GDI slot.
    pub fn display_label(&self) -> String {
        self.display_label_in(Language::En)
    }

    /// Localized human-friendly label combining model name and GDI slot.
    pub fn display_label_in(&self, lang: Language) -> String {
        format_display_label(&self.friendly_name, &self.gdi_device_name, lang)
    }

    /// Concise hardware identifier suitable for UI badges/subtitles.
    pub fn short_hardware_id(&self) -> String {
        format_short_hardware_id(&self.monitor_device_path, &self.gdi_device_name)
    }

    /// Returns `true` when Windows WCS currently uses a Gamma Keeper persistent `vcgt` ICC profile.
    pub fn is_persistent_gamma_keeper_icc(&self) -> bool {
        self.wcs_calibration_profile
            .as_deref()
            .is_some_and(crate::icc::is_gamma_keeper_profile_name)
    }
}

/// Monitor calibration snapshot stored inside a portable JSON profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedMonitor {
    pub friendly_name: String,
    pub monitor_device_path: String,
    pub gdi_device_name: String,
    #[serde(default)]
    pub pnp_id: String,
    #[serde(default)]
    pub edid_serial: Option<String>,
    #[serde(default)]
    pub edid_hash: Option<String>,
    #[serde(default)]
    pub connector_label: String,
    #[serde(default)]
    pub output_technology: Option<u32>,
    #[serde(default)]
    pub connector_instance: Option<u32>,
    #[serde(default)]
    pub desktop_origin: [i32; 2],
    pub resolution: [u32; 2],
    pub is_primary: bool,
    pub ramp: GammaRamp,
}

impl SavedMonitor {
    /// Creates a `SavedMonitor` snapshot from a live monitor and its target gamma ramp.
    pub fn from_live(mon: &LiveMonitor, ramp: GammaRamp) -> Self {
        Self {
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
            ramp,
        }
    }

    /// Human-friendly label combining model name and saved GDI slot.
    pub fn display_label(&self) -> String {
        self.display_label_in(Language::En)
    }

    /// Localized human-friendly label combining model name and saved GDI slot.
    pub fn display_label_in(&self, lang: Language) -> String {
        format_display_label(&self.friendly_name, &self.gdi_device_name, lang)
    }

    /// Concise hardware identifier suitable for UI badges/subtitles.
    pub fn short_hardware_id(&self) -> String {
        format_short_hardware_id(&self.monitor_device_path, &self.gdi_device_name)
    }
}

/// Portable JSON profile containing gamma ramps for one or more monitors.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GammaProfile {
    pub format_version: u32,
    pub created_at: String,
    pub note: String,
    pub monitors: Vec<SavedMonitor>,
}

impl GammaProfile {
    /// Current schema version for serialized profile files.
    pub const CURRENT_FORMAT_VERSION: u32 = 1;
}

/// How a live monitor was automatically matched to a saved profile entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchKind {
    EdidSerial,
    HardwareId,
    EdidFingerprint,
    ConnectorPort,
    FriendlyName,
    DisplaySlot,
    Unmatched,
}

/// Per-live-monitor restore selection and last application result.
#[derive(Debug, Clone)]
pub struct MonitorApplyMapping {
    pub target_gdi_name: String,
    pub enabled: bool,
    pub selected_saved_index: Option<usize>,
    pub match_kind: MatchKind,
    pub last_status: Option<Result<String, String>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic_gamma_ramp(gamma: f64) -> GammaRamp {
        let curve: Vec<u16> = (0..256)
            .map(|i| {
                let x = i as f64 / 255.0;
                let y = x.powf(gamma);
                (y * 65535.0).round().clamp(0.0, 65535.0) as u16
            })
            .collect();
        GammaRamp {
            red: curve.clone(),
            green: curve.clone(),
            blue: curve,
        }
    }

    #[test]
    fn identity_ramp_is_valid_linear_and_zero_deviation() {
        let ramp = GammaRamp::identity();
        assert!(ramp.validate().is_ok());
        assert!(ramp.is_identity());
        assert_eq!(ramp.red[0], 0);
        assert_eq!(ramp.red[255], 65535);
        assert_eq!(ramp.max_deviation_from_linear(), 0);
        let g = ramp.estimate_rgb_gamma();
        for ch in g {
            assert!((ch - 1.0).abs() < 0.005, "expected ~1.0, got {ch}");
        }
    }

    #[test]
    fn validate_rejects_wrong_length() {
        let mut ramp = GammaRamp::identity();
        ramp.green.pop();
        assert!(ramp.validate().is_err());
        assert!(!ramp.is_identity());
    }

    #[test]
    fn small_perturbation_is_not_identity_and_u8_linear_is_identity() {
        let mut perturbed = GammaRamp::identity();
        perturbed.red[128] += 10;
        assert!(!perturbed.is_identity());
        assert_eq!(perturbed.max_deviation_from_linear(), 10);

        let linear_256: Vec<u16> = (0..256).map(|i| (i as u16) << 8).collect();
        let gdi_default = GammaRamp {
            red: linear_256.clone(),
            green: linear_256.clone(),
            blue: linear_256,
        };
        assert!(gdi_default.is_identity());
    }

    #[test]
    fn estimate_rgb_gamma_recovers_known_curves() {
        let r22 = synthetic_gamma_ramp(2.2);
        assert!(!r22.is_identity());
        assert!(r22.max_deviation_from_linear() > 5000);
        let est = r22.estimate_rgb_gamma();
        for ch in est {
            assert!((ch - 2.2).abs() < 0.02, "expected ~2.2, got {ch}");
        }

        let r045 = synthetic_gamma_ramp(0.45);
        let est_low = r045.estimate_rgb_gamma();
        for ch in est_low {
            assert!((ch - 0.45).abs() < 0.02, "expected ~0.45, got {ch}");
        }
    }

    #[test]
    fn short_hardware_id_parses_windows_interface_path() {
        let mon = LiveMonitor {
            gdi_device_name: r"\\.\DISPLAY1".to_string(),
            friendly_name: "LG ULTRAGEAR".to_string(),
            monitor_device_path:
                r"\\?\DISPLAY#GSM5B9F#5&2c7e3b1f&0&UID4356#{e6f07b5f-ee97-4a90-b076-33f57bf4eaa7}"
                    .to_string(),
            pnp_id: "GSM5B9F".to_string(),
            edid_serial: None,
            edid_hash: None,
            connector_label: "DisplayPort #0".to_string(),
            output_technology: Some(10),
            connector_instance: Some(0),
            desktop_origin: [0, 0],
            resolution: [2560, 1440],
            is_primary: true,
            hdr_enabled: false,
            wcs_calibration_profile: None,
            wcs_per_user: false,
            current_ramp: None,
            read_error: None,
        };
        assert_eq!(mon.display_label(), r"LG ULTRAGEAR (\\.\DISPLAY1)");
        assert_eq!(mon.short_hardware_id(), "GSM5B9F · UID4356");
        assert!(!mon.is_persistent_gamma_keeper_icc());
        assert_eq!(
            parse_pnp_id_from_path(&mon.monitor_device_path),
            "GSM5B9F"
        );

        let mut gk_mon = mon.clone();
        gk_mon.wcs_calibration_profile = Some("GammaKeeper_GSM5B9F_a1b2c3d4.icc".to_string());
        assert!(gk_mon.is_persistent_gamma_keeper_icc());

        let mut dccw_mon = mon;
        dccw_mon.wcs_calibration_profile = Some("CalibratedDisplayProfile-4.icc".to_string());
        assert!(!dccw_mon.is_persistent_gamma_keeper_icc());
    }

    #[test]
    fn localized_validation_and_unknown_display_label() {
        let mut ramp = GammaRamp::identity();
        ramp.red.pop();
        let ko_err = ramp.validate_in(Language::Ko).unwrap_err();
        let en_err = ramp.validate_in(Language::En).unwrap_err();
        assert_ne!(ko_err, en_err);
        assert!(ko_err.contains("256"));
        assert!(en_err.contains("256"));

        let empty_mon = LiveMonitor {
            gdi_device_name: String::new(),
            friendly_name: String::new(),
            monitor_device_path: String::new(),
            pnp_id: String::new(),
            edid_serial: None,
            edid_hash: None,
            connector_label: String::new(),
            output_technology: None,
            connector_instance: None,
            desktop_origin: [0, 0],
            resolution: [0, 0],
            is_primary: false,
            hdr_enabled: false,
            wcs_calibration_profile: None,
            wcs_per_user: false,
            current_ramp: None,
            read_error: None,
        };
        assert_eq!(empty_mon.display_label_in(Language::Ko), "알 수 없는 디스플레이");
        assert_eq!(empty_mon.display_label_in(Language::En), "Unknown Display");
    }

    fn make_synthetic_edid(
        mfg: &str,
        product_code: u16,
        numeric_serial: u32,
        ascii_serial: Option<&str>,
    ) -> [u8; 128] {
        let mut edid = [0u8; 128];
        edid[0..8].copy_from_slice(&[0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00]);
        let b = mfg.as_bytes();
        let encoded_mfg = (((b[0] - b'A' + 1) as u16) << 10)
            | (((b[1] - b'A' + 1) as u16) << 5)
            | ((b[2] - b'A' + 1) as u16);
        edid[8..10].copy_from_slice(&encoded_mfg.to_be_bytes());
        edid[10..12].copy_from_slice(&product_code.to_le_bytes());
        edid[12..16].copy_from_slice(&numeric_serial.to_le_bytes());

        if let Some(sn) = ascii_serial {
            edid[54..58].copy_from_slice(&[0x00, 0x00, 0x00, 0xFF]);
            let mut slot = [b' '; 13];
            let sn_bytes = sn.as_bytes();
            let copy_len = sn_bytes.len().min(13);
            slot[..copy_len].copy_from_slice(&sn_bytes[..copy_len]);
            if copy_len < 13 {
                slot[copy_len] = 0x0A;
            }
            edid[59..72].copy_from_slice(&slot);
        }
        edid
    }

    #[test]
    fn sha256_matches_nist_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn parse_edid_identity_prefers_ascii_serial_over_dummy_numeric() {
        let edid = make_synthetic_edid("GBT", 0x270E, 0x0101_0101, Some("20490B002169"));
        let id = parse_edid_identity(&edid);
        assert_eq!(id.pnp_id.as_deref(), Some("GBT270E"));
        assert_eq!(id.serial.as_deref(), Some("20490B002169"));
        assert_eq!(id.hash.len(), 64);
    }

    #[test]
    fn parse_edid_identity_rejects_dummy_numeric_when_no_ascii_serial() {
        for dummy in [0x0000_0000u32, 0x0101_0101u32, 0xFFFF_FFFFu32] {
            let edid = make_synthetic_edid("GSM", 0x58DE, dummy, None);
            let id = parse_edid_identity(&edid);
            assert_eq!(id.pnp_id.as_deref(), Some("GSM58DE"));
            assert_eq!(id.serial, None, "dummy {dummy:#010X} must be rejected");
            assert_eq!(id.hash.len(), 64);
        }
    }

    #[test]
    fn parse_edid_identity_accepts_valid_numeric_serial_and_prefers_ascii() {
        let numeric_only = make_synthetic_edid("DEL", 0xA1B2, 0x12AB_34CD, None);
        let id_num = parse_edid_identity(&numeric_only);
        assert_eq!(id_num.pnp_id.as_deref(), Some("DELA1B2"));
        assert_eq!(id_num.serial.as_deref(), Some("12AB34CD"));

        let both = make_synthetic_edid("DEL", 0xA1B2, 0x12AB_34CD, Some("CN0ABC123"));
        let id_both = parse_edid_identity(&both);
        assert_eq!(id_both.serial.as_deref(), Some("CN0ABC123"));
        assert_ne!(id_num.hash, id_both.hash);
    }

    #[test]
    fn parse_edid_identity_handles_malformed_short_edid() {
        assert_eq!(parse_edid_identity(&[]), EdidIdentity::default());
        assert_eq!(parse_edid_identity(&[0x00, 0xFF, 0xFF]), EdidIdentity::default());
        assert_eq!(parse_edid_identity(&[0xAA; 127]), EdidIdentity::default());
    }
}
