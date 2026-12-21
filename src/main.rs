#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod engine;
mod input;
mod ui;

use eframe::egui;
use std::sync::Arc;

fn main() -> eframe::Result<()> {
    // 1 ms timer resolution so the click speed is accurate.
    unsafe {
        windows_sys::Win32::Media::timeBeginPeriod(1);
    }

    let shared = Arc::new(config::Shared::new());
    engine::spawn(shared.clone());

    let icon = image::load_from_memory(include_bytes!("../assets/app-icon.png"))
        .map(|i| {
            let i = i.to_rgba8();
            egui::IconData { width: i.width(), height: i.height(), rgba: i.into_raw() }
        })
        .ok();

    let mut vp = egui::ViewportBuilder::default()
        .with_title("Why148")
        .with_inner_size([460.0, 640.0])
        .with_resizable(false)
        .with_decorations(false); // custom title bar
    if let Some(i) = icon {
        vp = vp.with_icon(Arc::new(i));
    }

    let options = eframe::NativeOptions { viewport: vp, centered: true, ..Default::default() };
    eframe::run_native(
        "Why148",
        options,
        Box::new(move |cc| Ok(Box::new(ui::App::new(cc, shared)))),
    )
}
