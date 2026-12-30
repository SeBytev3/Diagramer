//! Aspecto general: letras, colores, iconos y botones propios.
use crate::kinds::{self, End, Shape};
use crate::scene::{BOLD, ITALIC};
use egui::{pos2, vec2, Align2, Color32, FontFamily, FontId, Painter, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq)]
pub struct Pal {
    pub bar: Color32, pub panel: Color32, pub ribbon: Color32, pub card: Color32, pub line: Color32, pub text: Color32, pub soft: Color32,
    pub accent: Color32, pub tint: Color32, pub hover: Color32, pub canvas: Color32, pub grid: Color32,
    pub bar_text: Color32, pub bar_hover: Color32, pub tabs: Color32, pub cap: Color32,
    /// Fondo de los botones principales (con texto blanco) y marca de lo elegido en el lienzo.
    pub primary: Color32, pub pick: Color32,
    /// Fondo de la araña negra en el encabezado.
    pub tile: Color32,
    /// Iconos de la cinta de un solo color.
    pub mono: bool,
}
/// Los colores que se pueden elegir: nombre, icono y descripción.
pub const STYLES: [(&str, &str, &str); 3] = [("Ámbar", "honey-pot", "Color: tonos crema y naranja"), ("Cielo", "cloud", "Color: azul claro con iconos de colores"), ("Jade", "leaf", "Color: verdes suaves con iconos de colores")];
/// Las distribuciones de la ventana: nombre, icono y descripción.
pub const LAYOUTS: [(&str, &str, &str); 2] = [("Compacta", "browser", "Distribución: guardar, deshacer y las pestañas en una sola fila"), ("Amplia", "table-rows", "Distribución: accesos rápidos arriba, pestañas debajo y título en cada panel")];
/// Anota la distribución elegida para los controles que solo reciben la ventana.
pub fn set_layout(ctx: &egui::Context, i: usize) { ctx.data_mut(|d| d.insert_temp(egui::Id::unique("distribución"), i)); }
pub fn compact(ui: &Ui) -> bool { ui.data(|d| d.get_temp::<usize>(egui::Id::unique("distribución"))).unwrap_or(0) == 0 }
const fn c(r: u8, g: u8, b: u8) -> Color32 { Color32::from_rgb(r, g, b) }
const AMBER_LIGHT: Pal = Pal {
    bar: c(38, 38, 42), panel: c(246, 244, 239), ribbon: c(252, 251, 248), card: c(255, 255, 255), line: c(221, 216, 205), text: c(38, 38, 42), soft: c(112, 107, 99),
    accent: c(176, 98, 20), tint: c(250, 232, 208), hover: c(238, 233, 222), canvas: c(255, 255, 255), grid: c(228, 224, 215),
    bar_text: c(250, 246, 238), bar_hover: c(66, 66, 71), tabs: c(238, 234, 225), cap: c(235, 229, 217), primary: c(160, 88, 16), pick: c(196, 116, 28), tile: c(236, 224, 202), mono: true,
};
const AMBER_DARK: Pal = Pal {
    bar: c(24, 24, 27), panel: c(42, 42, 46), ribbon: c(50, 50, 55), card: c(34, 34, 38), line: c(72, 71, 74), text: c(238, 234, 226), soft: c(170, 164, 154),
    accent: c(236, 162, 84), tint: c(92, 66, 38), hover: c(64, 63, 67), canvas: c(233, 230, 223), grid: c(210, 205, 195),
    bar_text: c(250, 246, 238), bar_hover: c(54, 54, 59), tabs: c(35, 35, 39), cap: c(56, 55, 59), primary: c(160, 88, 16), pick: c(196, 116, 28), tile: c(236, 224, 202), mono: true,
};
const SKY_LIGHT: Pal = Pal {
    bar: c(214, 226, 240), panel: c(246, 248, 251), ribbon: c(252, 253, 255), card: c(255, 255, 255), line: c(204, 213, 224), text: c(30, 38, 50), soft: c(92, 104, 120),
    accent: c(32, 97, 159), tint: c(205, 226, 247), hover: c(228, 237, 247), canvas: c(255, 255, 255), grid: c(222, 228, 236),
    bar_text: c(28, 44, 66), bar_hover: c(190, 209, 231), tabs: c(232, 239, 248), cap: c(222, 232, 244), primary: c(32, 97, 159), pick: c(32, 97, 159), tile: c(142, 192, 242), mono: false,
};
const SKY_DARK: Pal = Pal {
    bar: c(22, 27, 34), panel: c(37, 42, 50), ribbon: c(44, 50, 59), card: c(28, 32, 39), line: c(66, 75, 88), text: c(230, 235, 242), soft: c(160, 171, 186),
    accent: c(116, 178, 240), tint: c(38, 74, 112), hover: c(55, 64, 77), canvas: c(228, 232, 238), grid: c(202, 209, 219),
    bar_text: c(226, 232, 240), bar_hover: c(48, 58, 72), tabs: c(31, 37, 45), cap: c(50, 59, 72), primary: c(32, 97, 159), pick: c(32, 97, 159), tile: c(255, 255, 255), mono: false,
};
const JADE_LIGHT: Pal = Pal {
    bar: c(22, 72, 60), panel: c(243, 248, 245), ribbon: c(251, 253, 252), card: c(255, 255, 255), line: c(203, 219, 211), text: c(26, 40, 35), soft: c(86, 104, 96),
    accent: c(14, 108, 82), tint: c(202, 234, 220), hover: c(226, 240, 234), canvas: c(255, 255, 255), grid: c(218, 229, 223),
    bar_text: c(238, 249, 244), bar_hover: c(46, 100, 86), tabs: c(231, 241, 236), cap: c(217, 233, 225), primary: c(14, 108, 82), pick: c(16, 124, 94), tile: c(228, 243, 235), mono: false,
};
const JADE_DARK: Pal = Pal {
    bar: c(16, 26, 23), panel: c(33, 43, 40), ribbon: c(40, 52, 48), card: c(24, 32, 30), line: c(61, 78, 72), text: c(228, 238, 233), soft: c(156, 176, 167),
    accent: c(108, 210, 170), tint: c(28, 82, 65), hover: c(50, 64, 59), canvas: c(226, 234, 230), grid: c(200, 212, 206),
    bar_text: c(228, 242, 235), bar_hover: c(40, 58, 52), tabs: c(28, 37, 34), cap: c(46, 60, 55), primary: c(16, 110, 84), pick: c(16, 118, 90), tile: c(228, 243, 235), mono: false,
};
fn palette(style: usize, dark: bool) -> Pal {
    let (light, night) = [(AMBER_LIGHT, AMBER_DARK), (SKY_LIGHT, SKY_DARK), (JADE_LIGHT, JADE_DARK)][style.min(2)];
    if dark { night } else { light }
}
/// Colores en uso; se reconocen por el fondo de los paneles.
pub fn pal(ui: &Ui) -> Pal {
    let v = ui.visuals();
    (1..STYLES.len()).map(|i| palette(i, v.dark_mode)).find(|p| p.panel == v.panel_fill).unwrap_or(palette(0, v.dark_mode))
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut f = egui::FontDefinitions::default();
    let base = f.families[&FontFamily::Proportional].clone();
    let mono = f.families[&FontFamily::Monospace].clone();
    let mut load = |name: &str, files: &[&str]| -> bool {
        for file in files {
            if let Ok(b) = std::fs::read(format!("C:\\Windows\\Fonts\\{file}")) {
                f.font_data.insert(name.into(), Arc::new(egui::FontData::from_owned(b)));
                return true;
            }
        }
        false
    };
    let has = [load("ui", &["segoeui.ttf"]), load("ui-bold", &["seguisb.ttf", "segoeuib.ttf"]), load("ui-italic", &["segoeuii.ttf"]), load("ui-mono", &["CascadiaMono.ttf", "consola.ttf"]), load("ui-sym", &["seguisym.ttf"])];
    let chain = |first: &str, ok: bool, rest: &[String]| {
        let mut v = vec![];
        if ok { v.push(first.to_string()) }
        if has[0] && first != "ui" { v.push("ui".into()) }
        v.extend(rest.iter().cloned());
        if has[4] { v.push("ui-sym".into()) }
        v
    };
    f.families.insert(FontFamily::Proportional, chain("ui", has[0], &base));
    f.families.insert(FontFamily::Name(BOLD.into()), chain("ui-bold", has[1], &base));
    f.families.insert(FontFamily::Name(ITALIC.into()), chain("ui-italic", has[2], &base));
    f.families.insert(FontFamily::Monospace, chain("ui-mono", has[3], &mono));
    ctx.set_fonts(f);
}

