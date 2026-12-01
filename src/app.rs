use std::path::PathBuf;

use chrono::Local;
use egui::{Align, CentralPanel, ComboBox, Context, Frame, Layout, Margin, Panel, RichText, ScrollArea, Stroke, Ui};
use gamma_keeper::i18n::{self, Text};
use gamma_keeper::profile_io;
use gamma_keeper::settings::{self, AppSettings, Language};
use gamma_keeper::types::{GammaProfile, GammaRamp, LiveMonitor, MonitorApplyMapping, SavedMonitor};
use gamma_keeper::win32_gamma;

use crate::theme::{apply_theme, configure_fonts, FluentTheme, ThemeMode};
use crate::ui_widgets::{
    accent_button, action_status_banner, draw_gamma_curve, fluent_card, language_switcher,
    match_kind_tone, secondary_button, status_badge, status_badge_response, status_banner,
    subtle_panel, BadgeTone, BannerMessage,
};

pub struct GammaKeeperApp {
    theme: FluentTheme,
    settings: AppSettings,
    language: Language,
    wcs_cal_mgmt_enabled: bool,
    wcs_cal_mgmt_warning_dismissed: bool,
    wcs_warning_dismissed: bool,
    live_monitors: Vec<LiveMonitor>,
    profile_note_input: String,
    loaded_profile: Option<GammaProfile>,
    loaded_profile_path: Option<PathBuf>,
    mappings: Vec<MonitorApplyMapping>,
    manual_selected: Vec<bool>,
    banner: Option<BannerMessage>,
}

impl GammaKeeperApp {
    pub fn new(cc: &eframe::CreationContext<'_>, initial_settings: AppSettings) -> Self {
        configure_fonts(&cc.egui_ctx);
        let initial_mode = match initial_settings.dark_mode {
            Some(true) => ThemeMode::Dark,
            Some(false) | None => ThemeMode::Light,
        };
        let theme = FluentTheme::from_mode(initial_mode);
        apply_theme(&cc.egui_ctx, &theme);

        let language = settings::resolve_initial_language(&initial_settings);
        let t = i18n::text(language);
        let wcs_cal_mgmt_enabled = win32_gamma::is_wcs_calibration_management_enabled();
        let live_monitors = win32_gamma::enumerate_monitors_in(language);
        let banner = if live_monitors.is_empty() {
            Some(BannerMessage::warning(t.banner_no_monitors_startup))
        } else {
            None
        };

        Self {
            theme,
            settings: initial_settings,
            language,
            wcs_cal_mgmt_enabled,
            wcs_cal_mgmt_warning_dismissed: false,
            wcs_warning_dismissed: false,
            live_monitors,
            profile_note_input: String::new(),
            loaded_profile: None,
            loaded_profile_path: None,
            mappings: Vec::new(),
            manual_selected: Vec::new(),
            banner,
        }
    }

