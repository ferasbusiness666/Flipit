//! Settings app: `flipit.exe` with no arguments. Every change is saved right away.

use crate::config::Config;
use crate::convert::Format;
use crate::{menu, win};
use eframe::egui;

const GITHUB: &str = "https://github.com/ferasbusiness666/flipit";

/// (library, license). libwebp's BSD terms require its notice in binary releases: see `LIBWEBP_LICENSE`.
const LIBRARIES: &[(&str, &str)] = &[
    ("image", "MIT OR Apache-2.0"),
    ("libwebp (via webp, libwebp-sys)", "BSD-3-Clause; bindings MIT"),
    ("rayon", "MIT OR Apache-2.0"),
    ("egui / eframe", "MIT OR Apache-2.0"),
    ("egui default fonts", "OFL-1.1, Ubuntu Font Licence 1.0"),
    ("rfd", "MIT"),
    ("tauri-winrt-notification", "MIT OR Apache-2.0"),
    ("windows-sys", "MIT OR Apache-2.0"),
    ("serde / toml", "MIT OR Apache-2.0"),
];
const LIBWEBP_LICENSE: &str = include_str!("../../third-party/libwebp-COPYING.txt");

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    General,
    Formats,
    Quality,
    About,
}

pub fn settings() {
    let mut config = Config::load();
    let mut saved = config.clone();
    let mut tab = Tab::General;
    let mut error = None::<String>;

    let opened = super::run("Flipit Settings", [620.0, 440.0], move |ui| {
        egui::Panel::left("tabs").resizable(false).exact_size(130.0).show(ui, |ui| {
            ui.add_space(8.0);
            for (t, name) in [(Tab::General, "General"), (Tab::Formats, "Formats"), (Tab::Quality, "Quality"), (Tab::About, "About")] {
                ui.selectable_value(&mut tab, t, name);
            }
        });
        egui::CentralPanel::default().show(ui, |ui| {
            match tab {
                Tab::General => general(ui, &mut config),
                Tab::Formats => formats(ui, &mut config),
                Tab::Quality => quality(ui, &mut config),
                Tab::About => about(ui),
            }
            if let Some(e) = &error {
                ui.add_space(12.0);
                ui.colored_label(egui::Color32::LIGHT_RED, e);
            }
        });

        if config != saved {
            error = config.save().err().map(|e| format!("Couldn't save settings: {e}"));
            // Portable users who never ran --register shouldn't get a menu just by opening settings.
            if config.menu != saved.menu
                && menu::is_registered()
                && let Err(e) = menu::register(&config)
            {
                error = Some(format!("Couldn't update the right-click menu: {e}"));
            }
            saved = config.clone();
        }
    });
    if !opened {
        win::error_box("Flipit couldn't open its window (needs an OpenGL 2 graphics driver).");
    }
}

fn general(ui: &mut egui::Ui, config: &mut Config) {
    ui.heading("General");
    ui.add_space(8.0);
    ui.checkbox(&mut config.delete_original, "Delete originals after converting (moved to the Recycle Bin)");
    ui.checkbox(&mut config.notifications, "Show a notification when done (errors always show)");
    ui.add_space(8.0);
    ui.label("Save converted files to:");
    if ui.radio(config.output_dir.is_empty(), "The same folder as the original").clicked() {
        config.output_dir.clear();
    }
    ui.horizontal(|ui| {
        let custom = !config.output_dir.is_empty();
        if ui.radio(custom, "A custom folder").clicked() || (custom && ui.button("Change…").clicked()) {
            config.output_dir = super::pick_folder().unwrap_or(config.output_dir.clone());
        }
    });
    if !config.output_dir.is_empty() {
        ui.label(&config.output_dir);
    }
}

fn formats(ui: &mut egui::Ui, config: &mut Config) {
    ui.heading("Formats");
    ui.label("Shown in the right-click menu, top to bottom.");
    ui.add_space(8.0);
    enum Edit {
        Hide(usize),
        Show(Format),
        SwapDown(usize),
    }
    let mut edit = None;
    let shown = config.menu.len();
    for (i, f) in config.menu.iter().enumerate() {
        ui.horizontal(|ui| {
            if ui.add_enabled(i > 0, egui::Button::new("⏶")).on_hover_text("Move up").clicked() {
                edit = Some(Edit::SwapDown(i - 1));
            }
            if ui.add_enabled(i + 1 < shown, egui::Button::new("⏷")).on_hover_text("Move down").clicked() {
                edit = Some(Edit::SwapDown(i));
            }
            if ui.checkbox(&mut true, f.label()).changed() {
                edit = Some(Edit::Hide(i));
            }
        });
    }
    for f in Format::ALL.into_iter().filter(|f| !config.menu.contains(f)) {
        ui.horizontal(|ui| {
            ui.add_space(ui.spacing().interact_size.x * 2.0 + ui.spacing().item_spacing.x * 2.0); // line up with the arrows
            if ui.checkbox(&mut false, f.label()).changed() {
                edit = Some(Edit::Show(f));
            }
        });
    }
    match edit {
        Some(Edit::Hide(i)) => drop(config.menu.remove(i)),
        Some(Edit::Show(f)) => config.menu.push(f),
        Some(Edit::SwapDown(i)) => config.menu.swap(i, i + 1),
        None => {}
    }
    ui.add_space(8.0);
    ui.weak("A file's own format is never offered (no \"to PNG\" on a .png).");
}

fn quality(ui: &mut egui::Ui, config: &mut Config) {
    ui.heading("Quality");
    ui.add_space(8.0);
    egui::Grid::new("quality").num_columns(2).spacing([12.0, 10.0]).show(ui, |ui| {
        ui.label("JPG quality");
        ui.add(egui::Slider::new(&mut config.jpg_quality, 1..=100));
        ui.end_row();
        ui.label("WebP quality");
        ui.add(egui::Slider::new(&mut config.webp_quality, 1..=100));
        ui.end_row();
        let mut resize = config.resize_max > 0;
        if ui.checkbox(&mut resize, "Resize to fit").changed() {
            config.resize_max = if resize { 1920 } else { 0 };
        }
        if resize {
            // Only shown when on: DragValue would clamp the "off" value 0 up to 16.
            ui.add(egui::DragValue::new(&mut config.resize_max).range(16..=16384).suffix(" px"));
        }
        ui.end_row();
    });
    ui.add_space(8.0);
    ui.weak("Resize only shrinks images, keeping their proportions.");
}

fn about(ui: &mut egui::Ui) {
    ui.heading("Flipit");
    ui.label(format!("Version {}", env!("CARGO_PKG_VERSION")));
    ui.label("Made by Feras Hania");
    ui.label("© 2026 Feras Hania. Free to use; source-available, not open source.");
    if ui.link(GITHUB).clicked() {
        win::open_url(GITHUB);
    }
    ui.add_space(10.0);
    ui.strong("Open-source libraries");
    egui::ScrollArea::vertical().show(ui, |ui| {
        egui::Grid::new("libs").num_columns(2).striped(true).show(ui, |ui| {
            for (name, license) in LIBRARIES {
                ui.label(*name);
                ui.label(*license);
                ui.end_row();
            }
        });
        egui::CollapsingHeader::new("libwebp license").show(ui, |ui| ui.monospace(LIBWEBP_LICENSE));
    });
}