pub fn apply_theme(ctx: &egui::Context, style: usize, dark: bool) {
    let p = palette(style, dark);
    // La barra de Windows acompaña al modo elegido.
    ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(if dark { egui::SystemTheme::Dark } else { egui::SystemTheme::Light }));
    ctx.set_theme(if dark { egui::ThemePreference::Dark } else { egui::ThemePreference::Light });
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = p.panel;
    v.window_fill = p.ribbon;
    v.window_stroke = Stroke::new(1.0, p.line);
    v.extreme_bg_color = p.card;
    v.faint_bg_color = p.hover.gamma_multiply(0.55);
    v.override_text_color = Some(p.text);
    v.weak_text_color = Some(p.soft);
    v.hyperlink_color = p.accent;
    v.selection.bg_fill = p.tint;
    v.selection.stroke = Stroke::new(1.0, p.accent);
    v.window_corner_radius = 8.into();
    v.menu_corner_radius = 6.into();
    v.window_shadow = egui::Shadow { offset: [0, 6], blur: 22, spread: 0, color: Color32::from_black_alpha(46) };
    v.popup_shadow = egui::Shadow { offset: [0, 3], blur: 12, spread: 0, color: Color32::from_black_alpha(36) };
    let w = &mut v.widgets;
    w.noninteractive.bg_stroke = Stroke::new(1.0, p.line);
    w.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    for (s, bg, line) in [(&mut w.inactive, p.card, p.line), (&mut w.hovered, p.hover, p.soft), (&mut w.active, p.tint, p.accent), (&mut w.open, p.hover, p.line)] {
        s.bg_fill = bg;
        s.weak_bg_fill = bg;
        s.bg_stroke = Stroke::new(1.0, line);
        s.fg_stroke = Stroke::new(1.0, p.text);
        s.corner_radius = 4.into();
        s.expansion = 0.0;
    }
    ctx.set_visuals(v);
    ctx.all_styles_mut(|s| {
        use egui::TextStyle::*;
        s.text_styles = [(Small, 11.0, FontFamily::Proportional), (Body, 13.0, FontFamily::Proportional), (Button, 13.0, FontFamily::Proportional), (Heading, 17.0, FontFamily::Name(BOLD.into())), (Monospace, 12.5, FontFamily::Monospace)]
            .into_iter().map(|(t, z, f)| (t, FontId::new(z, f))).collect();
        s.spacing.item_spacing = vec2(6.0, 5.0);
        s.spacing.button_padding = vec2(9.0, 4.0);
        s.spacing.interact_size.y = 25.0;
        s.spacing.scroll = egui::style::ScrollStyle::solid();
        s.spacing.scroll.bar_width = 9.0;
    });
}

