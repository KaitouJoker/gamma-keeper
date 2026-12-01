use std::fmt::Display;
use std::path::Path;

use crate::settings::Language;
use crate::types::MatchKind;

/// Complete localized UI and backend message catalog for a single `Language`.
#[derive(Debug, Clone, Copy)]
pub struct Text {
    pub lang: Language,

    // Window & Header
    pub window_title: &'static str,
    pub app_title: &'static str,
    pub header_subtitle: &'static str,
    pub theme_to_dark: &'static str,
    pub theme_to_light: &'static str,
    pub language_label: &'static str,
    pub language_tooltip: &'static str,
    pub btn_load_profile: &'static str,
    pub btn_save_current: &'static str,
    pub btn_refresh_monitors: &'static str,

    // Banner prefixes & controls
    pub banner_prefix_success: &'static str,
    pub banner_prefix_warning: &'static str,
    pub banner_prefix_danger: &'static str,
    pub banner_prefix_info: &'static str,
    pub banner_dismiss: &'static str,

    // File dialogs
    pub dialog_filter_name: &'static str,
    pub dialog_save_title: &'static str,
    pub dialog_open_title: &'static str,

    // Static banners
    pub banner_no_monitors_startup: &'static str,
    pub banner_no_monitors_refresh: &'static str,
    pub banner_none_selected: &'static str,

    // Left pane (Live monitors)
    pub left_section_title: &'static str,
    pub note_label: &'static str,
    pub note_hint: &'static str,
    pub empty_live_title: &'static str,
    pub empty_live_desc: &'static str,
    pub badge_primary: &'static str,
    pub badge_hdr_on: &'static str,
    pub unknown_resolution: &'static str,
    pub badge_identity_ramp: &'static str,
    pub hdr_read_warning: &'static str,
    pub btn_reset_default: &'static str,
    pub label_edid_serial: &'static str,
    pub label_connector_port: &'static str,
    pub label_edid_hash: &'static str,
    pub label_pnp_id: &'static str,
    pub label_hardware_path: &'static str,

    // Right pane (Restore & Mapping)
    pub right_section_title: &'static str,
    pub fallback_profile_name: &'static str,
    pub saved_monitors_prefix: &'static str,
    pub empty_mapping_live_monitors: &'static str,
    pub badge_manual_match: &'static str,
    pub badge_match_edid_serial: &'static str,
    pub badge_match_hardware_id: &'static str,
    pub badge_match_edid_fingerprint: &'static str,
    pub badge_match_connector_port: &'static str,
    pub badge_match_friendly_name: &'static str,
    pub badge_match_display_slot: &'static str,
    pub badge_match_unmatched: &'static str,
    pub target_profile_label: &'static str,
    pub skip_option: &'static str,
    pub no_current_gamma: &'static str,
    pub curve_legend_comparison: &'static str,
    pub target_skipped: &'static str,
    pub hdr_apply_warning: &'static str,
    pub btn_apply_this_monitor: &'static str,
    pub btn_apply_selected: &'static str,
    pub err_no_profile_selected: &'static str,
    pub err_invalid_profile_index: &'static str,
    pub err_invalid_saved_index_short: &'static str,

    // Empty restore state guide
    pub empty_restore_title: &'static str,
    pub empty_restore_subtitle: &'static str,
    pub empty_step1_title: &'static str,
    pub empty_step1_desc: &'static str,
    pub empty_step2_title: &'static str,
    pub empty_step2_desc: &'static str,
    pub empty_step3_title: &'static str,
    pub empty_step3_desc: &'static str,
    pub btn_open_profile_file: &'static str,

    // Gamma curve widget
    pub curve_no_lut: &'static str,
    pub curve_tooltip_comparison: &'static str,
    pub curve_tooltip_single: &'static str,

    // Native Windows ICC persistence & Calibration conflict UI
    pub badge_persistent_icc: &'static str,
    pub status_persisted_icc_short: &'static str,
    pub badge_wcs_calibration: &'static str,
    pub btn_clear_wcs_calibration: &'static str,
    pub btn_clear_wcs_calibration_full: &'static str,
    pub wcs_calibration_conflict_banner: &'static str,
    pub wcs_cal_mgmt_disabled_banner: &'static str,
    pub btn_enable_wcs_cal_mgmt: &'static str,
    pub wcs_cal_mgmt_enabled_banner: &'static str,

    // Backend static messages
    pub unknown_display: &'static str,
    pub no_saveable_monitors: &'static str,
    pub empty_profile_monitors: &'static str,
}

