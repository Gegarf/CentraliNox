#![cfg_attr(
    all(windows, target_pointer_width = "64", not(debug_assertions)),
    windows_subsystem = "windows"
)]
#![cfg_attr(not(all(windows, target_pointer_width = "64")), allow(dead_code))]

#[cfg(all(windows, target_pointer_width = "64"))]
mod app;
mod files;
mod registry;
mod update;

#[cfg(all(windows, target_pointer_width = "64"))]
use eframe::egui;

#[cfg(all(windows, target_pointer_width = "64"))]
fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([900.0, 600.0])
            .with_min_inner_size([900.0, 600.0])
            .with_title("CentraliNox"),
        ..Default::default()
    };
    eframe::run_native(
        "CentraliNox",
        options,
        Box::new(|_| {
            let mut application = app::NoxturnalApp::default();
            application.check_for_updates();
            Ok(Box::new(application))
        }),
    )
}

#[cfg(not(all(windows, target_pointer_width = "64")))]
fn main() {
    eprintln!("CentraliNox est uniquement disponible sous Windows 64 bits.");
}