    fn text(&self) -> &'static Text {
        i18n::text(self.language)
    }

    fn toggle_theme(&mut self, ctx: &Context) {
        let next_mode = match self.theme.mode {
            ThemeMode::Light => ThemeMode::Dark,
            ThemeMode::Dark => ThemeMode::Light,
        };
        self.theme = FluentTheme::from_mode(next_mode);
        apply_theme(ctx, &self.theme);
        self.settings.dark_mode = Some(next_mode == ThemeMode::Dark);
        let _ = settings::save_settings(&self.settings);
    }

    fn set_language(&mut self, ctx: &Context, new_lang: Language) {
        if self.language == new_lang {
            return;
        }
        self.language = new_lang;
        self.settings.language = Some(new_lang);
        let _ = settings::save_settings(&self.settings);

        let t = self.text();
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(t.window_title.to_owned()));

        // Re-enumerate monitors so any driver/OS read_error strings update to the new language.
        self.wcs_cal_mgmt_enabled = win32_gamma::is_wcs_calibration_management_enabled();
        self.live_monitors = win32_gamma::enumerate_monitors_in(self.language);
        self.sync_mappings_with_live_monitors();
        for mapping in &mut self.mappings {
            mapping.last_status = None;
        }

        self.banner = if self.live_monitors.is_empty() {
            Some(BannerMessage::warning(t.banner_no_monitors_refresh))
        } else {
            None
        };
    }

    fn refresh_monitors(&mut self) {
        self.wcs_cal_mgmt_enabled = win32_gamma::is_wcs_calibration_management_enabled();
        self.live_monitors = win32_gamma::enumerate_monitors_in(self.language);
        self.sync_mappings_with_live_monitors();
        let t = self.text();

        if self.live_monitors.is_empty() {
            self.banner = Some(BannerMessage::warning(t.banner_no_monitors_refresh));
        } else {
            self.banner = Some(BannerMessage::info(
                t.monitors_refreshed_banner(self.live_monitors.len()),
            ));
        }
    }

    fn sync_mappings_with_live_monitors(&mut self) {
        let Some(profile) = &self.loaded_profile else {
            self.mappings.clear();
            self.manual_selected.clear();
            return;
        };

        let auto_matched = profile_io::auto_match_monitors(&self.live_monitors, &profile.monitors);
        let mut next_mappings = Vec::with_capacity(self.live_monitors.len());
        let mut next_manual = Vec::with_capacity(self.live_monitors.len());

        for (idx, live) in self.live_monitors.iter().enumerate() {
            if let Some(prev_pos) = self
                .mappings
                .iter()
                .position(|m| m.target_gdi_name.eq_ignore_ascii_case(&live.gdi_device_name))
            {
                let mut existing = self.mappings[prev_pos].clone();
                if existing
                    .selected_saved_index
                    .is_some_and(|s| s >= profile.monitors.len())
                {
                    existing.selected_saved_index = None;
                    existing.enabled = false;
                }
                next_mappings.push(existing);
                next_manual.push(*self.manual_selected.get(prev_pos).unwrap_or(&false));
            } else if let Some(auto) = auto_matched.get(idx) {
                next_mappings.push(auto.clone());
                next_manual.push(false);
            }
        }

        self.mappings = next_mappings;
        self.manual_selected = next_manual;
    }

    fn save_current_profile(&mut self) {
        self.live_monitors = win32_gamma::enumerate_monitors_in(self.language);
        self.sync_mappings_with_live_monitors();
        let t = self.text();

        let profile = match profile_io::build_profile_in(
            &self.live_monitors,
            self.profile_note_input.trim().to_owned(),
            self.language,
        ) {
            Ok(p) => p,
            Err(err) => {
                self.banner = Some(BannerMessage::error(t.cannot_build_profile(&err)));
                return;
            }
        };

        let default_filename = Local::now()
            .format("gamma-profile-%Y%m%d-%H%M%S.json")
            .to_string();

        let mut dialog = rfd::FileDialog::new()
            .set_title(t.dialog_save_title)
            .add_filter(t.dialog_filter_name, &["json"])
            .set_file_name(&default_filename);

        if let Some(dir) = profile_io::default_profiles_dir() {
            let _ = std::fs::create_dir_all(&dir);
            dialog = dialog.set_directory(dir);
        }

        let Some(path) = dialog.save_file() else {
            return;
        };

        match profile_io::save_profile_to_file_in(&path, &profile, self.language) {
            Ok(()) => {
                self.banner = Some(BannerMessage::success(
                    t.profile_saved(profile.monitors.len(), &path),
                ));
            }
            Err(err) => {
                self.banner = Some(BannerMessage::error(t.save_file_failed(&err)));
            }
        }
    }

    fn load_profile_dialog(&mut self) {
        let t = self.text();
        let mut dialog = rfd::FileDialog::new()
            .set_title(t.dialog_open_title)
            .add_filter(t.dialog_filter_name, &["json"]);

        if let Some(dir) = profile_io::default_profiles_dir() {
            if dir.exists() {
                dialog = dialog.set_directory(dir);
            }
        }

        let Some(path) = dialog.pick_file() else {
            return;
        };

        match profile_io::load_profile_from_file_in(&path, self.language) {
            Ok(profile) => {
                self.live_monitors = win32_gamma::enumerate_monitors_in(self.language);
                self.mappings =
                    profile_io::auto_match_monitors(&self.live_monitors, &profile.monitors);
                self.manual_selected = vec![false; self.mappings.len()];

                let matched_count = self
                    .mappings
                    .iter()
                    .filter(|m| m.selected_saved_index.is_some())
                    .count();

                self.banner = Some(BannerMessage::success(t.profile_loaded(
                    profile.monitors.len(),
                    matched_count,
                    self.live_monitors.len(),
                )));
                self.loaded_profile = Some(profile);
                self.loaded_profile_path = Some(path);
            }
            Err(err) => {
                self.banner = Some(BannerMessage::error(t.load_file_failed(&err)));
            }
        }
    }

    fn enable_wcs_calibration_management(&mut self) {
        let t = self.text();
        match win32_gamma::enable_wcs_calibration_management_with_uac_in(self.language) {
            Ok(()) => {
                self.wcs_cal_mgmt_enabled = win32_gamma::is_wcs_calibration_management_enabled();
                self.live_monitors = win32_gamma::enumerate_monitors_in(self.language);
                self.sync_mappings_with_live_monitors();
                self.banner = Some(BannerMessage::success(t.wcs_cal_mgmt_enabled_banner));
            }
            Err(err) => {
                self.wcs_cal_mgmt_enabled = win32_gamma::is_wcs_calibration_management_enabled();
                self.banner = Some(BannerMessage::error(err));
            }
        }
    }

    fn clear_monitor_wcs_calibration(&mut self, gdi_device_name: &str, display_name: &str) {
        let t = self.text();
        match win32_gamma::clear_monitor_wcs_calibration_in(gdi_device_name, self.language) {
            Ok(msg) => {
                self.live_monitors = win32_gamma::enumerate_monitors_in(self.language);
                self.sync_mappings_with_live_monitors();
                self.banner = Some(BannerMessage::success(msg));
            }
            Err(err) => {
                self.banner = Some(BannerMessage::error(t.wcs_clear_err(display_name, &err)));
            }
        }
    }

    fn reset_single_monitor(&mut self, monitor: &LiveMonitor) {
        let t = self.text();
        let display_name = monitor.display_label_in(self.language);
        let result = win32_gamma::reset_and_persist_monitor_gamma_in(monitor, self.language);
        self.live_monitors = win32_gamma::enumerate_monitors_in(self.language);
        self.sync_mappings_with_live_monitors();

        match result {
            Ok(()) => {
                self.banner = Some(BannerMessage::success(t.reset_persisted_ok(&display_name)));
            }
            Err(err) => {
                self.banner = Some(BannerMessage::error(
                    t.reset_monitor_err(&display_name, &err),
                ));
            }
        }
    }

    fn apply_single_mapping(&mut self, live_idx: usize) {
        let t = self.text();
        let Some(profile) = &self.loaded_profile else {
            return;
        };
        let Some(live) = self.live_monitors.get(live_idx).cloned() else {
            return;
        };
        let Some(mapping) = self.mappings.get_mut(live_idx) else {
            return;
        };
        let Some(saved_idx) = mapping.selected_saved_index else {
            mapping.last_status = Some(Err(t.err_no_profile_selected.to_owned()));
            return;
        };
        let Some(saved) = profile.monitors.get(saved_idx) else {
            mapping.last_status = Some(Err(t.err_invalid_profile_index.to_owned()));
            return;
        };

        let target_ramp = saved.ramp.clone();
        let is_identity = target_ramp.is_identity();
        let result =
            win32_gamma::apply_and_persist_monitor_gamma_in(&live, &target_ramp, self.language);
        let live_label = live.display_label_in(self.language);
        let saved_label = saved.display_label_in(self.language);

        let succeeded = match result {
            Ok(()) => {
                mapping.last_status = Some(Ok(if is_identity {
                    t.row_applied_status(saved_idx, &saved_label)
                } else {
                    t.status_persisted_icc_short.to_owned()
                }));
                true
            }
            Err(err) => {
                mapping.last_status = Some(Err(err.clone()));
                self.banner = Some(BannerMessage::error(t.apply_single_err(&live_label, &err)));
                false
            }
        };

        self.live_monitors = win32_gamma::enumerate_monitors_in(self.language);
        self.sync_mappings_with_live_monitors();

        if succeeded {
            let active_icc = self
                .live_monitors
                .iter()
                .find(|m| m.gdi_device_name.eq_ignore_ascii_case(&live.gdi_device_name))
                .filter(|m| m.is_persistent_gamma_keeper_icc())
                .and_then(|m| m.wcs_calibration_profile.as_deref());

            if let Some(profile_name) = active_icc {
                self.banner = Some(BannerMessage::success(t.apply_persisted_icc_ok(
                    &live_label,
                    saved_idx,
                    &saved_label,
                    profile_name,
                )));
            } else if is_identity {
                self.banner = Some(BannerMessage::success(t.reset_persisted_ok(&live_label)));
            } else {
                self.banner = Some(BannerMessage::success(t.apply_single_ok(
                    &live_label,
                    saved_idx,
                    &saved_label,
                )));
            }
        }
    }

    fn apply_selected_mappings(&mut self) {
        let Some(profile) = self.loaded_profile.clone() else {
            return;
        };
        let t = self.text();

        let mut ok_count = 0usize;
        let mut fail_count = 0usize;

        for (idx, mapping) in self.mappings.iter_mut().enumerate() {
            if !mapping.enabled {
                continue;
            }
            let Some(saved_idx) = mapping.selected_saved_index else {
                continue;
            };
            let Some(live) = self.live_monitors.get(idx) else {
                continue;
            };
            let Some(saved) = profile.monitors.get(saved_idx) else {
                mapping.last_status = Some(Err(t.err_invalid_saved_index_short.to_owned()));
                fail_count += 1;
                continue;
            };

            match win32_gamma::apply_and_persist_monitor_gamma_in(
                live,
                &saved.ramp,
                self.language,
            ) {
                Ok(()) => {
                    mapping.last_status = Some(Ok(if saved.ramp.is_identity() {
                        t.row_applied_status(saved_idx, &saved.display_label_in(self.language))
                    } else {
                        t.status_persisted_icc_short.to_owned()
                    }));
                    ok_count += 1;
                }
                Err(err) => {
                    mapping.last_status = Some(Err(err));
                    fail_count += 1;
                }
            }
        }

        self.live_monitors = win32_gamma::enumerate_monitors_in(self.language);
        self.sync_mappings_with_live_monitors();

        if ok_count > 0 && fail_count == 0 {
            self.banner = Some(BannerMessage::success(t.batch_apply_persisted_ok(ok_count)));
        } else if ok_count > 0 && fail_count > 0 {
            self.banner = Some(BannerMessage::warning(
                t.batch_apply_partial(ok_count, fail_count),
            ));
        } else if fail_count > 0 {
            self.banner = Some(BannerMessage::error(t.batch_apply_all_fail(fail_count)));
        } else {
            self.banner = Some(BannerMessage::info(t.banner_none_selected));
        }
    }

    fn render_header(&mut self, ui: &mut Ui) {
        let t = self.text();
        let can_save = !self.live_monitors.is_empty();
        let theme_label = match self.theme.mode {
            ThemeMode::Light => t.theme_to_dark,
            ThemeMode::Dark => t.theme_to_light,
        };

        let mut next_lang: Option<Language> = None;
        let mut toggle_theme = false;
        let mut load_clicked = false;
        let mut save_clicked = false;
        let mut refresh_clicked = false;

        Panel::top("header_bar")
            .frame(
                Frame::new()
                    .fill(self.theme.card)
                    .stroke(Stroke::new(1.0, self.theme.stroke))
                    .inner_margin(Margin::symmetric(20, 12)),
            )
            .show(ui, |ui| {
                let single_row = ui.available_width() >= 960.0;
                if single_row {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(t.app_title)
                                    .size(20.0)
                                    .strong()
                                    .color(self.theme.text_primary),
                            );
                            ui.label(
                                RichText::new(t.header_subtitle)
                                    .size(12.5)
                                    .color(self.theme.text_secondary),
                            );
                        });

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if let Some(lang) =
                                language_switcher(ui, self.language, t, &self.theme)
                            {
                                next_lang = Some(lang);
                            }
                            if secondary_button(ui, theme_label, true, &self.theme).clicked() {
                                toggle_theme = true;
                            }
                            if secondary_button(ui, t.btn_load_profile, true, &self.theme)
                                .clicked()
                            {
                                load_clicked = true;
                            }
                            if accent_button(ui, t.btn_save_current, can_save, &self.theme)
                                .clicked()
                            {
                                save_clicked = true;
                            }
                            if secondary_button(ui, t.btn_refresh_monitors, true, &self.theme)
                                .clicked()
                            {
                                refresh_clicked = true;
                            }
                        });
                    });
                } else {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(t.app_title)
                                    .size(20.0)
                                    .strong()
                                    .color(self.theme.text_primary),
                            );
                            ui.label(
                                RichText::new(t.header_subtitle)
                                    .size(12.5)
                                    .color(self.theme.text_secondary),
                            );
                        });

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if let Some(lang) =
                                language_switcher(ui, self.language, t, &self.theme)
                            {
                                next_lang = Some(lang);
                            }
                            if secondary_button(ui, theme_label, true, &self.theme).clicked() {
                                toggle_theme = true;
                            }
                        });
                    });
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        if secondary_button(ui, t.btn_refresh_monitors, true, &self.theme)
                            .clicked()
                        {
                            refresh_clicked = true;
                        }
                        if accent_button(ui, t.btn_save_current, can_save, &self.theme).clicked() {
                            save_clicked = true;
                        }
                        if secondary_button(ui, t.btn_load_profile, true, &self.theme).clicked() {
                            load_clicked = true;
                        }
                    });
                }
            });

        if let Some(lang) = next_lang {
            let ctx = ui.ctx().clone();
            self.set_language(&ctx, lang);
        }
        if toggle_theme {
            let ctx = ui.ctx().clone();
            self.toggle_theme(&ctx);
        }
        if refresh_clicked {
            self.refresh_monitors();
        }
        if save_clicked {
            self.save_current_profile();
        }
        if load_clicked {
            self.load_profile_dialog();
        }
    }

    fn render_left_pane(&mut self, ui: &mut egui::Ui) -> f32 {
        let t = self.text();
        let count_text = t.monitors_connected_badge(self.live_monitors.len());

        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(t.left_section_title)
                    .size(15.5)
                    .strong()
                    .color(self.theme.text_primary),
            );
            status_badge(ui, &count_text, BadgeTone::Accent, &self.theme);
        });
        ui.add_space(6.0);

        // Optional note input for saving
        subtle_panel(ui, &self.theme, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(t.note_label)
                        .size(12.0)
                        .color(self.theme.text_secondary),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut self.profile_note_input)
                        .hint_text(t.note_hint)
                        .desired_width(ui.available_width()),
                );
            });
        });
        ui.add_space(10.0);

        let mut reset_request: Option<LiveMonitor> = None;
        let mut clear_wcs_request: Option<(String, String)> = None;

        let scroll_out = ScrollArea::vertical()
            .id_salt("live_monitors_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if self.live_monitors.is_empty() {
                    fluent_card(ui, &self.theme, |ui| {
                        ui.label(
                            RichText::new(t.empty_live_title)
                                .size(13.5)
                                .strong()
                                .color(self.theme.text_primary),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(t.empty_live_desc)
                                .size(12.5)
                                .color(self.theme.text_secondary),
                        );
                    });
                    return;
                }

                for monitor in &self.live_monitors {
                    let display_label = monitor.display_label_in(self.language);
                    let is_gk_icc = monitor.is_persistent_gamma_keeper_icc();
                    fluent_card(ui, &self.theme, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(&display_label)
                                    .size(14.0)
                                    .strong()
                                    .color(self.theme.text_primary),
                            );
                            if monitor.is_primary {
                                status_badge(ui, t.badge_primary, BadgeTone::Accent, &self.theme);
                            }
                            if monitor.hdr_enabled {
                                status_badge(ui, t.badge_hdr_on, BadgeTone::Warning, &self.theme);
                            }
                            if let Some(prof) = &monitor.wcs_calibration_profile {
                                if is_gk_icc {
                                    status_badge_response(
                                        ui,
                                        t.badge_persistent_icc,
                                        BadgeTone::Success,
                                        &self.theme,
                                    )
                                    .on_hover_text(t.persistent_icc_tooltip(prof));
                                } else {
                                    status_badge_response(
                                        ui,
                                        t.badge_wcs_calibration,
                                        BadgeTone::Warning,
                                        &self.theme,
                                    )
                                    .on_hover_text(t.wcs_calibration_tooltip(prof));
                                }
                            }
                        });

                        ui.add_space(3.0);

                        // Technical metadata line with connector port, EDID serial, and full hover tooltip
                        render_monitor_metadata_line(ui, monitor, true, t, &self.theme);

                        ui.add_space(8.0);

                        if let Some(ramp) = &monitor.current_ramp {
                            ui.horizontal(|ui| {
                                draw_gamma_curve(ui, 96.0, Some(ramp), None, t, &self.theme);
                                ui.add_space(8.0);
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new(format_rgb_gamma(ramp))
                                            .size(12.5)
                                            .strong()
                                            .color(self.theme.text_primary),
                                    );
                                    ui.add_space(2.0);
                                    if ramp.is_identity() {
                                        status_badge(
                                            ui,
                                            t.badge_identity_ramp,
                                            BadgeTone::Neutral,
                                            &self.theme,
                                        );
                                    } else {
                                        let dev = ramp.max_deviation_from_linear();
                                        status_badge(
                                            ui,
                                            &t.calibrated_badge(dev),
                                            BadgeTone::Success,
                                            &self.theme,
                                        );
                                    }
                                    if monitor.hdr_enabled {
                                        ui.add_space(4.0);
                                        ui.label(
                                            RichText::new(t.hdr_read_warning)
                                                .size(11.5)
                                                .color(self.theme.warning),
                                        );
                                    }
                                });
                            });
                        } else if let Some(err) = &monitor.read_error {
                            subtle_panel(ui, &self.theme, |ui| {
                                ui.label(
                                    RichText::new(t.read_lut_error(err))
                                        .size(12.0)
                                        .color(self.theme.danger),
                                );
                            });
                        }

                        ui.add_space(8.0);
                        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                            ui.set_width(ui.available_width());
                            if secondary_button(ui, t.btn_reset_default, true, &self.theme)
                                .clicked()
                            {
                                reset_request = Some(monitor.clone());
                            }
                            if let Some(prof) = &monitor.wcs_calibration_profile
                                && !is_gk_icc
                            {
                                if secondary_button(
                                    ui,
                                    t.btn_clear_wcs_calibration,
                                    true,
                                    &self.theme,
                                )
                                .on_hover_text(t.wcs_calibration_tooltip(prof))
                                .clicked()
                                {
                                    clear_wcs_request = Some((
                                        monitor.gdi_device_name.clone(),
                                        display_label,
                                    ));
                                }
                            }
                        });
                    });
                    ui.add_space(10.0);
                }
            });

        if let Some(monitor) = reset_request {
            self.reset_single_monitor(&monitor);
        } else if let Some((gdi_name, display_name)) = clear_wcs_request {
            self.clear_monitor_wcs_calibration(&gdi_name, &display_name);
        }

        scroll_out.content_size.y
    }

    fn render_right_pane(&mut self, ui: &mut egui::Ui) -> f32 {
        let t = self.text();
        let lang = self.language;

        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(t.right_section_title)
                    .size(15.5)
                    .strong()
                    .color(self.theme.text_primary),
            );
            if let Some(profile) = &self.loaded_profile {
                status_badge(
                    ui,
                    &t.saved_monitors_badge(profile.monitors.len()),
                    BadgeTone::Success,
                    &self.theme,
                );
            }
        });
        ui.add_space(6.0);

        let Some(profile) = self.loaded_profile.clone() else {
            self.render_empty_restore_state(ui);
            return 0.0;
        };

        // Loaded profile metadata card
        fluent_card(ui, &self.theme, |ui| {
            let file_name = self
                .loaded_profile_path
                .as_ref()
                .and_then(|p| p.file_name())
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| t.fallback_profile_name.to_owned());

            ui.horizontal_wrapped(|ui| {
                let name_resp = ui.label(
                    RichText::new(file_name)
                        .size(13.5)
                        .strong()
                        .color(self.theme.text_primary),
                );
                if let Some(path) = &self.loaded_profile_path {
                    name_resp.on_hover_text(path.display().to_string());
                }
                ui.label(
                    RichText::new(t.created_at_label(&profile.created_at))
                        .size(12.0)
                        .color(self.theme.text_secondary),
                );
            });

            if !profile.note.trim().is_empty() {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(t.profile_note_label(&profile.note))
                        .size(12.5)
                        .color(self.theme.text_primary),
                );
            }

            ui.add_space(6.0);
            ui.label(
                RichText::new(t.saved_monitors_prefix)
                    .size(12.0)
                    .color(self.theme.text_secondary),
            );
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                for (idx, saved) in profile.monitors.iter().enumerate() {
                    let label = format_saved_option(idx, saved, lang, t);
                    let chip_resp = Frame::new()
                        .fill(self.theme.subtle_fill)
                        .stroke(Stroke::new(1.0, self.theme.stroke))
                        .corner_radius(egui::CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(8, 3))
                        .show(ui, |ui| {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&label)
                                        .size(11.5)
                                        .strong()
                                        .color(self.theme.text_secondary),
                                )
                                .wrap(),
                            );
                        })
                        .response;
                    let tooltip = format_monitor_tooltip(
                        &saved.pnp_id,
                        saved.edid_serial.as_deref(),
                        saved.edid_hash.as_deref(),
                        &saved.connector_label,
                        &saved.monitor_device_path,
                        t,
                    );
                    if !tooltip.is_empty() {
                        chip_resp.on_hover_text(tooltip);
                    }
                }
            });
        });

        ui.add_space(10.0);

        let mut single_apply_idx: Option<usize> = None;
        let mut trigger_batch_apply = false;

        // Reserve bottom space for the footer bar (~72px)
        let scroll_height = (ui.available_height() - 72.0).max(100.0);
        let scroll_out = ScrollArea::vertical()
            .id_salt("mapping_rows_scroll")
            .max_height(scroll_height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if self.live_monitors.is_empty() {
                    fluent_card(ui, &self.theme, |ui| {
                        ui.label(
                            RichText::new(t.empty_mapping_live_monitors)
                                .size(13.0)
                                .color(self.theme.text_secondary),
                        );
                    });
                    return;
                }

                for idx in 0..self.live_monitors.len() {
                    let live = &self.live_monitors[idx];
                    let mapping = &mut self.mappings[idx];
                    let is_manual = self.manual_selected.get(idx).copied().unwrap_or(false);

                    fluent_card(ui, &self.theme, |ui| {
                        // Top row: checkbox + live monitor title + match badge
                        ui.horizontal_wrapped(|ui| {
                            let has_selection = mapping.selected_saved_index.is_some();
                            if !has_selection {
                                mapping.enabled = false;
                            }
                            ui.add_enabled(
                                has_selection,
                                egui::Checkbox::without_text(&mut mapping.enabled),
                            );

                            ui.label(
                                RichText::new(live.display_label_in(lang))
                                    .size(13.5)
                                    .strong()
                                    .color(self.theme.text_primary),
                            );

                            if is_manual {
                                status_badge(
                                    ui,
                                    t.badge_manual_match,
                                    BadgeTone::Accent,
                                    &self.theme,
                                );
                            } else {
                                status_badge(
                                    ui,
                                    t.match_kind_badge(mapping.match_kind),
                                    match_kind_tone(mapping.match_kind),
                                    &self.theme,
                                );
                            }

                            if live.hdr_enabled {
                                status_badge(ui, t.badge_hdr_on, BadgeTone::Warning, &self.theme);
                            }
                        });

                        ui.add_space(2.0);
                        render_monitor_metadata_line(ui, live, false, t, &self.theme);
                        ui.add_space(6.0);

                        // Dropdown selector
                        let current_label = match mapping.selected_saved_index {
                            None => t.skip_option.to_owned(),
                            Some(s_idx) => profile
                                .monitors
                                .get(s_idx)
                                .map(|s| format_saved_option(s_idx, s, lang, t))
                                .unwrap_or_else(|| t.skip_option.to_owned()),
                        };

                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(t.target_profile_label)
                                    .size(12.5)
                                    .color(self.theme.text_secondary),
                            );
                            ComboBox::from_id_salt(("profile_select", idx, &live.gdi_device_name))
                                .selected_text(current_label)
                                .width((ui.available_width() - 8.0).max(160.0))
                                .truncate()
                                .show_ui(ui, |ui| {
                                    let prev = mapping.selected_saved_index;
                                    if ui
                                        .selectable_label(prev.is_none(), t.skip_option)
                                        .clicked()
                                    {
                                        mapping.selected_saved_index = None;
                                        mapping.enabled = false;
                                        mapping.last_status = None;
                                        if let Some(flag) = self.manual_selected.get_mut(idx) {
                                            *flag = true;
                                        }
                                    }

                                    for (s_idx, saved) in profile.monitors.iter().enumerate() {
                                        let opt_label = format_saved_option(s_idx, saved, lang, t);
                                        if ui
                                            .selectable_label(prev == Some(s_idx), opt_label)
                                            .clicked()
                                        {
                                            mapping.selected_saved_index = Some(s_idx);
                                            mapping.enabled = true;
                                            mapping.last_status = None;
                                            if let Some(flag) = self.manual_selected.get_mut(idx) {
                                                *flag = true;
                                            }
                                        }
                                    }
                                });
                        });

                        ui.add_space(8.0);

                        // Curve comparison + RGB numeric summary
                        let selected_saved = mapping
                            .selected_saved_index
                            .and_then(|s_idx| profile.monitors.get(s_idx));

                        ui.horizontal(|ui| {
                            draw_gamma_curve(
                                ui,
                                92.0,
                                live.current_ramp.as_ref(),
                                selected_saved.map(|s| &s.ramp),
                                t,
                                &self.theme,
                            );
                            ui.add_space(8.0);
                            ui.vertical(|ui| {
                                if let Some(curr) = &live.current_ramp {
                                    ui.label(
                                        RichText::new(t.current_gamma_label(&format_rgb_gamma(curr)))
                                            .size(12.0)
                                            .color(self.theme.text_secondary),
                                    );
                                } else {
                                    ui.label(
                                        RichText::new(t.no_current_gamma)
                                            .size(12.0)
                                            .color(self.theme.text_secondary),
                                    );
                                }

                                if let Some(saved) = selected_saved {
                                    let target_resp = ui.label(
                                        RichText::new(t.target_gamma_label(&format_rgb_gamma(
                                            &saved.ramp,
                                        )))
                                        .size(12.5)
                                        .strong()
                                        .color(self.theme.text_primary),
                                    );
                                    let saved_tooltip = format_monitor_tooltip(
                                        &saved.pnp_id,
                                        saved.edid_serial.as_deref(),
                                        saved.edid_hash.as_deref(),
                                        &saved.connector_label,
                                        &saved.monitor_device_path,
                                        t,
                                    );
                                    if !saved_tooltip.is_empty() {
                                        target_resp.on_hover_text(saved_tooltip);
                                    }
                                    if live.current_ramp.is_some() {
                                        ui.label(
                                            RichText::new(t.curve_legend_comparison)
                                                .size(11.0)
                                                .color(self.theme.text_secondary),
                                        );
                                    }
                                } else {
                                    ui.label(
                                        RichText::new(t.target_skipped)
                                            .size(12.0)
                                            .color(self.theme.text_secondary),
                                    );
                                }

                                if live.hdr_enabled {
                                    ui.label(
                                        RichText::new(t.hdr_apply_warning)
                                            .size(11.5)
                                            .color(self.theme.warning),
                                    );
                                }
                            });
                        });

                        ui.add_space(8.0);

                        // Bottom row: per-row apply button + wrapping inline feedback
                        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                            ui.set_width(ui.available_width());
                            let can_apply_row = mapping.selected_saved_index.is_some();
                            if secondary_button(
                                ui,
                                t.btn_apply_this_monitor,
                                can_apply_row,
                                &self.theme,
                            )
                            .clicked()
                            {
                                single_apply_idx = Some(idx);
                            }

                            if let Some(status) = &mapping.last_status {
                                ui.with_layout(Layout::left_to_right(Align::Min), |ui| {
                                    match status {
                                        Ok(msg) => {
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(msg)
                                                        .size(12.0)
                                                        .strong()
                                                        .color(self.theme.success),
                                                )
                                                .wrap(),
                                            );
                                        }
                                        Err(err) => {
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(err)
                                                        .size(12.0)
                                                        .color(self.theme.danger),
                                                )
                                                .wrap(),
                                            );
                                        }
                                    }
                                });
                            }
                        });
                    });
                    ui.add_space(10.0);
                }
            });

        ui.add_space(8.0);

        // Footer action bar
        let total_count = self.mappings.len();
        let selected_count = self
            .mappings
            .iter()
            .filter(|m| m.enabled && m.selected_saved_index.is_some())
            .count();

        fluent_card(ui, &self.theme, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(t.footer_selected_count(selected_count, total_count))
                        .size(13.0)
                        .strong()
                        .color(self.theme.text_primary),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if accent_button(
                        ui,
                        t.btn_apply_selected,
                        selected_count > 0,
                        &self.theme,
                    )
                    .clicked()
                    {
                        trigger_batch_apply = true;
                    }
                });
            });
        });

        if let Some(idx) = single_apply_idx {
            self.apply_single_mapping(idx);
        } else if trigger_batch_apply {
            self.apply_selected_mappings();
        }

        scroll_out.content_size.y
    }

    fn render_empty_restore_state(&mut self, ui: &mut egui::Ui) {
        let t = self.text();
        let mut open_clicked = false;
        ScrollArea::vertical()
            .id_salt("empty_restore_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                fluent_card(ui, &self.theme, |ui| {
                    ui.label(
                        RichText::new(t.empty_restore_title)
                            .size(15.0)
                            .strong()
                            .color(self.theme.text_primary),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(t.empty_restore_subtitle)
                            .size(12.5)
                            .color(self.theme.text_secondary),
                    );
                    ui.add_space(12.0);

                    let steps = [
                        (t.empty_step1_title, t.empty_step1_desc),
                        (t.empty_step2_title, t.empty_step2_desc),
                        (t.empty_step3_title, t.empty_step3_desc),
                    ];

                    for (title, desc) in steps {
                        subtle_panel(ui, &self.theme, |ui| {
                            ui.label(
                                RichText::new(title)
                                    .size(13.0)
                                    .strong()
                                    .color(self.theme.text_primary),
                            );
                            ui.add_space(2.0);
                            ui.label(
                                RichText::new(desc)
                                    .size(12.0)
                                    .color(self.theme.text_secondary),
                            );
                        });
                        ui.add_space(6.0);
                    }

                    ui.add_space(8.0);
                    if accent_button(ui, t.btn_open_profile_file, true, &self.theme).clicked() {
                        open_clicked = true;
                    }
                });
            });
        if open_clicked {
            self.load_profile_dialog();
        }
    }
}

