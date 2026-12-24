#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod model;
mod slicer;
mod textures;

use app::SouvenirApp;
use eframe::egui;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const APP_TITLE: &str = "Dota 2 Midway of Madness Souvenir Tracker";
const APP_ICON_PNG: &[u8] = include_bytes!("../assets/app_icon.png");

fn load_window_icon() -> Option<egui::IconData> {
    let img = image::load_from_memory(APP_ICON_PNG).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

fn app_data_dir() -> PathBuf {
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let dir = PathBuf::from(local).join("Dota2MidwaySouvenirTracker");
        let _ = fs::create_dir_all(&dir);
        return dir;
    }
    PathBuf::from(".")
}

fn main() -> eframe::Result<()> {
    let data_dir = app_data_dir();
    let save_path = data_dir.join("souvenirs.json");
    let history_path = data_dir.join("history.json");
    let window_cfg_path = data_dir.join("window_config.json");

    // If running inside the dev repo, keep sliced icons up to date.
    let source_jpg = Path::new("assets/image_5ca7ba.jpg");
    if source_jpg.exists() {
        let _ = slicer::ensure_sliced_icons(source_jpg, Path::new("assets/icons"));
    }

    let souvenirs = model::load_or_init_souvenirs(&save_path)
        .expect("Failed to load or initialize souvenirs.json");
    let initial_cfg = model::load_window_config(&window_cfg_path);

    let mut viewport = egui::ViewportBuilder::default()
        .with_title(APP_TITLE)
        .with_min_inner_size([400.0, 360.0]);

    let mut centered = false;
    if let Some(cfg) = initial_cfg {
        viewport = viewport
            .with_position([cfg.x, cfg.y])
            .with_inner_size([cfg.width, cfg.height]);
    } else {
        viewport = viewport.with_inner_size([510.0, 690.0]);
        centered = true;
    }

    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        centered,
        ..Default::default()
    };

    eframe::run_native(
        APP_TITLE,
        options,
        Box::new(move |_cc| {
            Ok(Box::new(SouvenirApp::new(
                souvenirs,
                save_path,
                history_path,
                window_cfg_path,
                initial_cfg,
            )))
        }),
    )
}
