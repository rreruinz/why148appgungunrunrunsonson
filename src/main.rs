#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod engine;
mod fps;
mod input;
mod sound;
mod theme;
mod toast;
mod ui;

use eframe::egui;
use std::sync::Arc;

fn main() -> eframe::Result<()> {
    // a second copy would double every click
    if !input::single_instance() {
        return Ok(());
    }
    input::init_timer();
    sound::init();

    let shared = Arc::new(config::Shared::new());
    engine::spawn(shared.clone());
    fps::spawn(shared.clone());

    let icon = image::load_from_memory(include_bytes!("../assets/app-icon.png"))
        .map(|i| {
            let i = i.to_rgba8();
            egui::IconData { width: i.width(), height: i.height(), rgba: i.into_raw() }
        })
        .ok();

    let mut vp = egui::ViewportBuilder::default()
        .with_title("Why148")
        .with_inner_size([460.0, 720.0])
        .with_resizable(false)
        .with_decorations(false) // custom title bar
        .with_transparent(true); // rounded corners
    if let Some(i) = icon {
        vp = vp.with_icon(Arc::new(i));
    }

    let options = eframe::NativeOptions { viewport: vp, centered: true, ..Default::default() };
    eframe::run_native(
        "Why148",
        options,
        Box::new(move |cc| {
            let app = ui::App::new(cc, shared.clone());
            // Linux preview only: WHY148_DEMO=1 shows the running state and a toast
            #[cfg(not(windows))]
            if std::env::var("WHY148_DEMO").is_ok() {
                {
                    let mut c = shared.cfg.lock().unwrap();
                    c.main_key = Some(0x46);
                    c.slots = [Some(1), Some(2), Some(3)];
                }
                shared.set_running(true);
                shared.current.store(2, std::sync::atomic::Ordering::Relaxed);
                shared.clicks.store(1284, std::sync::atomic::Ordering::Relaxed);
            }
            Ok(Box::new(app))
        }),
    )
}
