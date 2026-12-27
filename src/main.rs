#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod catalog;
mod config;
mod grid;
mod icons;
mod kits;
mod link;
mod mods;
mod monster_pictures;
mod session;
mod steam;
mod tabs;
mod update;
mod world;

use std::fs::TryLockError;

/// All that a second Commander shows.
struct AlreadyOpen;

impl eframe::App for AlreadyOpen {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(20.0);
                ui.label("Commander is already open in another window.");
                ui.add_space(10.0);
                if ui.button("Close").clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
        });
    }
}

fn main() -> eframe::Result<()> {
    let folder = config::folder();
    if let Some(folder) = &folder {
        sas_ui::install_crash_log(folder.clone(), format!("Commander {}", mods::VERSION));
    }
    let lock = folder.as_deref().map(config::lock);
    if matches!(lock, Some(Err(TryLockError::WouldBlock))) {
        return eframe::run_native("Commander", options([360.0, 110.0]), Box::new(|_| Ok(Box::new(AlreadyOpen))));
    }
    let result = eframe::run_native("Commander", options([1280.0, 860.0]), Box::new(|cc| Ok(Box::new(app::CommanderApp::new(cc)))));
    // After an update the new version starts here, and it needs the lock.
    drop(lock);
    sas_ui::restart_if_asked();
    result
}

fn options(size: [f32; 2]) -> eframe::NativeOptions {
    eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(format!("Commander (v{})", mods::VERSION))
            .with_inner_size(size)
            .with_min_inner_size([size[0].min(800.0), size[1].min(500.0)]),
        renderer: if std::env::var("SAS_GL").is_ok() {
            eframe::Renderer::Glow
        } else {
            eframe::Renderer::Wgpu
        },
        ..Default::default()
    }
}
