#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

mod app;
mod model;
mod power;
mod sampler;
mod settings;
mod tray;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let settings = settings::Settings::load();
    let shared = sampler::Shared::new(&settings);
    sampler::spawn(shared.clone());

    let (tx, rx) = std::sync::mpsc::channel();
    let start_hidden = settings.start_hidden;

    let viewport = egui::ViewportBuilder::default()
        .with_title("PowerWatch")
        .with_inner_size([560.0, 620.0])
        .with_min_inner_size([460.0, 320.0])
        .with_visible(!start_hidden);

    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native(
        "PowerWatch",
        options,
        Box::new(move |cc| {
            let ctx = cc.egui_ctx.clone();
            // A sample finishing (or a tray click) wakes the UI for exactly one frame; nothing else repaints.
            let waker = {
                let ctx = ctx.clone();
                move || ctx.request_repaint()
            };
            shared.set_waker(waker.clone());
            let tray = tray::Tray::new(tx, waker);
            let mut app = app::App::new(shared, settings, tray, rx);
            if let Some(arg) = std::env::args().skip(1).find(|a| a.starts_with("--advanced")) {
                app.open_advanced(arg.strip_prefix("--advanced=").unwrap_or(""));
            }
            Ok(Box::new(app))
        }),
    )
}