impl eframe::App for GammaKeeperApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.render_header(ui);

        CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(self.theme.canvas)
                    .inner_margin(Margin::same(18)),
            )
            .show(ui, |ui| {
                if let Some(banner) = self.banner.clone() {
                    if status_banner(ui, &banner, self.text(), &self.theme) {
                        self.banner = None;
                    }
                    ui.add_space(10.0);
                }

                if !self.wcs_cal_mgmt_warning_dismissed && !self.wcs_cal_mgmt_enabled {
                    let cal_mgmt_banner =
                        BannerMessage::warning(self.text().wcs_cal_mgmt_disabled_banner);
                    let (dismissed, enable_clicked) = action_status_banner(
                        ui,
                        &cal_mgmt_banner,
                        Some(self.text().btn_enable_wcs_cal_mgmt),
                        self.text(),
                        &self.theme,
                    );
                    if dismissed {
                        self.wcs_cal_mgmt_warning_dismissed = true;
                    }
                    if enable_clicked {
                        self.enable_wcs_calibration_management();
                    }
                    ui.add_space(10.0);
                }

                let has_wcs_conflict = self
                    .live_monitors
                    .iter()
                    .any(|m| m.wcs_calibration_profile.is_some() && !m.is_persistent_gamma_keeper_icc());
                if !self.wcs_warning_dismissed && has_wcs_conflict {
                    let wcs_banner =
                        BannerMessage::warning(self.text().wcs_calibration_conflict_banner);
                    if status_banner(ui, &wcs_banner, self.text(), &self.theme) {
                        self.wcs_warning_dismissed = true;
                    }
                    ui.add_space(10.0);
                }

                let total_width = ui.available_width();
                let gap = 16.0;
                let left_width = ((total_width - gap) * 0.44).max(320.0);
                let right_width = (total_width - gap - left_width).max(360.0);
                let full_height = ui.available_height();

                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(
                        egui::vec2(left_width, full_height),
                        Layout::top_down(Align::Min),
                        |ui| {
                            let _ = self.render_left_pane(ui);
                        },
                    );
                    ui.add_space(gap);
                    ui.allocate_ui_with_layout(
                        egui::vec2(right_width, full_height),
                        Layout::top_down(Align::Min),
                        |ui| {
                            let _ = self.render_right_pane(ui);
                        },
                    );
                });
            });
    }
}

