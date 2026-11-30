#![forbid(unsafe_code)]

mod app;
mod demo;
mod devices;
mod disks;
mod events;
mod overview;
mod services;
mod theme;
mod util;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Gestione computer")
            .with_app_id("winpan")
            .with_inner_size([1200.0, 760.0])
            .with_min_inner_size([800.0, 500.0])
            .with_icon(theme::app_icon()),
        ..Default::default()
    };
    eframe::run_native(
        "Gestione computer",
        options,
        Box::new(|cc| Ok(Box::new(app::WinPanApp::new(cc)))),
    )
}
