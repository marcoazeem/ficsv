#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod analysis;
mod app;
mod commands;
mod doc;
mod formats;
mod grid;
mod jobs;
mod menus;
#[cfg(target_os = "macos")]
mod native_menu;
mod query;
mod rtl;
mod settings;
mod table;
mod transforms;
mod ui_kit;
mod updater;
mod whats_new;
mod window;
#[cfg(test)]
mod tests;

fn main() -> eframe::Result {
    let window::Launch { frame, files } = window::parse_args(std::env::args_os().skip(1));
    const MIN_SIZE: [f32; 2] = [520.0, 320.0];
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(app::APP_NAME)
        // Wayland/X11 app id: matches ficsv.desktop so the dock shows the right icon.
        .with_app_id("ficsv")
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size(MIN_SIZE)
        .with_drag_and_drop(true)
        .with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon/icon-256.png")).unwrap_or_default());
    // A window opened from another one says where it goes.
    if let Some([x, y, w, h]) = frame {
        viewport = viewport.with_position([x, y]).with_inner_size([w.max(MIN_SIZE[0]), h.max(MIN_SIZE[1])]);
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native(app::APP_NAME, options, Box::new(move |cc| Ok(Box::new(app::App::new(cc, files)))))
}