const KO_TEXT: Text = Text {
    lang: Language::Ko,

    window_title: "Gamma Keeper — Windows 디스플레이 감마 백업 및 복원",
    app_title: "Gamma Keeper",
    header_subtitle: "Windows 디스플레이 감마 보정 백업 및 복원",
    theme_to_dark: "다크 모드",
    theme_to_light: "라이트 모드",
    language_label: "언어",
    language_tooltip: "표시 언어를 선택합니다 (설정에 자동 저장됨)",
    btn_load_profile: "프로필 불러오기...",
    btn_save_current: "현재 보정값 저장...",
    btn_refresh_monitors: "모니터 새로고침",

    banner_prefix_success: "[완료]",
    banner_prefix_warning: "[주의]",
    banner_prefix_danger: "[오류]",
    banner_prefix_info: "[안내]",
    banner_dismiss: "닫기",

    dialog_filter_name: "Gamma Keeper 프로필 (*.json)",
    dialog_save_title: "감마 프로필 저장",
    dialog_open_title: "감마 프로필 불러오기",

    banner_no_monitors_startup: "활성화된 디스플레이를 찾지 못했습니다. 모니터 연결 상태를 확인한 뒤 새로고침하세요.",
    banner_no_monitors_refresh: "연결된 활성 모니터가 없습니다.",
    banner_none_selected: "적용하도록 선택된 모니터가 없습니다.",

    left_section_title: "현재 연결된 모니터",
    note_label: "저장 메모 (선택)",
    note_hint: "예: Nvidia 드라이버 재설치 전 보정값",
    empty_live_title: "감지된 활성 모니터가 없습니다.",
    empty_live_desc: "디스플레이 연결 상태를 확인한 뒤 상단의 '모니터 새로고침'을 눌러 주세요.",
    badge_primary: "주 모니터",
    badge_hdr_on: "HDR 켜짐",
    unknown_resolution: "해상도 미확인",
    badge_identity_ramp: "기본값 (1.0 선형)",
    hdr_read_warning: "HDR 활성 상태에서는 GDI 감마 변경이 제한될 수 있습니다.",
    btn_reset_default: "기본값(1.0) 복원",
    label_edid_serial: "EDID 시리얼",
    label_connector_port: "연결 포트",
    label_edid_hash: "EDID 지문",
    label_pnp_id: "PnP ID",
    label_hardware_path: "장치 경로",

    right_section_title: "프로필 불러오기 및 모니터별 선택 적용",
    fallback_profile_name: "프로필 파일",
    saved_monitors_prefix: "저장된 모니터:",
    empty_mapping_live_monitors: "현재 연결된 모니터가 없어 매핑할 대상이 없습니다.",
    badge_manual_match: "수동 선택",
    badge_match_edid_serial: "EDID 시리얼 일치",
    badge_match_hardware_id: "하드웨어 ID 일치",
    badge_match_edid_fingerprint: "EDID 지문 일치",
    badge_match_connector_port: "GPU 포트 일치",
    badge_match_friendly_name: "모델명 일치",
    badge_match_display_slot: "디스플레이 슬롯",
    badge_match_unmatched: "미매칭",
    target_profile_label: "적용할 프로필:",
    skip_option: "적용 안 함 (건너뛰기)",
    no_current_gamma: "현재: 감마 정보 없음",
    curve_legend_comparison: "실선: 적용할 프로필 · 점선: 현재",
    target_skipped: "적용 대상: 건너뛰기",
    hdr_apply_warning: "HDR이 켜져 있어 적용이 거부될 수 있습니다.",
    btn_apply_this_monitor: "이 모니터만 적용",
    btn_apply_selected: "선택한 모니터에 감마 적용",
    err_no_profile_selected: "적용할 저장 프로필이 선택되지 않았습니다.",
    err_invalid_profile_index: "선택한 프로필 인덱스가 유효하지 않습니다.",
    err_invalid_saved_index_short: "유효하지 않은 저장 모니터 인덱스",

    empty_restore_title: "저장된 감마 프로필을 불러와 복원하세요",
    empty_restore_subtitle: "드라이버 재설치, Windows 업데이트 또는 모니터 구성 변경 후에도 저장해 둔 256단계 RGB 감마 LUT를 즉시 되살릴 수 있습니다.",
    empty_step1_title: "1. 보정 및 전체 백업",
    empty_step1_desc: "Windows 색 교정(dccw.exe) 등으로 보정한 뒤 상단의 '현재 보정값 저장...'으로 모든 모니터를 한 파일에 백업합니다.",
    empty_step2_title: "2. 프로필 파일 열기",
    empty_step2_desc: "드라이버 재설치 후 '프로필 불러오기...'로 백업 파일을 열면 연결된 모니터를 EDID 시리얼·하드웨어 ID·EDID 지문·GPU 포트·모델명·슬롯 순으로 자동 매칭합니다.",
    empty_step3_title: "3. 모니터별 선택 적용",
    empty_step3_desc: "모니터가 추가·교체되었더라도 드롭다운에서 원하는 저장 프로필을 자유롭게 선택해 개별 또는 일괄 적용할 수 있습니다.",
    btn_open_profile_file: "프로필 파일 열기...",

    curve_no_lut: "LUT 없음",
    curve_tooltip_comparison: "실선: 적용할 프로필 감마 / 점선: 현재 모니터 감마 / 대각선: 기본(1.0)",
    curve_tooltip_single: "RGB 256단계 LUT 감마 곡선 (대각선: 기본 1.0 선형)",

    badge_persistent_icc: "영구 ICC 프로필 적용됨",
    status_persisted_icc_short: "영구 프로필 저장·적용 완료",
    badge_wcs_calibration: "Windows 색 교정 활성",
    btn_clear_wcs_calibration: "Windows 교정 해제",
    btn_clear_wcs_calibration_full: "Windows 색 교정 해제",
    wcs_calibration_conflict_banner: "Windows 디스플레이 색 교정(DCCW)이 활성화되어 있어 재부팅이나 잠금 해제 시 감마 설정이 덮어씌워질 수 있습니다. 'Windows 교정 해제'를 누르거나 Gamma Keeper로 프로필을 적용하세요.",
    wcs_cal_mgmt_disabled_banner: "이 PC에서 Windows 디스플레이 색 교정 관리(Calibration Loader)가 꺼져 있습니다. 시작 프로그램 없이 재부팅·잠금 해제 후에도 감마가 유지되려면 이 설정을 켜야 합니다.",
    btn_enable_wcs_cal_mgmt: "Windows 색 교정 관리 켜기 (관리자)",
    wcs_cal_mgmt_enabled_banner: "Windows 디스플레이 색 교정 관리를 켰습니다. 이제 적용한 감마가 재부팅 후에도 Windows에서 자동 유지됩니다.",

    unknown_display: "알 수 없는 디스플레이",
    no_saveable_monitors: "저장할 수 있는 모니터 감마 램프가 없습니다. 모니터 연결 상태나 HDR 설정을 확인해 주세요.",
    empty_profile_monitors: "프로필에 저장된 모니터 정보가 없습니다.",
};

