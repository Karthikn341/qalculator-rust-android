//! Qalculate! for Android — native Rust rebuild (egui UI + libqalculate engine).

pub mod actions;
pub mod app;
pub mod engine;
pub mod html;
pub mod keypads;
pub mod settings;
pub mod state;

#[cfg(target_os = "android")]
use std::path::PathBuf;

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "C" fn android_main(app: android_activity::AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default()
            .with_tag("qalculate-rs")
            .with_max_level(log::LevelFilter::Info),
    );
    log::info!("android_main started");

    let storage_path = app
        .internal_data_path()
        .map(|p| p.join("state.json"));

    let options = eframe::NativeOptions {
        android_app: Some(app),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };

    let result = eframe::run_native(
        "Qalculate!",
        options,
        Box::new(move |cc| {
            Ok(Box::new(app::QalculateApp::new(cc, storage_path)))
        }),
    );

    if let Err(err) = result {
        log::error!("eframe exited with error: {err}");
    }
}