pub fn bold(size: f32) -> FontId { FontId::new(size, FontFamily::Name(BOLD.into())) }
pub fn strong(t: impl Into<String>) -> egui::RichText { egui::RichText::new(t).font(bold(13.0)) }

/// Guarda dónde quedó un control para que las pruebas lo encuentren por su nombre.
pub fn mark(_ui: &Ui, _name: &str, _r: Rect) {
    #[cfg(test)]
    _ui.data_mut(|d| d.insert_temp(egui::Id::unique(("marca", _name.to_string())), _r));
}
/// Color del icono según lo que representa, para distinguir las órdenes de un vistazo.
fn hue(icon: &str, p: &Pal, on: bool) -> Color32 {
    if p.mono { return if on { p.accent } else { p.text } }
    let has = |v: &[&str]| v.iter().any(|x| icon.starts_with(x));
    let (r, g, b) = if has(&["trash", "stop", "file-pdf", "flag", "scissors", "bug"]) { (196, 64, 52) }
        else if has(&["play", "circle-check", "forward", "flask", "file-csv", "file-spread", "list-check", "file-plus", "plus", "pause", "leaf"]) { (46, 134, 78) }
        else if has(&["folder", "star", "lightbulb", "palette", "paste", "tags", "house", "hammer", "toolbox", "lock", "sun", "honey"]) { (206, 134, 22) }
        else if has(&["robot", "puzzle", "wand", "scroll", "brackets", "function", "calculator", "scale", "hashtag", "terminal", "moon"]) { (124, 84, 178) }
        else if has(&["database", "table", "plug", "file-xml", "sitemap", "route", "chart", "stopwatch", "square-kanban", "calendar"]) { (20, 134, 142) }
        else { return p.accent };
    // En oscuro el texto es claro y los iconos se aclaran con él.
    if p.text.r() > 128 { Color32::from_rgb(r + (255 - r) / 2, g + (255 - g) / 2, b + (255 - b) / 2) } else { Color32::from_rgb(r, g, b) }
}
/// Botón bajo de la cinta: icono y texto en una línea.
pub fn small_button(ui: &mut Ui, icon: &str, label: &str, tip: &str, on: bool, enabled: bool) -> bool {
    let p = pal(ui);
    let col = if enabled { p.text } else { p.soft.gamma_multiply(0.55) };
    let g = ui.painter().layout_no_wrap(label.into(), FontId::proportional(12.0), col);
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 32.0, 22.6), if enabled { Sense::click() } else { Sense::hover() });
    mark(ui, label, r);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    if on || (enabled && (resp.hovered() || resp.has_focus())) { ui.painter().rect_filled(r.shrink2(vec2(0.0, 0.8)), 3, if on || resp.is_pointer_button_down_on() { p.tint } else { p.hover }); }
    crate::ui::icon(ui.painter(), pos2(r.left() + 13.0, r.center().y), &format!("duo-{icon}"), 14.0, if enabled { hue(icon, &p, on) } else { col });
    ui.painter().galley(pos2(r.left() + 25.0, r.center().y - g.size().y / 2.0), g, col);
    let c = resp.clicked();
    if !tip.is_empty() { resp.on_hover_text(tip); }
    c && enabled
}
/// Franja con el nombre de un panel. Devuelve verdadero si se pidió cerrarlo.
pub fn caption(ui: &mut Ui, title: &str) -> bool {
    let p = pal(ui);
    let compact = compact(ui);
    // En la distribución compacta estos dos paneles empiezan por sus pestañas; se ocultan desde la cinta.
    if compact && matches!(title, "Propiedades" | "Salida") { ui.add_space(6.0); return false }
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), if compact { 27.0 } else { 24.0 }), Sense::hover());
    let r = r.expand2(vec2(8.0, 0.0));
    let pt = ui.painter().with_clip_rect(r);
    if !compact { pt.rect_filled(r, 0, p.cap); }
    pt.text(r.left_center() + vec2(9.0, 0.0), Align2::LEFT_CENTER, title, bold(12.5), if compact { p.soft } else { p.text });
    let x = Rect::from_center_size(pos2(r.right() - 14.0, r.center().y), Vec2::splat(18.0));
    let resp = ui.interact(x, ui.scope_id().with(("cerrar-panel", title)), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Cerrar {title}")));
    if resp.hovered() { pt.rect_filled(x, 3, p.hover); }
    crate::ui::icon(&pt, x.center(), "xmark", 9.0, p.soft);
    resp.on_hover_text("Ocultar este panel").clicked()
}

