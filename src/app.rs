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
    accent_button, draw_gamma_curve, fluent_card, language_switcher, secondary_button, status_badge,
    status_banner, subtle_panel, BadgeTone, BannerMessage,
};

pub struct GammaKeeperApp {
    theme: FluentTheme,
    settings: AppSettings,
    language: Language,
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

    fn reset_single_monitor(&mut self, gdi_device_name: &str, display_name: &str) {
        let t = self.text();
        match win32_gamma::reset_monitor_gamma_in(gdi_device_name, self.language) {
            Ok(()) => {
                self.live_monitors = win32_gamma::enumerate_monitors_in(self.language);
                self.sync_mappings_with_live_monitors();
                self.banner = Some(BannerMessage::success(t.reset_monitor_ok(display_name)));
            }
            Err(err) => {
                self.banner = Some(BannerMessage::error(
                    t.reset_monitor_err(display_name, &err),
                ));
            }
        }
    }

    fn apply_single_mapping(&mut self, live_idx: usize) {
        let t = self.text();
        let Some(profile) = &self.loaded_profile else {
            return;
        };
        let Some(live) = self.live_monitors.get(live_idx) else {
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

        let result =
            win32_gamma::apply_monitor_gamma_in(&live.gdi_device_name, &saved.ramp, self.language);
        let live_label = live.display_label_in(self.language);
        let saved_label = saved.display_label_in(self.language);

        match result {
            Ok(()) => {
                mapping.last_status = Some(Ok(t.row_applied_status(saved_idx, &saved_label)));
                self.banner = Some(BannerMessage::success(t.apply_single_ok(
                    &live_label,
                    saved_idx,
                    &saved_label,
                )));
            }
            Err(err) => {
                mapping.last_status = Some(Err(err.clone()));
                self.banner = Some(BannerMessage::error(t.apply_single_err(&live_label, &err)));
            }
        }

        self.live_monitors = win32_gamma::enumerate_monitors_in(self.language);
        self.sync_mappings_with_live_monitors();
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

            match win32_gamma::apply_monitor_gamma_in(
                &live.gdi_device_name,
                &saved.ramp,
                self.language,
            ) {
                Ok(()) => {
                    mapping.last_status = Some(Ok(
                        t.row_applied_status(saved_idx, &saved.display_label_in(self.language))
                    ));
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
            self.banner = Some(BannerMessage::success(t.batch_apply_all_ok(ok_count)));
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
                    .inner_margin(Margin::symmetric(20, 14)),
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

    fn render_left_pane(&mut self, ui: &mut egui::Ui) {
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

        let mut reset_request: Option<(String, String)> = None;

        ScrollArea::vertical()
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
                        });

                        ui.add_space(3.0);

                        // Technical metadata line with full hardware path tooltip
                        ui.horizontal_wrapped(|ui| {
                            let res_text = if monitor.resolution[0] > 0 && monitor.resolution[1] > 0
                            {
                                format!("{}×{}", monitor.resolution[0], monitor.resolution[1])
                            } else {
                                t.unknown_resolution.to_owned()
                            };
                            ui.label(
                                RichText::new(format!("{}  ·  {}", monitor.gdi_device_name, res_text))
                                    .size(12.0)
                                    .color(self.theme.text_secondary),
                            );

                            let short_id = monitor.short_hardware_id();
                            if !short_id.is_empty() {
                                let hw_resp = ui.label(
                                    RichText::new(format!("·  ID: {short_id}"))
                                        .size(12.0)
                                        .color(self.theme.text_secondary),
                                );
                                if !monitor.monitor_device_path.is_empty() {
                                    hw_resp.on_hover_text(&monitor.monitor_device_path);
                                }
                            }
                        });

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
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if secondary_button(ui, t.btn_reset_default, true, &self.theme)
                                .clicked()
                            {
                                reset_request = Some((
                                    monitor.gdi_device_name.clone(),
                                    display_label,
                                ));
                            }
                        });
                    });
                    ui.add_space(10.0);
                }
            });

        if let Some((gdi_name, display_name)) = reset_request {
            self.reset_single_monitor(&gdi_name, &display_name);
        }
    }

    fn render_right_pane(&mut self, ui: &mut egui::Ui) {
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
            return;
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
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(t.saved_monitors_prefix)
                        .size(12.0)
                        .color(self.theme.text_secondary),
                );
                for (idx, saved) in profile.monitors.iter().enumerate() {
                    let label = format!(
                        "[{idx}] {} · γ {:.2}",
                        saved.display_label_in(lang),
                        avg_gamma(&saved.ramp)
                    );
                    status_badge(ui, &label, BadgeTone::Neutral, &self.theme);
                }
            });
        });

        ui.add_space(10.0);

        let mut single_apply_idx: Option<usize> = None;
        let mut trigger_batch_apply = false;

        // Reserve bottom space for the footer bar (~72px)
        let scroll_height = (ui.available_height() - 72.0).max(100.0);
        ScrollArea::vertical()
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
                                let badge_tone = match mapping.match_kind {
                                    gamma_keeper::types::MatchKind::HardwareId => BadgeTone::Success,
                                    gamma_keeper::types::MatchKind::FriendlyName => BadgeTone::Accent,
                                    gamma_keeper::types::MatchKind::DisplaySlot => BadgeTone::Warning,
                                    gamma_keeper::types::MatchKind::Unmatched => BadgeTone::Neutral,
                                };
                                status_badge(
                                    ui,
                                    t.match_kind_badge(mapping.match_kind),
                                    badge_tone,
                                    &self.theme,
                                );
                            }

                            if live.hdr_enabled {
                                status_badge(ui, t.badge_hdr_on, BadgeTone::Warning, &self.theme);
                            }
                        });

                        ui.add_space(6.0);

                        // Dropdown selector
                        let current_label = match mapping.selected_saved_index {
                            None => t.skip_option.to_owned(),
                            Some(s_idx) => profile
                                .monitors
                                .get(s_idx)
                                .map(|s| format_saved_option(s_idx, s, lang))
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
                                        let opt_label = format_saved_option(s_idx, saved, lang);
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
                                    ui.label(
                                        RichText::new(t.target_gamma_label(&format_rgb_gamma(
                                            &saved.ramp,
                                        )))
                                        .size(12.5)
                                        .strong()
                                        .color(self.theme.text_primary),
                                    );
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
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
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
                                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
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
                    ui.add_space(12.0);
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
                            self.render_left_pane(ui);
                        },
                    );
                    ui.add_space(gap);
                    ui.allocate_ui_with_layout(
                        egui::vec2(right_width, full_height),
                        Layout::top_down(Align::Min),
                        |ui| {
                            self.render_right_pane(ui);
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

fn format_saved_option(index: usize, saved: &SavedMonitor, lang: Language) -> String {
    format!(
        "[{index}] {} · γ {:.2}",
        saved.display_label_in(lang),
        avg_gamma(&saved.ramp)
    )
}
