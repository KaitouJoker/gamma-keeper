#![windows_subsystem = "windows"]

mod app;
mod theme;
mod ui_widgets;

use std::sync::Arc;

use eframe::egui;
use gamma_keeper::{i18n, settings};

const APP_ICON_RGBA: &[u8] = include_bytes!("../assets/icon_64.rgba");

fn load_app_icon() -> Arc<egui::IconData> {
    debug_assert_eq!(APP_ICON_RGBA.len(), 64 * 64 * 4);
    Arc::new(egui::IconData {
        rgba: APP_ICON_RGBA.to_vec(),
        width: 64,
        height: 64,
    })
}

fn main() -> eframe::Result<()> {
    let initial_settings = settings::load_settings().unwrap_or_default();
    let initial_lang = settings::resolve_initial_language(&initial_settings);
    let initial_text = i18n::text(initial_lang);

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(initial_text.window_title)
            .with_inner_size([1040.0, 700.0])
            .with_min_inner_size([860.0, 580.0])
            .with_icon(load_app_icon()),
        ..Default::default()
    };

    eframe::run_native(
        initial_text.app_title,
        options,
        Box::new(move |cc| Ok(Box::new(app::GammaKeeperApp::new(cc, initial_settings)))),
    )
}