/// Botón grande de la cinta: icono arriba y texto en una o dos líneas.
pub fn ribbon_button(ui: &mut Ui, icon: &str, label: &str, tip: &str, on: bool, enabled: bool) -> bool {
    let p = pal(ui);
    let words: Vec<&str> = label.split(' ').collect();
    // Se parte en dos líneas por el espacio más equilibrado.
    let lines: Vec<String> = if label.chars().count() <= 9 || words.len() == 1 { vec![label.into()] } else {
        (1..words.len()).map(|i| vec![words[..i].join(" "), words[i..].join(" ")]).min_by_key(|v| v.iter().map(|s| s.chars().count()).max()).unwrap()
    };
    let font = FontId::proportional(11.5);
    let w = lines.iter().map(|l| ui.ctx().fonts_mut(|f| f.layout_no_wrap(l.clone(), font.clone(), p.text).size().x)).fold(0.0, f32::max);
    let (r, resp) = ui.allocate_exact_size(vec2((w + 12.0).max(48.0), 68.0), if enabled { Sense::click() } else { Sense::hover() });
    mark(ui, label, r);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    let pt = ui.painter();
    if on || (enabled && (resp.hovered() || resp.has_focus())) {
        pt.rect_filled(r, 4, if on || resp.is_pointer_button_down_on() { p.tint } else { p.hover });
    }
    let col = if enabled { p.text } else { p.soft.gamma_multiply(0.55) };
    crate::ui::icon(pt, pos2(r.center().x, r.top() + 19.0), &format!("duo-{icon}"), if p.mono { 21.0 } else { 24.0 }, if enabled { hue(icon, &p, on) } else { col });
    for (i, l) in lines.iter().enumerate() {
        pt.text(pos2(r.center().x, r.top() + 43.0 + i as f32 * 14.0), Align2::CENTER_CENTER, l, font.clone(), col);
    }
    let c = resp.clicked();
    if !tip.is_empty() { resp.on_hover_text(tip); }
    c && enabled
}
/// Botón pequeño con icono, para tiras compactas.
pub fn icon_button(ui: &mut Ui, icon: &str, tip: &str, on: bool) -> Response {
    let p = pal(ui);
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(25.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tip));
    if on || resp.hovered() || resp.has_focus() { ui.painter().rect_filled(r, 4, if on { p.tint } else { p.hover }); }
    crate::ui::icon(ui.painter(), r.center(), icon, 14.0, if on { p.accent } else { p.text });
    resp.on_hover_text(tip)
}
pub fn panel_title(ui: &mut Ui, t: &str) {
    ui.add_space(2.0);
    ui.label(egui::RichText::new(t).font(bold(12.5)).color(pal(ui).soft));
}
pub fn combo(ui: &mut Ui, id: impl std::hash::Hash + std::fmt::Debug, val: &mut String, opts: &[&str], width: f32) -> bool {
    let old = val.clone();
    egui::ComboBox::from_id_salt(id).selected_text(val.as_str()).width(width).show_ui(ui, |ui| {
        for o in opts { ui.selectable_value(val, o.to_string(), *o); }
    });
    *val != old
}
pub fn field(ui: &mut Ui, val: &mut String, hint: &str) -> Response {
    ui.add(egui::TextEdit::singleline(val).hint_text(hint.to_string()).desired_width(f32::INFINITY))
}

