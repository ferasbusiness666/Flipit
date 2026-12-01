//! "More options…" form and the progress window.

use crate::config::Config;
use crate::convert::{Format, Job};
use eframe::egui;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::time::Duration;

/// Progress bar until the job is done, then the window closes itself.
/// Closing it early is fine: the conversion keeps running and the toast still comes.
pub fn progress(job: &Job) {
    let (done, total, label) = (job.done.clone(), job.total, job.opts.format.label());
    super::run("Flipit", [380.0, 90.0], move |ui| {
        egui::CentralPanel::default().show(ui, |ui| progress_ui(ui, done.load(Ordering::Relaxed), total, label));
    });
}

fn progress_ui(ui: &mut egui::Ui, done: usize, total: usize, label: &str) {
    ui.label(format!("Converting to {label}… {done} of {total}"));
    ui.add(egui::ProgressBar::new(done as f32 / total.max(1) as f32).show_percentage());
    if done >= total {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
    }
    ui.ctx().request_repaint_after(Duration::from_millis(50));
}

/// Settings for this batch only. Returns the started job, or None if cancelled.
pub fn more_options(files: Vec<PathBuf>, config: &Config) -> Option<Job> {
    let first = config.menu.first().copied().unwrap_or(Format::Png);
    let mut opts = config.options(first);
    let mut resize = opts.resize_max > 0;
    let mut resize_px = if resize { opts.resize_max } else { 1920 };
    let mut out_dir = config.output_dir.clone();
    let count = files.len();
    let config = config.clone();
    let mut files = Some(files);
    let job: Rc<RefCell<Option<Job>>> = Rc::default();
    let job_in_ui = job.clone();

    let opened = super::run("Flipit – More options", [400.0, 290.0], move |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            if let Some(job) = &*job_in_ui.borrow() {
                return progress_ui(ui, job.done.load(Ordering::Relaxed), job.total, job.opts.format.label());
            }
            ui.heading(format!("Convert {count} file{}", if count == 1 { "" } else { "s" }));
            ui.add_space(6.0);
            egui::Grid::new("form").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                ui.label("Format");
                let before = opts.format;
                egui::ComboBox::from_id_salt("format").selected_text(opts.format.label()).show_ui(ui, |ui| {
                    for f in Format::ALL {
                        ui.selectable_value(&mut opts.format, f, f.label());
                    }
                });
                if opts.format != before {
                    opts.quality = config.options(opts.format).quality; // that format's default
                }
                ui.end_row();

                ui.label("Quality");
                ui.add_enabled(opts.format.lossy(), egui::Slider::new(&mut opts.quality, 1..=100));
                ui.end_row();

                ui.checkbox(&mut resize, "Resize to fit");
                ui.add_enabled(resize, egui::DragValue::new(&mut resize_px).range(16..=16384).suffix(" px"));
                ui.end_row();

                ui.label("Save to");
                ui.horizontal(|ui| {
                    let label = if out_dir.is_empty() { "Same folder" } else { out_dir.as_str() };
                    ui.label(label).on_hover_text(label);
                    if ui.button("Choose…").clicked() {
                        out_dir = super::pick_folder().unwrap_or(out_dir.clone());
                    }
                    if !out_dir.is_empty() && ui.button("Reset").clicked() {
                        out_dir.clear();
                    }
                });
                ui.end_row();
            });
            ui.checkbox(&mut opts.delete_original, "Move originals to the Recycle Bin");
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Convert").clicked() {
                    opts.resize_max = if resize { resize_px } else { 0 };
                    opts.out_dir = (!out_dir.is_empty()).then(|| PathBuf::from(&out_dir));
                    *job_in_ui.borrow_mut() = Some(Job::start(files.take().unwrap_or_default(), opts.clone()));
                }
                if ui.button("Cancel").clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
        });
    });
    if !opened {
        crate::win::error_box("Flipit couldn't open its window (needs an OpenGL 2 graphics driver).");
    }
    job.take()
}
