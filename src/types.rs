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

/// Currently active display monitor discovered via Win32 APIs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveMonitor {
    pub gdi_device_name: String,
    pub friendly_name: String,
    pub monitor_device_path: String,
    pub resolution: [u32; 2],
    pub is_primary: bool,
    pub hdr_enabled: bool,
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
}

/// Monitor calibration snapshot stored inside a portable JSON profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedMonitor {
    pub friendly_name: String,
    pub monitor_device_path: String,
    pub gdi_device_name: String,
    pub resolution: [u32; 2],
    pub is_primary: bool,
    pub ramp: GammaRamp,
}

impl SavedMonitor {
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
    HardwareId,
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
            resolution: [2560, 1440],
            is_primary: true,
            hdr_enabled: false,
            current_ramp: None,
            read_error: None,
        };
        assert_eq!(mon.display_label(), r"LG ULTRAGEAR (\\.\DISPLAY1)");
        assert_eq!(mon.short_hardware_id(), "GSM5B9F · UID4356");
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
            resolution: [0, 0],
            is_primary: false,
            hdr_enabled: false,
            current_ramp: None,
            read_error: None,
        };
        assert_eq!(empty_mon.display_label_in(Language::Ko), "알 수 없는 디스플레이");
        assert_eq!(empty_mon.display_label_in(Language::En), "Unknown Display");
    }
}