fn avg_gamma(ramp: &GammaRamp) -> f32 {
    let rgb = ramp.estimate_rgb_gamma();
    (rgb[0] + rgb[1] + rgb[2]) / 3.0
}

fn format_rgb_gamma(ramp: &GammaRamp) -> String {
    let rgb = ramp.estimate_rgb_gamma();
    format!("R γ {:.2} · G γ {:.2} · B γ {:.2}", rgb[0], rgb[1], rgb[2])
}

fn format_saved_option(
    index: usize,
    saved: &SavedMonitor,
    lang: Language,
    t: &Text,
) -> String {
    let mut parts = Vec::with_capacity(4);
    parts.push(format!("[{index}] {}", saved.display_label_in(lang)));

    let connector = saved.connector_label.trim();
    if !connector.is_empty() {
        parts.push(connector.to_owned());
    }

    if let Some(serial) = saved
        .edid_serial
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        parts.push(t.edid_serial_short(serial));
    }

    parts.push(format!("γ {:.2}", avg_gamma(&saved.ramp)));
    parts.join(" · ")
}

/// Renders a concise hardware/connector metadata line with full hardware path & EDID hash tooltip.
fn render_monitor_metadata_line(
    ui: &mut Ui,
    monitor: &LiveMonitor,
    include_gdi: bool,
    t: &Text,
    theme: &FluentTheme,
) {
    let tooltip = format_monitor_tooltip(
        &monitor.pnp_id,
        monitor.edid_serial.as_deref(),
        monitor.edid_hash.as_deref(),
        &monitor.connector_label,
        &monitor.monitor_device_path,
        t,
    );

    let mut segments = Vec::with_capacity(5);
    if include_gdi && !monitor.gdi_device_name.trim().is_empty() {
        segments.push(monitor.gdi_device_name.trim().to_owned());
    }

    let res_text = if monitor.resolution[0] > 0 && monitor.resolution[1] > 0 {
        format!("{}×{}", monitor.resolution[0], monitor.resolution[1])
    } else {
        t.unknown_resolution.to_owned()
    };
    segments.push(res_text);

    let connector = monitor.connector_label.trim();
    if !connector.is_empty() {
        segments.push(connector.to_owned());
    }

    if let Some(serial) = monitor
        .edid_serial
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        segments.push(t.edid_serial_short(serial));
    }

    let short_id = monitor.short_hardware_id();
    if !short_id.is_empty() {
        segments.push(format!("ID: {short_id}"));
    }

    ui.horizontal_wrapped(|ui| {
        for (idx, seg) in segments.iter().enumerate() {
            let text = if idx == 0 {
                seg.clone()
            } else {
                format!("·  {seg}")
            };
            let resp = ui.label(RichText::new(text).size(12.0).color(theme.text_secondary));
            if !tooltip.is_empty() {
                resp.on_hover_text(&tooltip);
            }
        }
    });
}