const EN_TEXT: Text = Text {
    lang: Language::En,

    window_title: "Gamma Keeper — Windows Display Gamma Backup & Restore",
    app_title: "Gamma Keeper",
    header_subtitle: "Backup & restore Windows display gamma calibration",
    theme_to_dark: "Dark Mode",
    theme_to_light: "Light Mode",
    language_label: "Language",
    language_tooltip: "Select display language (saved automatically)",
    btn_load_profile: "Load Profile...",
    btn_save_current: "Save Current...",
    btn_refresh_monitors: "Refresh Monitors",

    banner_prefix_success: "[Done]",
    banner_prefix_warning: "[Warning]",
    banner_prefix_danger: "[Error]",
    banner_prefix_info: "[Info]",
    banner_dismiss: "Dismiss",

    dialog_filter_name: "Gamma Keeper Profile (*.json)",
    dialog_save_title: "Save Gamma Profile",
    dialog_open_title: "Load Gamma Profile",

    banner_no_monitors_startup: "No active displays detected. Check monitor connections and click Refresh Monitors.",
    banner_no_monitors_refresh: "No active monitors connected.",
    banner_none_selected: "No monitors selected to apply.",

    left_section_title: "Connected Monitors",
    note_label: "Profile Note (Optional)",
    note_hint: "e.g., Calibration before Nvidia driver reinstall",
    empty_live_title: "No active monitors detected.",
    empty_live_desc: "Check your display connections and click 'Refresh Monitors' in the top bar.",
    badge_primary: "Primary",
    badge_hdr_on: "HDR On",
    unknown_resolution: "Resolution unknown",
    badge_identity_ramp: "Default (1.0 Linear)",
    hdr_read_warning: "GDI gamma changes may be restricted while HDR is active.",
    btn_reset_default: "Reset to Default (1.0)",
    label_edid_serial: "EDID Serial",
    label_connector_port: "Connector",
    label_edid_hash: "EDID Hash",
    label_pnp_id: "PnP ID",
    label_hardware_path: "Device Path",

    right_section_title: "Load Profile & Per-Monitor Apply",
    fallback_profile_name: "Profile File",
    saved_monitors_prefix: "Saved Monitors:",
    empty_mapping_live_monitors: "No connected monitors available to map.",
    badge_manual_match: "Manual",
    badge_match_edid_serial: "EDID Serial Match",
    badge_match_hardware_id: "Hardware ID Match",
    badge_match_edid_fingerprint: "EDID Fingerprint Match",
    badge_match_connector_port: "GPU Port Match",
    badge_match_friendly_name: "Model Name Match",
    badge_match_display_slot: "Display Slot",
    badge_match_unmatched: "Unmatched",
    target_profile_label: "Target Profile:",
    skip_option: "Do not apply (Skip)",
    no_current_gamma: "Current: No gamma data",
    curve_legend_comparison: "Solid: Target profile · Dashed: Current",
    target_skipped: "Target: Skipped",
    hdr_apply_warning: "Apply may be rejected while HDR is enabled.",
    btn_apply_this_monitor: "Apply to This Monitor",
    btn_apply_selected: "Apply Gamma to Selected",
    err_no_profile_selected: "No saved profile selected to apply.",
    err_invalid_profile_index: "Selected profile index is out of range.",
    err_invalid_saved_index_short: "Invalid saved monitor index",

    empty_restore_title: "Load a saved gamma profile to restore",
    empty_restore_subtitle: "Instantly restore your saved 256-entry RGB gamma LUT after driver reinstalls, Windows updates, or monitor layout changes.",
    empty_step1_title: "1. Calibrate & Back Up",
    empty_step1_desc: "Calibrate with Windows Display Color Calibration (dccw.exe) or another tool, then click 'Save Current...' above to back up all monitors into one file.",
    empty_step2_title: "2. Open Profile File",
    empty_step2_desc: "After reinstalling drivers, click 'Load Profile...' to open your backup; connected monitors are auto-matched by EDID serial, hardware ID, EDID fingerprint, GPU port, model name, and display slot.",
    empty_step3_title: "3. Select & Apply Per Monitor",
    empty_step3_desc: "Even if monitors were added or replaced, pick any saved profile from the dropdown to apply individually or in batch.",
    btn_open_profile_file: "Open Profile File...",

    curve_no_lut: "No LUT",
    curve_tooltip_comparison: "Solid: Target profile gamma / Dashed: Current monitor gamma / Diagonal: Default (1.0)",
    curve_tooltip_single: "RGB 256-step LUT gamma curve (Diagonal: Default 1.0 linear)",

    badge_persistent_icc: "Persistent ICC Active",
    status_persisted_icc_short: "Applied & persisted to Windows ICC",
    badge_wcs_calibration: "Windows Calibration Active",
    btn_clear_wcs_calibration: "Clear Windows Calib.",
    btn_clear_wcs_calibration_full: "Clear Windows Calibration",
    wcs_calibration_conflict_banner: "Windows Display Calibration (DCCW) is active and may overwrite gamma on reboot or unlock. Click 'Clear Windows Calib.' or apply a profile with Gamma Keeper.",
    wcs_cal_mgmt_disabled_banner: "Windows Display Calibration management is turned off on this PC. Enable it so Windows automatically restores your ICC vcgt gamma after reboots and unlocks.",
    btn_enable_wcs_cal_mgmt: "Enable Calibration Management (Admin)",
    wcs_cal_mgmt_enabled_banner: "Enabled Windows Display Calibration management. Applied gamma profiles will now persist natively across reboots.",

    unknown_display: "Unknown Display",
    no_saveable_monitors: "No readable monitor gamma ramps available to save. Check monitor connections or HDR settings.",
    empty_profile_monitors: "Profile contains no saved monitors.",
};

