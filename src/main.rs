#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod config;
mod icons;
mod paths;
mod process_ctrl;
mod theme;
mod ui;
mod updater;
mod ytdlp;

use crate::app::YtMpegApp;
use crate::icons::load_window_icon_data;

fn main() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("YT-DLP & FFmpeg GUI Studio")
        .with_inner_size([1140.0, 780.0])
        .with_min_inner_size([920.0, 640.0]);

    if let Some(icon) = load_window_icon_data() {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "yt-mpeg-gui",
        options,
        Box::new(|cc| Ok(Box::new(YtMpegApp::new(cc)))),
    )
}
