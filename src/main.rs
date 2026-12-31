#![cfg_attr(windows, windows_subsystem = "windows")]
mod app;
mod canvas;
mod codegen;
mod eaproj;
mod kinds;
mod layout;
mod model;
mod panels;
mod report;
mod reverse;
mod route;
mod sample;
mod scene;
mod shapes;
mod shapes2;
mod script;
mod calc;
mod db;
mod schema;
mod transform;
mod publish;
mod mcp;
mod team;
mod ribbon;
mod tools;
mod sim;
mod spider;
#[cfg(test)]
mod tests;
mod ui;
mod views;
mod xmi;

use std::path::PathBuf;

fn main() -> eframe::Result {
    let mut args = std::env::args_os().skip(1);
    let (mut shot, mut view, mut file) = (None, None, None);
    let mut ai = false;
    while let Some(a) = args.next() {
        match a.to_str() {
            Some("--screenshot") => shot = args.next().map(PathBuf::from),
            // Elige la pantalla de una captura; solo sirve para revisar la aplicación.
            Some("--view") => view = args.next().and_then(|v| v.into_string().ok()),
            // Un asistente de IA usa el programa así, sin ventana.
            Some("--mcp") => ai = true,
            Some(s) if s.starts_with("--") => {}
            _ => file = Some(PathBuf::from(a)),
        }
    }
    if ai { mcp::Server::new(file.or_else(app::last_project)).serve(); return Ok(()) }
    let i = spider::draw(spider::Part::Spider, 256, false);
    let icon = egui::IconData { width: i.width(), height: i.height(), rgba: i.into_raw() };
    let mut vp = egui::ViewportBuilder::default().with_title("Diagramer").with_inner_size([1440.0, 880.0]).with_min_inner_size([900.0, 560.0]).with_icon(icon);
    if shot.is_some() {
        vp = vp.with_active(false);
        if cfg!(windows) { vp = vp.with_window_level(egui::WindowLevel::AlwaysOnBottom) }
    }
    #[allow(unused_mut)]
    let mut opt = eframe::NativeOptions { viewport: vp, centered: true, ..Default::default() };
    #[cfg(target_os = "macos")]
    if shot.is_some() {
        opt.event_loop_builder = Some(Box::new(|b| {
            use winit::platform::macos::EventLoopBuilderExtMacOS;
            b.with_activate_ignoring_other_apps(false);
        }));
    }
    eframe::run_native("Diagramer", opt, Box::new(move |cc| Ok(Box::new(app::App::new(&cc.egui_ctx, shot, view, file)))))
}