/// Returns the static localized text catalog for `lang`.
pub const fn text(lang: Language) -> &'static Text {
    match lang {
        Language::Ko => &KO_TEXT,
        Language::En => &EN_TEXT,
    }
}

impl Language {
    /// Returns the static localized text catalog for this language.
    pub const fn text(self) -> &'static Text {
        text(self)
    }
}

impl Text {
    pub fn match_kind_badge(&self, kind: MatchKind) -> &'static str {
        match kind {
            MatchKind::EdidSerial => self.badge_match_edid_serial,
            MatchKind::HardwareId => self.badge_match_hardware_id,
            MatchKind::EdidFingerprint => self.badge_match_edid_fingerprint,
            MatchKind::ConnectorPort => self.badge_match_connector_port,
            MatchKind::FriendlyName => self.badge_match_friendly_name,
            MatchKind::DisplaySlot => self.badge_match_display_slot,
            MatchKind::Unmatched => self.badge_match_unmatched,
        }
    }

    pub fn edid_serial_short(&self, serial: &str) -> String {
        format!("SN: {serial}")
    }

    pub fn hardware_tooltip(
        &self,
        pnp_id: &str,
        edid_serial: Option<&str>,
        edid_hash: Option<&str>,
        connector_label: &str,
        device_path: &str,
    ) -> String {
        let mut lines = Vec::new();
        if !pnp_id.trim().is_empty() {
            lines.push(format!("{}: {}", self.label_pnp_id, pnp_id.trim()));
        }
        if let Some(sn) = edid_serial.map(str::trim).filter(|s| !s.is_empty()) {
            lines.push(format!("{}: {sn}", self.label_edid_serial));
        }
        if !connector_label.trim().is_empty() {
            lines.push(format!("{}: {}", self.label_connector_port, connector_label.trim()));
        }
        if let Some(hash) = edid_hash.map(str::trim).filter(|s| !s.is_empty()) {
            let short_hash: String = hash.chars().take(16).collect();
            lines.push(format!("{}: {short_hash}…", self.label_edid_hash));
        }
        if !device_path.trim().is_empty() {
            lines.push(format!("{}: {}", self.label_hardware_path, device_path.trim()));
        }
        lines.join("\n")
    }

    pub fn monitors_connected_badge(&self, count: usize) -> String {
        match self.lang {
            Language::Ko => format!("{count}대 연결됨"),
            Language::En => format!("{count} connected"),
        }
    }

    pub fn monitors_refreshed_banner(&self, count: usize) -> String {
        match self.lang {
            Language::Ko => format!("모니터 목록을 새로고침했습니다. (총 {count}대 연결됨)"),
            Language::En => format!("Monitor list refreshed ({count} connected)."),
        }
    }

    pub fn calibrated_badge(&self, deviation: u16) -> String {
        match self.lang {
            Language::Ko => format!("보정 적용됨 (편차 {deviation})"),
            Language::En => format!("Calibrated (Δ {deviation})"),
        }
    }

    pub fn read_lut_error(&self, err: &str) -> String {
        match self.lang {
            Language::Ko => format!("감마 LUT 읽기 실패: {err}"),
            Language::En => format!("Failed to read gamma LUT: {err}"),
        }
    }

    pub fn cannot_build_profile(&self, err: &str) -> String {
        match self.lang {
            Language::Ko => format!("프로필을 생성할 수 없습니다: {err}"),
            Language::En => format!("Could not build profile: {err}"),
        }
    }

    pub fn profile_saved(&self, count: usize, path: &Path) -> String {
        match self.lang {
            Language::Ko => format!(
                "모니터 {count}대의 감마 보정값을 저장했습니다: {}",
                path.display()
            ),
            Language::En => format!(
                "Saved gamma calibration for {count} monitor(s): {}",
                path.display()
            ),
        }
    }

    pub fn save_file_failed(&self, err: &str) -> String {
        match self.lang {
            Language::Ko => format!("파일 저장에 실패했습니다: {err}"),
            Language::En => format!("Failed to save profile file: {err}"),
        }
    }

    pub fn profile_loaded(
        &self,
        saved_count: usize,
        matched_count: usize,
        live_count: usize,
    ) -> String {
        match self.lang {
            Language::Ko => format!(
                "프로필을 불러왔습니다 (저장된 모니터 {saved_count}대, 자동 매칭 {matched_count}/{live_count}대)."
            ),
            Language::En => format!(
                "Profile loaded ({saved_count} saved monitor(s), auto-matched {matched_count}/{live_count})."
            ),
        }
    }

    pub fn load_file_failed(&self, err: &str) -> String {
        match self.lang {
            Language::Ko => format!("프로필을 불러오지 못했습니다: {err}"),
            Language::En => format!("Failed to load profile: {err}"),
        }
    }

    pub fn reset_monitor_ok(&self, display_name: &str) -> String {
        match self.lang {
            Language::Ko => format!("{display_name} 감마를 기본값(1.0)으로 복원했습니다."),
            Language::En => format!("Reset {display_name} gamma to default (1.0)."),
        }
    }

    pub fn reset_monitor_err(&self, display_name: &str, err: &str) -> String {
        match self.lang {
            Language::Ko => format!("{display_name} 기본값 복원 실패: {err}"),
            Language::En => format!("Failed to reset {display_name} to default: {err}"),
        }
    }

    pub fn saved_monitors_badge(&self, count: usize) -> String {
        match self.lang {
            Language::Ko => format!("저장 모니터 {count}개"),
            Language::En => format!("{count} saved"),
        }
    }

    pub fn created_at_label(&self, created_at: &str) -> String {
        match self.lang {
            Language::Ko => format!("·  생성 시각: {created_at}"),
            Language::En => format!("·  Created: {created_at}"),
        }
    }

    pub fn profile_note_label(&self, note: &str) -> String {
        match self.lang {
            Language::Ko => format!("메모: {note}"),
            Language::En => format!("Note: {note}"),
        }
    }

    pub fn current_gamma_label(&self, rgb: &str) -> String {
        match self.lang {
            Language::Ko => format!("현재: {rgb}"),
            Language::En => format!("Current: {rgb}"),
        }
    }

    pub fn target_gamma_label(&self, rgb: &str) -> String {
        match self.lang {
            Language::Ko => format!("적용: {rgb}"),
            Language::En => format!("Target: {rgb}"),
        }
    }

    pub fn row_applied_status(&self, saved_idx: usize, saved_label: &str) -> String {
        match self.lang {
            Language::Ko => format!("적용 완료: [{saved_idx}] {saved_label}"),
            Language::En => format!("Applied: [{saved_idx}] {saved_label}"),
        }
    }

    pub fn apply_single_ok(
        &self,
        live_label: &str,
        saved_idx: usize,
        saved_label: &str,
    ) -> String {
        match self.lang {
            Language::Ko => {
                format!("{live_label}에 [{saved_idx}] {saved_label} 감마를 적용했습니다.")
            }
            Language::En => format!("Applied [{saved_idx}] {saved_label} gamma to {live_label}."),
        }
    }

    pub fn apply_single_err(&self, live_label: &str, err: &str) -> String {
        match self.lang {
            Language::Ko => format!("{live_label} 적용 실패: {err}"),
            Language::En => format!("Failed to apply to {live_label}: {err}"),
        }
    }

    pub fn batch_apply_all_ok(&self, ok_count: usize) -> String {
        match self.lang {
            Language::Ko => {
                format!("선택한 모니터 {ok_count}대에 감마 보정값을 모두 적용했습니다.")
            }
            Language::En => {
                format!("Applied gamma calibration to all {ok_count} selected monitor(s).")
            }
        }
    }

    pub fn batch_apply_partial(&self, ok_count: usize, fail_count: usize) -> String {
        match self.lang {
            Language::Ko => format!(
                "{ok_count}대 적용 완료, {fail_count}대 적용 실패. 각 모니터 카드의 오류 메시지를 확인하세요."
            ),
            Language::En => {
                format!("{ok_count} applied, {fail_count} failed. Check each monitor card for details.")
            }
        }
    }

    pub fn batch_apply_all_fail(&self, fail_count: usize) -> String {
        match self.lang {
            Language::Ko => format!("선택한 모니터 {fail_count}대에 감마를 적용하지 못했습니다."),
            Language::En => {
                format!("Failed to apply gamma to {fail_count} selected monitor(s).")
            }
        }
    }

    pub fn footer_selected_count(&self, selected: usize, total: usize) -> String {
        match self.lang {
            Language::Ko => format!("{total}개 중 {selected}개 모니터 적용 선택됨"),
            Language::En => format!("{selected} of {total} monitor(s) selected"),
        }
    }

    // --- Backend diagnostics ---

    pub fn ramp_len_error(&self, r: usize, g: usize, b: usize) -> String {
        match self.lang {
            Language::Ko => format!(
                "감마 램프는 R/G/B 각각 256개 항목이어야 합니다 (현재: R={r}, G={g}, B={b})."
            ),
            Language::En => format!(
                "Gamma ramp must have 256 entries per R/G/B channel (got: R={r}, G={g}, B={b})."
            ),
        }
    }

    pub fn dc_open_error(&self, gdi: &str) -> String {
        match self.lang {
            Language::Ko => format!("디스플레이 장치 컨텍스트를 열 수 없습니다 ({gdi})."),
            Language::En => format!("Failed to open display device context ({gdi})."),
        }
    }

    pub fn read_ramp_error(&self, gdi: &str) -> String {
        match self.lang {
            Language::Ko => format!(
                "모니터({gdi})의 현재 감마 램프를 읽을 수 없습니다. HDR이 활성화되어 있거나 드라이버가 GDI 감마 LUT를 지원하지 않을 수 있습니다."
            ),
            Language::En => format!(
                "Cannot read current gamma ramp for monitor ({gdi}). HDR may be enabled or the driver may not support GDI gamma LUTs."
            ),
        }
    }

    pub fn set_ramp_failed(&self, gdi: &str) -> String {
        match self.lang {
            Language::Ko => format!(
                "모니터({gdi})에 감마 램프를 적용하지 못했습니다. Windows HDR이 켜져 있거나, 야간 모드/그래픽 드라이버 또는 Windows 안전 제한(비단조/극단적 커브)으로 거부되었을 수 있습니다."
            ),
            Language::En => format!(
                "Failed to apply gamma ramp to monitor ({gdi}). Windows HDR or Night Light may be active, or the driver/OS safety check rejected a non-monotonic or extreme curve."
            ),
        }
    }

    pub fn apply_readback_failed(&self, gdi: &str) -> String {
        match self.lang {
            Language::Ko => format!(
                "감마 램프를 전송했으나 모니터({gdi})에서 적용 결과를 다시 읽는 데 실패했습니다."
            ),
            Language::En => format!(
                "Sent gamma ramp, but failed to read back the applied result from monitor ({gdi})."
            ),
        }
    }

    pub fn apply_ignored(&self, gdi: &str) -> String {
        match self.lang {
            Language::Ko => format!(
                "모니터({gdi})에서 감마 적용이 무시되었습니다. Windows HDR이 켜져 있거나 드라이버/색상 관리 설정이 LUT 변경을 차단하고 있을 수 있습니다."
            ),
            Language::En => format!(
                "Gamma apply was ignored on monitor ({gdi}). Windows HDR or driver/color management settings may be blocking LUT updates."
            ),
        }
    }

    pub fn apply_unchanged(&self, gdi: &str) -> String {
        match self.lang {
            Language::Ko => format!(
                "모니터({gdi})의 감마 램프가 변경되지 않았습니다. OS 또는 그래픽 드라이버가 변경을 조용히 차단했습니다."
            ),
            Language::En => format!(
                "Gamma ramp on monitor ({gdi}) did not change; the OS or graphics driver silently blocked the update."
            ),
        }
    }

    pub fn create_profile_dir_error(&self, dir: &Path, err: &dyn Display) -> String {
        match self.lang {
            Language::Ko => format!("프로필 폴더를 생성할 수 없습니다 ({}): {err}", dir.display()),
            Language::En => format!("Cannot create profile directory ({}): {err}", dir.display()),
        }
    }

    pub fn serialize_profile_error(&self, err: &dyn Display) -> String {
        match self.lang {
            Language::Ko => format!("프로필 JSON 직렬화에 실패했습니다: {err}"),
            Language::En => format!("Failed to serialize profile JSON: {err}"),
        }
    }

    pub fn write_profile_error(&self, path: &Path, err: &dyn Display) -> String {
        match self.lang {
            Language::Ko => format!("프로필 파일을 저장할 수 없습니다 ({}): {err}", path.display()),
            Language::En => format!("Failed to save profile file ({}): {err}", path.display()),
        }
    }

    pub fn read_profile_error(&self, path: &Path, err: &dyn Display) -> String {
        match self.lang {
            Language::Ko => format!("프로필 파일을 읽을 수 없습니다 ({}): {err}", path.display()),
            Language::En => format!("Failed to read profile file ({}): {err}", path.display()),
        }
    }

    pub fn parse_profile_error(&self, err: &dyn Display) -> String {
        match self.lang {
            Language::Ko => format!("올바른 Gamma Keeper 프로필 JSON 형식이 아닙니다: {err}"),
            Language::En => format!("Invalid Gamma Keeper profile JSON format: {err}"),
        }
    }

    pub fn unsupported_profile_version(&self, ver: u32, supported: u32) -> String {
        match self.lang {
            Language::Ko => format!(
                "지원하지 않는 프로필 형식 버전입니다 (버전: {ver}, 지원 버전: {supported})."
            ),
            Language::En => format!(
                "Unsupported profile format version (version: {ver}, supported: {supported})."
            ),
        }
    }

    pub fn corrupted_monitor_ramp(&self, one_based_idx: usize, label: &str, err: &str) -> String {
        match self.lang {
            Language::Ko => format!(
                "프로필의 {one_based_idx}번째 모니터({label}) 감마 데이터가 손상되었습니다: {err}"
            ),
            Language::En => format!(
                "Gamma data for monitor #{one_based_idx} ({label}) in the profile is invalid: {err}"
            ),
        }
    }

    pub fn persistent_icc_tooltip(&self, profile_name: &str) -> String {
        match self.lang {
            Language::Ko => format!(
                "활성 Gamma Keeper ICC 프로필: {profile_name}\nWindows 색상 관리(WCS)에 등록되어 시작 프로그램 없이도 재부팅·잠금 해제 후 감마가 자동 유지됩니다."
            ),
            Language::En => format!(
                "Active Gamma Keeper ICC profile: {profile_name}\nRegistered in Windows Color System (WCS) so your calibration persists across reboots and unlocks with no startup app."
            ),
        }
    }

    pub fn apply_persisted_icc_ok(
        &self,
        live_label: &str,
        saved_idx: usize,
        saved_label: &str,
        profile_name: &str,
    ) -> String {
        match self.lang {
            Language::Ko => format!(
                "{live_label}에 [{saved_idx}] {saved_label} 감마를 적용하고 영구 ICC 프로필({profile_name})로 저장했습니다."
            ),
            Language::En => format!(
                "Applied [{saved_idx}] {saved_label} gamma to {live_label} & persisted to Windows ICC ({profile_name})."
            ),
        }
    }

    pub fn batch_apply_persisted_ok(&self, ok_count: usize) -> String {
        match self.lang {
            Language::Ko => format!(
                "선택한 모니터 {ok_count}대에 감마를 적용하고 Windows 영구 ICC 프로필로 저장했습니다."
            ),
            Language::En => format!(
                "Applied & persisted Windows ICC gamma profiles for all {ok_count} selected monitor(s)."
            ),
        }
    }

    pub fn reset_persisted_ok(&self, display_name: &str) -> String {
        match self.lang {
            Language::Ko => format!(
                "{display_name} 감마를 기본값(1.0)으로 복원하고 Windows 기본 sRGB 프로필로 전환했습니다."
            ),
            Language::En => format!(
                "Reset {display_name} gamma to default (1.0) and switched Windows profile to sRGB."
            ),
        }
    }

    pub fn wcs_calibration_tooltip(&self, profile_name: &str) -> String {
        match self.lang {
            Language::Ko => format!(
                "활성 Windows ICC 프로필: {profile_name}\nWindows Calibration Loader가 재부팅·잠금 해제 시 이 프로필의 감마를 다시 적용해 설정을 되돌릴 수 있습니다."
            ),
            Language::En => format!(
                "Active Windows ICC profile: {profile_name}\nWindows Calibration Loader may reapply this profile on reboot or unlock and overwrite your gamma."
            ),
        }
    }

    pub fn wcs_clear_ok(&self, display_label: &str, profile_name: &str) -> String {
        match self.lang {
            Language::Ko => format!(
                "{display_label}의 사용자별 Windows 색 교정({profile_name})을 해제했습니다."
            ),
            Language::En => format!(
                "Cleared per-user Windows calibration ({profile_name}) for {display_label}."
            ),
        }
    }

    pub fn wcs_clear_err(&self, display_label: &str, err: &str) -> String {
        match self.lang {
            Language::Ko => format!("{display_label} Windows 색 교정 해제 실패: {err}"),
            Language::En => format!("Failed to clear Windows calibration for {display_label}: {err}"),
        }
    }

    pub fn wcs_device_not_found(&self, gdi: &str) -> String {
        match self.lang {
            Language::Ko => format!("모니터({gdi})의 Windows 색상 관리 장치 ID를 찾을 수 없습니다."),
            Language::En => format!("Could not resolve Windows WCS device ID for monitor ({gdi})."),
        }
    }

    pub fn wcs_set_per_user_failed(&self, gdi: &str, err_code: u32) -> String {
        match self.lang {
            Language::Ko => format!(
                "모니터({gdi})에 사용자별 색상 프로필 사용을 설정하지 못했습니다 (Win32 오류 {err_code})."
            ),
            Language::En => format!(
                "Failed to enable per-user color profiles for monitor ({gdi}) (Win32 error {err_code})."
            ),
        }
    }

    pub fn wcs_clear_profile_failed(&self, gdi: &str, err_code: u32) -> String {
        match self.lang {
            Language::Ko => format!(
                "모니터({gdi})의 사용자별 기본 ICC 프로필을 기본 sRGB로 전환하지 못했습니다 (Win32 오류 {err_code})."
            ),
            Language::En => format!(
                "Failed to switch per-user default ICC profile to sRGB for monitor ({gdi}) (Win32 error {err_code})."
            ),
        }
    }

    pub fn wcs_icc_write_failed(&self, gdi: &str, err: &str) -> String {
        match self.lang {
            Language::Ko => format!(
                "모니터({gdi}) 화면 감마는 적용되었으나 임시 ICC 프로필 파일 생성에 실패했습니다: {err}"
            ),
            Language::En => format!(
                "Display gamma applied to ({gdi}), but failed to write temporary ICC profile: {err}"
            ),
        }
    }

    pub fn wcs_icc_install_failed(&self, gdi: &str, err_code: u32) -> String {
        match self.lang {
            Language::Ko => format!(
                "모니터({gdi}) 화면 감마는 적용되었으나 Windows ICC 프로필 설치에 실패했습니다 (Win32 오류 {err_code})."
            ),
            Language::En => format!(
                "Display gamma applied to ({gdi}), but InstallColorProfileW failed (Win32 error {err_code})."
            ),
        }
    }

    pub fn wcs_icc_associate_failed(&self, gdi: &str, err_code: u32) -> String {
        match self.lang {
            Language::Ko => format!(
                "모니터({gdi}) 화면 감마는 적용되었으나 ICC 프로필 장치 연결에 실패했습니다 (Win32 오류 {err_code})."
            ),
            Language::En => format!(
                "Display gamma applied to ({gdi}), but WcsAssociateColorProfileWithDevice failed (Win32 error {err_code})."
            ),
        }
    }

    pub fn wcs_icc_set_default_failed(&self, gdi: &str, err_code: u32) -> String {
        match self.lang {
            Language::Ko => format!(
                "모니터({gdi}) 화면 감마는 적용되었으나 기본 ICC 프로필 설정에 실패했습니다 (Win32 오류 {err_code})."
            ),
            Language::En => format!(
                "Display gamma applied to ({gdi}), but WcsSetDefaultColorProfile failed (Win32 error {err_code})."
            ),
        }
    }

    pub fn wcs_enable_cal_mgmt_access_denied(&self) -> String {
        match self.lang {
            Language::Ko => {
                "Windows 색 교정 관리를 켜려면 관리자 권한(UAC)이 필요합니다.".to_string()
            }
            Language::En => {
                "Administrator privileges (UAC) are required to enable Windows Calibration management."
                    .to_string()
            }
        }
    }

    pub fn wcs_enable_cal_mgmt_failed(&self, err: &str) -> String {
        match self.lang {
            Language::Ko => format!("Windows 색 교정 관리를 켜지 못했습니다: {err}"),
            Language::En => format!("Failed to enable Windows Calibration management: {err}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_catalog_returns_distinct_ko_and_en_strings() {
        let ko = text(Language::Ko);
        let en = text(Language::En);

        assert_eq!(ko.lang, Language::Ko);
        assert_eq!(en.lang, Language::En);
        assert_ne!(ko.window_title, en.window_title);
        assert_ne!(ko.btn_load_profile, en.btn_load_profile);
        assert_ne!(ko.btn_save_current, en.btn_save_current);
        assert_ne!(ko.btn_refresh_monitors, en.btn_refresh_monitors);
        assert_ne!(ko.empty_restore_title, en.empty_restore_title);
        assert_ne!(ko.curve_no_lut, en.curve_no_lut);
        assert_ne!(ko.unknown_display, en.unknown_display);
        assert_ne!(ko.badge_persistent_icc, en.badge_persistent_icc);
        assert_ne!(ko.status_persisted_icc_short, en.status_persisted_icc_short);
        assert_ne!(ko.badge_wcs_calibration, en.badge_wcs_calibration);
        assert_ne!(ko.btn_clear_wcs_calibration, en.btn_clear_wcs_calibration);
        assert_ne!(ko.btn_enable_wcs_cal_mgmt, en.btn_enable_wcs_cal_mgmt);
    }

    #[test]
    fn formatted_messages_render_non_empty_in_both_languages() {
        for lang in Language::ALL {
            let t = lang.text();
            assert!(!t.monitors_connected_badge(2).is_empty());
            assert!(!t.monitors_refreshed_banner(2).is_empty());
            assert!(!t.calibrated_badge(123).is_empty());
            assert!(!t.profile_saved(1, Path::new("test.json")).is_empty());
            assert!(!t.profile_loaded(2, 1, 2).is_empty());
            assert!(!t.footer_selected_count(1, 3).is_empty());
            assert!(!t.ramp_len_error(256, 255, 256).is_empty());
            assert!(!t.dc_open_error(r"\\.\DISPLAY1").is_empty());
            assert!(!t.unsupported_profile_version(99, 1).is_empty());
            assert!(!t.match_kind_badge(MatchKind::EdidSerial).is_empty());
            assert!(!t.match_kind_badge(MatchKind::HardwareId).is_empty());
            assert!(!t.match_kind_badge(MatchKind::EdidFingerprint).is_empty());
            assert!(!t.match_kind_badge(MatchKind::ConnectorPort).is_empty());
            assert!(!t.match_kind_badge(MatchKind::FriendlyName).is_empty());
            assert!(!t.match_kind_badge(MatchKind::DisplaySlot).is_empty());
            assert!(!t.match_kind_badge(MatchKind::Unmatched).is_empty());
            assert!(!t.edid_serial_short("20490B002169").is_empty());
            assert!(!t
                .hardware_tooltip(
                    "GBT270E",
                    Some("20490B002169"),
                    Some("d7fd492ed9a65fc8bd721b0881bc89fd"),
                    "DisplayPort #0",
                    r"\\?\DISPLAY#GBT270E#1"
                )
                .is_empty());
            assert!(!t.persistent_icc_tooltip("GammaKeeper_GBT270E_a1b2c3d4.icc").is_empty());
            assert!(!t
                .apply_persisted_icc_ok("AORUS", 0, "AORUS", "GammaKeeper_GBT270E_a1b2c3d4.icc")
                .is_empty());
            assert!(!t.batch_apply_persisted_ok(2).is_empty());
            assert!(!t.reset_persisted_ok("AORUS").is_empty());
            assert!(!t.wcs_calibration_tooltip("CalibratedDisplayProfile-4.icc").is_empty());
            assert!(!t.wcs_clear_ok("AORUS", "CalibratedDisplayProfile-4.icc").is_empty());
            assert!(!t.wcs_clear_err("AORUS", "err").is_empty());
            assert!(!t.wcs_device_not_found(r"\\.\DISPLAY1").is_empty());
            assert!(!t.wcs_set_per_user_failed(r"\\.\DISPLAY1", 5).is_empty());
            assert!(!t.wcs_clear_profile_failed(r"\\.\DISPLAY1", 5).is_empty());
            assert!(!t.wcs_icc_write_failed(r"\\.\DISPLAY1", "io").is_empty());
            assert!(!t.wcs_icc_install_failed(r"\\.\DISPLAY1", 5).is_empty());
            assert!(!t.wcs_icc_associate_failed(r"\\.\DISPLAY1", 5).is_empty());
            assert!(!t.wcs_icc_set_default_failed(r"\\.\DISPLAY1", 5).is_empty());
            assert!(!t.wcs_enable_cal_mgmt_access_denied().is_empty());
            assert!(!t.wcs_enable_cal_mgmt_failed("denied").is_empty());
        }
    }
}