/// Dibujo pequeño que representa un tipo de elemento.
pub fn mini(p: &Painter, r: Rect, key: &str, line: Color32) {
    let k = kinds::kind(key);
    let f = Color32::from_rgb(k.fill[0], k.fill[1], k.fill[2]);
    let s = Stroke::new(1.0, line);
    let c = r.center();
    let q = r.width() / 2.0;
    let bx = Rect::from_center_size(c, vec2(r.width() - 1.0, r.height() * 0.76));
    match k.shape {
        Shape::Class | Shape::Object | Shape::List => {
            p.rect(bx, 1, f, s, StrokeKind::Middle);
            p.hline(bx.x_range(), bx.top() + bx.height() * 0.36, s);
            if k.shape != Shape::Object { p.hline(bx.x_range(), bx.top() + bx.height() * 0.68, s); }
        }
        Shape::Package => {
            p.rect(Rect::from_min_size(bx.min, vec2(q, 4.0)), 0, f, s, StrokeKind::Middle);
            p.rect(Rect::from_min_max(bx.min + vec2(0.0, 3.5), bx.max), 0, f, s, StrokeKind::Middle);
        }
        Shape::Actor => {
            p.circle(pos2(c.x, r.top() + 3.4), 2.7, f, s);
            p.line_segment([pos2(c.x, r.top() + 6.0), pos2(c.x, r.bottom() - 5.0)], s);
            p.line_segment([pos2(c.x - 4.0, c.y), pos2(c.x + 4.0, c.y)], s);
            p.line_segment([pos2(c.x, r.bottom() - 5.0), pos2(c.x - 3.5, r.bottom())], s);
            p.line_segment([pos2(c.x, r.bottom() - 5.0), pos2(c.x + 3.5, r.bottom())], s);
        }
        Shape::UseCase => { p.add(egui::Shape::Ellipse(egui::epaint::EllipseShape { center: c, radius: vec2(q, q * 0.66), fill: f, stroke: s, angle: 0.0 })); }
        Shape::Diamond | Shape::GwO | Shape::GwPlus | Shape::GwX => {
            p.add(egui::Shape::convex_polygon(vec![pos2(c.x, r.top()), pos2(r.right(), c.y), pos2(c.x, r.bottom()), pos2(r.left(), c.y)], f, s));
            let d = 2.6;
            match k.shape { Shape::GwX => { p.line_segment([c - vec2(d, d), c + vec2(d, d)], s); p.line_segment([c + vec2(-d, d), c + vec2(d, -d)], s); } Shape::GwPlus => { p.line_segment([c - vec2(d, 0.0), c + vec2(d, 0.0)], s); p.line_segment([c - vec2(0.0, d), c + vec2(0.0, d)], s); } Shape::GwO => { p.circle_stroke(c, d, s); } _ => {} }
        }
        Shape::Initial => { p.circle_filled(c, q * 0.6, line); }
        Shape::Final => { p.circle_stroke(c, q * 0.75, s); p.circle_filled(c, q * 0.42, line); }
        Shape::FlowFinal => { p.circle_stroke(c, q * 0.75, s); let d = q * 0.5; p.line_segment([c - vec2(d, d), c + vec2(d, d)], s); p.line_segment([c + vec2(-d, d), c + vec2(d, -d)], s); }
        Shape::EvStart | Shape::EvMid | Shape::EvEnd | Shape::Timer | Shape::Port | Shape::Control | Shape::Entity | Shape::Boundary => {
            p.circle(c, q * 0.75, f, Stroke::new(if k.shape == Shape::EvEnd { 2.2 } else { 1.0 }, line));
            if matches!(k.shape, Shape::EvMid | Shape::Timer) { p.circle_stroke(c, q * 0.48, s); }
            if k.shape == Shape::Entity { p.hline(c.x - q * 0.75..=c.x + q * 0.75, c.y + q * 0.8, s); }
            if k.shape == Shape::Boundary { p.vline(r.left() - 0.5, c.y - 4.0..=c.y + 4.0, s); }
        }
        Shape::Bar => { p.rect_filled(Rect::from_center_size(c, vec2(r.width(), 3.5)), 0, line); }
        Shape::Action | Shape::State | Shape::Topic | Shape::Button => { p.rect(bx, 5, f, s, StrokeKind::Middle); }
        Shape::Note | Shape::Artifact | Shape::Doc => {
            let b = bx.shrink2(vec2(1.0, 0.0));
            p.add(egui::Shape::convex_polygon(vec![b.left_top(), pos2(b.right() - 4.0, b.top()), pos2(b.right(), b.top() + 4.0), b.right_bottom(), b.left_bottom()], f, s));
        }
        Shape::Lifeline => { p.rect(Rect::from_min_size(bx.min, vec2(bx.width(), 6.0)), 1, f, s, StrokeKind::Middle); p.vline(c.x, bx.top() + 6.0..=r.bottom(), s); }
        Shape::Component => {
            p.rect(bx.with_min_x(bx.left() + 3.0), 1, f, s, StrokeKind::Middle);
            for y in [2.5, 7.0] { p.rect(Rect::from_min_size(bx.min + vec2(0.0, y), vec2(6.0, 2.8)), 0, f, s, StrokeKind::Middle); }
        }
        Shape::Node3d => {
            let b = Rect::from_min_max(bx.min + vec2(0.0, 3.0), bx.max - vec2(3.0, 0.0));
            p.add(egui::Shape::convex_polygon(vec![b.left_top(), bx.left_top() + vec2(3.0, 0.0), bx.right_top(), pos2(bx.right(), bx.bottom() - 3.0), b.right_bottom(), b.left_bottom()], f, s));
            p.rect_stroke(b, 0, s, StrokeKind::Middle);
        }
        Shape::Cylinder => { p.rect(bx, 4, f, s, StrokeKind::Middle); p.hline(bx.x_range(), bx.top() + 4.0, s); }
        Shape::Requirement | Shape::Issue => { p.rect(bx, 1, f, s, StrokeKind::Middle); p.rect_filled(Rect::from_min_size(bx.min, vec2(3.5, bx.height())), 0, line); }
        Shape::Frame | Shape::Pool | Shape::Window => { p.rect(bx, 1, f, s, StrokeKind::Middle); p.hline(bx.x_range(), bx.top() + 3.5, s); }
        Shape::Archi => { p.rect(bx, 1, f, s, StrokeKind::Middle); p.circle_stroke(bx.right_top() + vec2(-4.0, 4.0), 1.8, s); }
        Shape::Check => { let b = Rect::from_center_size(c, Vec2::splat(10.0)); p.rect(b, 1, f, s, StrokeKind::Middle); p.line(vec![b.min + vec2(2.0, 5.0), b.min + vec2(4.5, 7.5), b.min + vec2(8.5, 2.5)], s); }
        Shape::Field => { p.rect(Rect::from_center_size(c, vec2(r.width(), 7.0)), 1, f, s, StrokeKind::Middle); p.vline(r.left() + 3.0, c.y - 2.0..=c.y + 2.0, s); }
        Shape::SendSig | Shape::RecvSig => { p.add(egui::Shape::convex_polygon(vec![bx.left_top(), pos2(bx.right() - 4.0, bx.top()), pos2(bx.right(), c.y), pos2(bx.right() - 4.0, bx.bottom()), bx.left_bottom()], f, s)); }
        s => crate::shapes2::mini(p, r, s, f, line),
    }
}
pub fn mini_conn(p: &Painter, r: Rect, key: &str, line: Color32) {
    let k = kinds::conn(key);
    let s = Stroke::new(1.2, line);
    let (a, b) = (r.left_center(), r.right_center());
    if k.dashed { p.extend(egui::Shape::dashed_line(&[a, b], s, 3.0, 2.0)); } else { p.line_segment([a, b], s); }
    let paper = Color32::WHITE;
    for (e, tip, d) in [(k.dst, b, 1.0), (k.src, a, -1.0)] {
        let (x, y) = (tip.x, tip.y);
        match e {
            End::None => {}
            End::Open => { p.line(vec![pos2(x - 5.0 * d, y - 4.0), tip, pos2(x - 5.0 * d, y + 4.0)], s); }
            End::Filled => { p.add(egui::Shape::convex_polygon(vec![pos2(x - 6.0 * d, y - 3.5), tip, pos2(x - 6.0 * d, y + 3.5)], line, s)); }
            End::Triangle => { p.add(egui::Shape::convex_polygon(vec![pos2(x - 7.0 * d, y - 4.5), tip, pos2(x - 7.0 * d, y + 4.5)], paper, s)); }
            End::Diamond | End::FilledDiamond => { p.add(egui::Shape::convex_polygon(vec![tip, pos2(x - 4.0 * d, y - 3.5), pos2(x - 8.0 * d, y), pos2(x - 4.0 * d, y + 3.5)], if e == End::Diamond { paper } else { line }, s)); }
            End::Circle | End::Nested => { p.circle(pos2(x - 3.0 * d, y), 3.0, paper, s); }
            End::Crow => { for o in [-4.0, 4.0] { p.line_segment([pos2(x - 6.0 * d, y), pos2(x, y + o)], s); } }
            End::One => { p.line_segment([pos2(x - 4.0 * d, y - 4.0), pos2(x - 4.0 * d, y + 4.0)], s); }
        }
    }
}
/// Colorea palabras clave, textos y comentarios en la vista de código.
pub fn highlight(ui: &Ui, text: &str, wrap: f32) -> egui::text::LayoutJob {
    const KW: &str = " public private protected class interface enum abstract static void return new throw extends implements import package namespace using virtual override def self from raise pass export const readonly struct impl trait pub fn type func function let var val use mod end begin unit uses implementation constructor property As Class End Sub Function Public Private Inherits Implements CREATE TABLE NOT NULL PRIMARY KEY FOREIGN REFERENCES CONSTRAINT UNIQUE ALTER ADD VIEW SELECT AS FROM DEFAULT int long double boolean bool string String float str ";
    let p = pal(ui);
    let dark = ui.visuals().dark_mode;
    let (kw, st, cm) = if dark { (p.accent, c(160, 200, 140), c(140, 136, 128)) } else { (c(30, 86, 166), c(150, 66, 30), c(84, 122, 84)) };
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = wrap;
    let mut put = |s: &str, col: Color32| job.append(s, 0.0, egui::TextFormat::simple(FontId::monospace(12.5), col));
    for line in text.split_inclusive('\n') {
        let t = line.trim_start();
        if t.starts_with("//") || t.starts_with("--") || t.starts_with('#') && !t.starts_with("#include") && !t.starts_with("#pragma") || t.starts_with("'''") { put(line, cm); continue }
        let mut rest = line;
        while let Some(ch) = rest.chars().next() {
            let n = if ch == '"' || ch == '\'' { rest[1..].find(ch).map(|i| i + 2).unwrap_or(rest.len()) }
                else if ch.is_alphanumeric() || ch == '_' { rest.find(|x: char| !x.is_alphanumeric() && x != '_').unwrap_or(rest.len()) }
                else { rest.find(|x: char| x.is_alphanumeric() || x == '_' || x == '"' || x == '\'').filter(|n| *n > 0).unwrap_or(rest.len()) };
            let w = &rest[..n];
            put(w, if ch == '"' || ch == '\'' { st } else if w.len() > 1 && KW.contains(&format!(" {w} ")) { kw } else { p.text });
            rest = &rest[n..];
        }
    }
    job
}

