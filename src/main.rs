#![forbid(unsafe_code)]

#[macro_use]
mod i18n;

mod demo;
mod devices;
mod disks;
mod events;
mod install;
mod menus;
mod overview;
mod perf;
mod sched;
mod services;
mod shares;
mod theme;
mod ui;
mod users;
mod util;

/// Native Wayland by default. On GNOME this gives a built-in Adwaita-style title bar (with
/// double-click to maximize) instead of the desktop's own, but running through XWayland
/// makes the window flicker with some graphics drivers. `WINPAN_X11=1` uses XWayland anyway.
fn prefer_x11() -> bool {
    let env = |k: &str| std::env::var(k).unwrap_or_default();
    env("WINPAN_X11") == "1" && !env("DISPLAY").is_empty()
}

fn main() -> eframe::Result {
    i18n::set(i18n::detect());
    if install::handle_args() {
        return Ok(());
    }
    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(ui::window_title())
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
        "WinPan",
        options,
        Box::new(|cc| Ok(Box::new(ui::WinPanApp::new(cc)))),
    )
}