/// Formats localized multi-line hover details including full EDID hash and full device path.
fn format_monitor_tooltip(
    pnp_id: &str,
    edid_serial: Option<&str>,
    edid_hash: Option<&str>,
    connector_label: &str,
    device_path: &str,
    t: &Text,
) -> String {
    let mut lines = Vec::new();
    if !pnp_id.trim().is_empty() {
        lines.push(format!("{}: {}", t.label_pnp_id, pnp_id.trim()));
    }
    if let Some(sn) = edid_serial.map(str::trim).filter(|s| !s.is_empty()) {
        lines.push(format!("{}: {sn}", t.label_edid_serial));
    }
    if !connector_label.trim().is_empty() {
        lines.push(format!(
            "{}: {}",
            t.label_connector_port,
            connector_label.trim()
        ));
    }
    if let Some(hash) = edid_hash.map(str::trim).filter(|s| !s.is_empty()) {
        lines.push(format!("{}: {hash}", t.label_edid_hash));
    }
    if !device_path.trim().is_empty() {
        lines.push(format!("{}: {}", t.label_hardware_path, device_path.trim()));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_saved_monitor(
        gdi: &str,
        connector: &str,
        serial: Option<&str>,
        hash: Option<&str>,
        path: &str,
    ) -> SavedMonitor {
        SavedMonitor {
            friendly_name: "DELL U2723QE".to_owned(),
            monitor_device_path: path.to_owned(),
            gdi_device_name: gdi.to_owned(),
            pnp_id: "DEL426C".to_owned(),
            edid_serial: serial.map(str::to_owned),
            edid_hash: hash.map(str::to_owned),
            connector_label: connector.to_owned(),
            output_technology: Some(10),
            connector_instance: Some(0),
            desktop_origin: [0, 0],
            resolution: [3840, 2160],
            is_primary: true,
            ramp: GammaRamp::identity(),
        }
    }

    #[test]
    fn saved_option_distinguishes_identical_models_by_connector_and_serial() {
        let t = i18n::text(Language::En);
        let mon_a = sample_saved_monitor(
            r"\\.\DISPLAY1",
            "DisplayPort #0",
            Some("CN0ABC123"),
            None,
            "",
        );
        let mon_b = sample_saved_monitor(
            r"\\.\DISPLAY2",
            "HDMI #1",
            Some("CN0XYZ789"),
            None,
            "",
        );

        let opt_a = format_saved_option(0, &mon_a, Language::En, t);
        let opt_b = format_saved_option(1, &mon_b, Language::En, t);

        assert!(opt_a.contains("DisplayPort #0"));
        assert!(opt_a.contains("SN: CN0ABC123"));
        assert!(opt_b.contains("HDMI #1"));
        assert!(opt_b.contains("SN: CN0XYZ789"));
        assert_ne!(opt_a, opt_b);
    }

    #[test]
    fn saved_option_omits_empty_connector_and_serial_for_legacy_profiles() {
        let t = i18n::text(Language::En);
        let legacy = sample_saved_monitor(r"\\.\DISPLAY1", "", None, None, "");
        let opt = format_saved_option(0, &legacy, Language::En, t);
        assert_eq!(opt, r"[0] DELL U2723QE (\\.\DISPLAY1) · γ 1.00");
    }

    #[test]
    fn monitor_tooltip_contains_full_edid_hash_and_device_path() {
        let t = i18n::text(Language::En);
        let full_hash = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        let full_path = r"\\?\DISPLAY#GBT270E#5&fa7c712&13&UID4353#{e6f07b5f-ee97-4a90-b527-31008289e64e}";

        let tooltip = format_monitor_tooltip(
            "GBT270E",
            Some("20490B002169"),
            Some(full_hash),
            "DisplayPort #0",
            full_path,
            t,
        );

        assert!(tooltip.contains("GBT270E"));
        assert!(tooltip.contains("20490B002169"));
        assert!(tooltip.contains("DisplayPort #0"));
        assert!(tooltip.contains(full_hash));
        assert!(tooltip.contains(full_path));
    }

    #[test]
    fn monitor_cards_and_saved_chips_stay_compact_without_vertical_bloat_or_overflow() {
        let live_monitors = vec![
            LiveMonitor {
                gdi_device_name: r"\\.\DISPLAY1".to_owned(),
                friendly_name: "AORUS FI27Q-X".to_owned(),
                monitor_device_path: r"\\?\DISPLAY#GBT270E#5&fa7c712&13&UID4353#{e6f07b5f-ee97-4a90-b076-33f57bf4eaa7}".to_owned(),
                pnp_id: "GBT270E".to_owned(),
                edid_serial: Some("20490B002169".to_owned()),
                edid_hash: Some("d7fd492e".repeat(8)),
                connector_label: "DisplayPort #0".to_owned(),
                output_technology: Some(10),
                connector_instance: Some(0),
                desktop_origin: [0, 0],
                resolution: [2560, 1440],
                is_primary: true,
                hdr_enabled: false,
                wcs_calibration_profile: None,
                wcs_per_user: false,
                current_ramp: Some(GammaRamp::identity()),
                read_error: None,
            },
            LiveMonitor {
                gdi_device_name: r"\\.\DISPLAY2".to_owned(),
                friendly_name: "M2352D".to_owned(),
                monitor_device_path: r"\\?\DISPLAY#GSM58DE#5&fa7c712&13&UID4352#{e6f07b5f-ee97-4a90-b076-33f57bf4eaa7}".to_owned(),
                pnp_id: "GSM58DE".to_owned(),
                edid_serial: None,
                edid_hash: Some("9c63b853".repeat(8)),
                connector_label: "HDMI #0".to_owned(),
                output_technology: Some(5),
                connector_instance: Some(0),
                desktop_origin: [2560, 360],
                resolution: [1920, 1080],
                is_primary: false,
                hdr_enabled: false,
                wcs_calibration_profile: None,
                wcs_per_user: false,
                current_ramp: Some(GammaRamp::identity()),
                read_error: None,
            },
        ];
        let profile = profile_io::build_profile_in(&live_monitors, String::new(), Language::Ko)
            .expect("build profile");
        let mappings = profile_io::auto_match_monitors(&live_monitors, &profile.monitors);
        let manual_selected = mappings.iter().map(|m| m.enabled).collect();

        let mut app = GammaKeeperApp {
            theme: FluentTheme::from_mode(ThemeMode::Dark),
            settings: AppSettings::default(),
            language: Language::Ko,
            wcs_cal_mgmt_enabled: true,
            wcs_cal_mgmt_warning_dismissed: false,
            wcs_warning_dismissed: false,
            live_monitors,
            profile_note_input: String::new(),
            loaded_profile: Some(profile),
            loaded_profile_path: Some(PathBuf::from("gamma-profile-20261130-182439.json")),
            mappings,
            manual_selected,
            banner: Some(BannerMessage::success("ok")),
        };

        let ctx = Context::default();
        let raw_input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(860.0, 680.0),
            )),
            ..Default::default()
        };

        let mut left_content_h = 0.0_f32;
        let mut right_content_h = 0.0_f32;
        let mut right_summary_max_x = 0.0_f32;
        let mut right_panel_right = 0.0_f32;

        let mut output = ctx.run_ui(raw_input, |ui| {
            ui.set_min_size(egui::vec2(860.0, 680.0));
            ui.allocate_ui_with_layout(
                egui::vec2(380.0, 620.0),
                Layout::top_down(Align::Min),
                |ui| {
                    left_content_h = app.render_left_pane(ui);
                },
            );
            ui.allocate_ui_with_layout(
                egui::vec2(430.0, 620.0),
                Layout::top_down(Align::Min),
                |ui| {
                    right_panel_right = ui.max_rect().right();
                    right_content_h = app.render_right_pane(ui);
                    right_summary_max_x = ui.min_rect().right();
                },
            );
        });
        output.textures_delta.clear();

        assert!(
            left_content_h < 540.0,
            "left scroll content bloated across 2 cards: {left_content_h}"
        );
        assert!(
            right_content_h < 620.0,
            "right scroll content bloated across 2 cards: {right_content_h}"
        );
        assert!(
            right_summary_max_x <= right_panel_right + 2.0,
            "right pane overflowed: max_x={right_summary_max_x} > panel_right={right_panel_right}"
        );
    }

    #[test]
    fn wcs_calibration_and_persistent_icc_badges_render_compactly() {
        let live_monitors = vec![
            LiveMonitor {
                gdi_device_name: r"\\.\DISPLAY1".to_owned(),
                friendly_name: "AORUS FI27Q-X".to_owned(),
                monitor_device_path: r"\\?\DISPLAY#GBT270E#5&fa7c712&13&UID4353#{e6f07b5f-ee97-4a90-b076-33f57bf4eaa7}".to_owned(),
                pnp_id: "GBT270E".to_owned(),
                edid_serial: Some("20490B002169".to_owned()),
                edid_hash: Some("d7fd492e".repeat(8)),
                connector_label: "DisplayPort #0".to_owned(),
                output_technology: Some(10),
                connector_instance: Some(0),
                desktop_origin: [0, 0],
                resolution: [2560, 1440],
                is_primary: true,
                hdr_enabled: false,
                wcs_calibration_profile: Some("CalibratedDisplayProfile-4.icc".to_owned()),
                wcs_per_user: true,
                current_ramp: Some(GammaRamp::identity()),
                read_error: None,
            },
            LiveMonitor {
                gdi_device_name: r"\\.\DISPLAY2".to_owned(),
                friendly_name: "M2352D".to_owned(),
                monitor_device_path: r"\\?\DISPLAY#GSM58DE#5&fa7c712&13&UID4352#{e6f07b5f-ee97-4a90-b076-33f57bf4eaa7}".to_owned(),
                pnp_id: "GSM58DE".to_owned(),
                edid_serial: None,
                edid_hash: Some("9c63b853".repeat(8)),
                connector_label: "HDMI #0".to_owned(),
                output_technology: Some(5),
                connector_instance: Some(0),
                desktop_origin: [2560, 360],
                resolution: [1920, 1080],
                is_primary: false,
                hdr_enabled: false,
                wcs_calibration_profile: Some("GammaKeeper_GSM58DE_a1b2c3d4.icc".to_owned()),
                wcs_per_user: true,
                current_ramp: Some(GammaRamp::identity()),
                read_error: None,
            },
        ];

        assert!(!live_monitors[0].is_persistent_gamma_keeper_icc());
        assert!(live_monitors[1].is_persistent_gamma_keeper_icc());

        let mut app = GammaKeeperApp {
            theme: FluentTheme::from_mode(ThemeMode::Light),
            settings: AppSettings::default(),
            language: Language::En,
            wcs_cal_mgmt_enabled: false,
            wcs_cal_mgmt_warning_dismissed: false,
            wcs_warning_dismissed: false,
            live_monitors,
            profile_note_input: String::new(),
            loaded_profile: None,
            loaded_profile_path: None,
            mappings: Vec::new(),
            manual_selected: Vec::new(),
            banner: None,
        };

        let ctx = Context::default();
        let raw_input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1040.0, 700.0),
            )),
            ..Default::default()
        };

        let mut left_content_h = 0.0_f32;
        let mut output = ctx.run_ui(raw_input, |ui| {
            app.render_header(ui);
            ui.allocate_ui_with_layout(
                egui::vec2(420.0, 600.0),
                Layout::top_down(Align::Min),
                |ui| {
                    left_content_h = app.render_left_pane(ui);
                },
            );
        });
        output.textures_delta.clear();

        assert!(
            left_content_h > 200.0 && left_content_h < 540.0,
            "unexpected dual WCS/persistent monitor cards height: {left_content_h}"
        );
    }
}
