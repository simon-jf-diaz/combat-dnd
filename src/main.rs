#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod model;
mod storage;
mod updater;

use eframe::egui;

fn main() -> eframe::Result {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
        .expect("icône PNG valide");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Combat D&D")
            .with_app_id("combat-dnd")
            .with_icon(icon)
            .with_inner_size([960.0, 700.0])
            .with_min_inner_size([640.0, 400.0]),
        ..Default::default()
    };
    // Un autre fichier de sauvegarde peut être donné en argument.
    let path = std::env::args_os()
        .nth(1)
        .map_or_else(storage::default_path, Into::into);
    eframe::run_native(
        "combat-dnd",
        options,
        Box::new(|cc| {
            cc.egui_ctx.set_theme(egui::Theme::Dark);
            let app = app::App::new(path);
            app.updater.start(&cc.egui_ctx);
            Ok(Box::new(app))
        }),
    )
}
