//! The only module that touches egui. Quick converts never get here unless a batch is big or slow.

mod batch;
mod settings;

pub use batch::{more_options, progress};
pub use settings::settings;

use eframe::egui;

/// Shows one window until it closes. False if it couldn't open (e.g. no OpenGL 2 driver in a VM).
fn run(title: &str, size: [f32; 2], mut ui_fn: impl FnMut(&mut egui::Ui) + 'static) -> bool {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(title)
            .with_inner_size(size)
            .with_resizable(false)
            .with_icon(eframe::icon_data::from_png_bytes(crate::win::ICON_PNG).unwrap_or_default()),
        centered: true,
        ..Default::default()
    };
    eframe::run_ui_native(title, options, move |ui, _frame| {
        ui.ctx().set_theme(egui::ThemePreference::Dark);
        ui_fn(ui);
    })
    .is_ok()
}

/// Folder picker; None if cancelled.
fn pick_folder() -> Option<String> {
    rfd::FileDialog::new().pick_folder().map(|p| p.display().to_string())
}
