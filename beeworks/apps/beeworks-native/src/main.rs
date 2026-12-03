#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod machine_worker;
mod theme;
mod tools;
mod ui;
mod ui_state;

use app::BeeWorksNativeApp;
use eframe::egui;

fn load_window_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../../beeworks-desktop/src-tauri/icons/128x128.png");
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

fn main() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("BeeWorks — CAD/CAM & Controladora Laser LC-980S")
        .with_inner_size([1420.0, 880.0])
        .with_min_inner_size([1024.0, 660.0])
        .with_maximized(true);

    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "BeeWorks",
        options,
        Box::new(|cc| Ok(Box::new(BeeWorksNativeApp::new(cc)))),
    )
}
