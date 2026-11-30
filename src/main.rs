#![forbid(unsafe_code)]

#[macro_use]
mod i18n;

mod demo;
mod devices;
mod disks;
mod events;
mod overview;
mod perf;
mod sched;
mod services;
mod shares;
mod theme;
mod ui;
mod users;
mod util;

/// GNOME (and a few others) do not draw title bars for Wayland apps that don't use GTK/Qt,
/// so a plain Wayland window gets a minimal fallback bar without the theme and without
/// double-click to maximize. Running through XWayland there gives the real desktop title bar.
/// `WINPAN_WAYLAND=1` keeps native Wayland anyway.
fn prefer_x11() -> bool {
    let env = |k: &str| std::env::var(k).unwrap_or_default();
    if env("WINPAN_WAYLAND") == "1"
        || env("WAYLAND_DISPLAY").is_empty()
        || env("DISPLAY").is_empty()
    {
        return false;
    }
    let desktop = format!(
        "{}:{}",
        env("XDG_CURRENT_DESKTOP"),
        env("XDG_SESSION_DESKTOP")
    )
    .to_lowercase();
    [
        "gnome", "ubuntu", "unity", "pantheon", "budgie", "cosmic", "zorin", "pop",
    ]
    .iter()
    .any(|d| desktop.contains(d))
}

fn main() -> eframe::Result {
    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(tr!("Computer Management"))
            .with_app_id("winpan")
            .with_inner_size([1240.0, 780.0])
            .with_min_inner_size([820.0, 520.0])
            .with_icon(theme::app_icon()),
        ..Default::default()
    };
    if prefer_x11() {
        options.event_loop_builder = Some(Box::new(|builder| {
            use winit::platform::x11::EventLoopBuilderExtX11;
            builder.with_x11();
        }));
    }
    eframe::run_native(
        tr!("Computer Management"),
        options,
        Box::new(|cc| Ok(Box::new(ui::WinPanApp::new(cc)))),
    )
}