include!(concat!(env!("OUT_DIR"), "/icons.rs"));
type Cache = std::sync::Mutex<std::collections::HashMap<(String, u32), egui::TextureHandle>>;
/// Dibuja un icono de `assets/icons` centrado en `c`, nítido a cualquier tamaño y del color pedido.
pub fn icon(p: &Painter, c: egui::Pos2, name: &str, size: f32, color: Color32) {
    static CACHE: std::sync::OnceLock<Cache> = std::sync::OnceLock::new();
    let px = (size * p.pixels_per_point()).round().max(8.0) as u32;
    let mut cache = CACHE.get_or_init(Default::default).lock().unwrap();
    let t = cache.entry((name.to_string(), px)).or_insert_with(|| {
        let svg = ICON_FILES.iter().find(|i| i.0 == name).map(|i| i.1).unwrap_or("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 1 1'/>");
        // Blanco puro: el color final se aplica al dibujar.
        let svg = svg.replace("currentColor", "#ffffff");
        let mut img = egui::ColorImage::filled([px as usize, px as usize], Color32::TRANSPARENT);
        if let Ok(tree) = resvg::usvg::Tree::from_str(&svg, &Default::default()) {
            let s = tree.size();
            let k = px as f32 / s.width().max(s.height());
            if let Some(mut m) = resvg::tiny_skia::Pixmap::new(px, px) {
                let t = resvg::tiny_skia::Transform::from_scale(k, k).post_translate((px as f32 - s.width() * k) / 2.0, (px as f32 - s.height() * k) / 2.0);
                resvg::render(&tree, t, &mut m.as_mut());
                img = egui::ColorImage::from_rgba_premultiplied([px as usize, px as usize], m.data());
            }
        }
        p.ctx().load_texture(format!("icono-{name}-{px}"), img, egui::TextureOptions::LINEAR)
    });
    let r = Rect::from_center_size(c, Vec2::splat(px as f32 / p.pixels_per_point()));
    // Se alinea a los puntos de la pantalla para que no se vea borroso.
    let q = p.pixels_per_point();
    let r = r.translate(vec2((r.left() * q).round() / q - r.left(), (r.top() * q).round() / q - r.top()));
    p.image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), color);
}
