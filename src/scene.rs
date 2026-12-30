//! Lista de dibujo en coordenadas del diagrama: se pinta en la ventana y también se exporta a SVG.
use egui::{epaint::PathShape, pos2, vec2, Color32, FontFamily, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind};

pub const BOLD: &str = "bold";
pub const ITALIC: &str = "italic";

#[derive(Clone, Copy, PartialEq)]
pub enum Face { Regular, Bold, Italic, Mono }
impl Face {
    pub fn font(self, size: f32) -> FontId {
        FontId::new(size, match self {
            Face::Regular => FontFamily::Proportional,
            Face::Mono => FontFamily::Monospace,
            Face::Bold => FontFamily::Name(BOLD.into()),
            Face::Italic => FontFamily::Name(ITALIC.into()),
        })
    }
}

#[derive(Clone)]
pub enum Prim {
    Rect { r: Rect, radius: f32, fill: Color32, stroke: Stroke, dash: bool },
    Poly { pts: Vec<Pos2>, fill: Color32, stroke: Stroke, closed: bool, dash: bool },
    Ellipse { c: Pos2, rx: f32, ry: f32, fill: Color32, stroke: Stroke },
    Text { pos: Pos2, text: String, size: f32, face: Face, color: Color32, underline: bool },
}

pub struct Scene {
    pub prims: Vec<Prim>,
    pub ctx: egui::Context,
}

impl Scene {
    pub fn new(ctx: &egui::Context) -> Self {
        Scene { prims: vec![], ctx: ctx.clone() }
    }
    pub fn width(&self, s: &str, size: f32, face: Face) -> f32 {
        self.ctx.fonts_mut(|f| f.layout_no_wrap(s.to_owned(), face.font(size), Color32::BLACK).size().x)
    }
    pub fn wrap(&self, s: &str, size: f32, face: Face, max: f32) -> Vec<String> {
        let mut out = vec![];
        for para in s.split('\n') {
            let mut line = String::new();
            for w in para.split_whitespace() {
                let t = if line.is_empty() { w.to_string() } else { format!("{line} {w}") };
                if !line.is_empty() && self.width(&t, size, face) > max {
                    out.push(std::mem::take(&mut line));
                    line = w.to_string();
                } else {
                    line = t;
                }
            }
            out.push(line);
        }
        out
    }
    /// Recorta el texto con puntos suspensivos para que quepa.
    pub fn fit(&self, s: &str, size: f32, face: Face, max: f32) -> String {
        if self.width(s, size, face) <= max { return s.to_string() }
        let mut t: Vec<char> = s.chars().collect();
        while t.len() > 1 {
            t.pop();
            let c: String = t.iter().collect::<String>() + "…";
            if self.width(&c, size, face) <= max { return c }
        }
        "…".into()
    }
    pub fn rect(&mut self, r: Rect, radius: f32, fill: Color32, stroke: Stroke) {
        self.prims.push(Prim::Rect { r, radius, fill, stroke, dash: false })
    }
    pub fn poly(&mut self, pts: Vec<Pos2>, fill: Color32, stroke: Stroke) {
        self.prims.push(Prim::Poly { pts, fill, stroke, closed: true, dash: false })
    }
    pub fn line(&mut self, pts: Vec<Pos2>, stroke: Stroke, dash: bool) {
        self.prims.push(Prim::Poly { pts, fill: Color32::TRANSPARENT, stroke, closed: false, dash })
    }
    pub fn seg(&mut self, a: Pos2, b: Pos2, stroke: Stroke) {
        self.line(vec![a, b], stroke, false)
    }
    pub fn ellipse(&mut self, c: Pos2, rx: f32, ry: f32, fill: Color32, stroke: Stroke) {
        self.prims.push(Prim::Ellipse { c, rx, ry, fill, stroke })
    }
    pub fn text(&mut self, pos: Pos2, text: impl Into<String>, size: f32, face: Face, color: Color32) {
        let text = text.into();
        if !text.is_empty() { self.prims.push(Prim::Text { pos, text, size, face, color, underline: false }) }
    }
    /// Texto centrado en `cx`, con `y` como borde superior.
    pub fn text_c(&mut self, cx: f32, y: f32, text: impl Into<String>, size: f32, face: Face, color: Color32) {
        let t = text.into();
        let w = self.width(&t, size, face);
        self.text(pos2(cx - w / 2.0, y), t, size, face, color)
    }
    /// Párrafo centrado dentro de un rectángulo; devuelve el alto usado.
    pub fn para_c(&mut self, r: Rect, text: &str, size: f32, face: Face, color: Color32) -> f32 {
        let lh = size * 1.32;
        let lines = self.wrap(text, size, face, r.width().max(10.0));
        let n = ((r.height() / lh).floor() as usize).clamp(1, lines.len().max(1));
        let h = n as f32 * lh;
        let mut y = r.center().y - h / 2.0;
        for l in lines.iter().take(n) {
            let l = self.fit(l, size, face, r.width().max(10.0) + 2.0);
            self.text_c(r.center().x, y, l, size, face, color);
            y += lh;
        }
        h
    }

    /// Vuelve los trazos rectos en trazos a mano. El temblor depende de la posición, así no baila al mover la vista.
    pub fn sketch(&mut self) {
        let wob = |pts: &[Pos2]| -> Vec<Pos2> {
            let mut o = vec![];
            for w in pts.windows(2) {
                let d = w[1] - w[0];
                let n = ((d.length() / 18.0).ceil() as usize).clamp(1, 60);
                let u = if d.length() > 0.1 { d.normalized().rot90() } else { vec2(0.0, 0.0) };
                for i in 0..n {
                    let q = w[0] + d * (i as f32 / n as f32);
                    let h = ((q.x * 12.9898 + q.y * 78.233).sin() * 43758.547).fract();
                    o.push(q + u * h * 1.7);
                }
            }
            o.extend(pts.last());
            o
        };
        let mut out = vec![];
        for p in std::mem::take(&mut self.prims) {
            match p {
                Prim::Rect { r, radius, fill, stroke, dash } if stroke.width > 0.0 => {
                    out.push(Prim::Rect { r, radius, fill, stroke: Stroke::NONE, dash: false });
                    out.push(Prim::Poly { pts: wob(&[r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()]), fill: Color32::TRANSPARENT, stroke, closed: false, dash });
                }
                Prim::Poly { mut pts, fill, stroke, closed, dash } if stroke.width > 0.0 => {
                    if closed { out.push(Prim::Poly { pts: pts.clone(), fill, stroke: Stroke::NONE, closed, dash: false }); pts.push(pts[0]) }
                    out.push(Prim::Poly { pts: wob(&pts), fill: Color32::TRANSPARENT, stroke, closed: false, dash });
                }
                p => out.push(p),
            }
        }
        self.prims = out;
    }
    pub fn paint(&self, p: &Painter, view: &View) {
        let z = view.zoom;
        let clip = p.clip_rect().expand(40.0);
        let sk = |s: Stroke| Stroke::new((s.width * z).clamp(0.6, 6.0).max(if s.width > 0.0 { 0.8 } else { 0.0 }), s.color);
        for pr in &self.prims {
            match pr {
                Prim::Rect { r, radius, fill, stroke, dash } => {
                    let q = view.rect(*r);
                    if !clip.intersects(q) { continue }
                    let rad = (radius * z).min(120.0) as u8;
                    if *dash {
                        p.rect_filled(q, rad, *fill);
                        let c = [q.left_top(), q.right_top(), q.right_bottom(), q.left_bottom(), q.left_top()];
                        p.extend(Shape::dashed_line(&c, sk(*stroke), 6.0 * z.max(0.5), 4.0 * z.max(0.5)));
                    } else if stroke.width > 0.0 {
                        p.rect(q, rad, *fill, sk(*stroke), StrokeKind::Middle);
                    } else {
                        p.rect_filled(q, rad, *fill);
                    }
                }
                Prim::Poly { pts, fill, stroke, closed, dash } => {
                    let v: Vec<Pos2> = pts.iter().map(|a| view.to_screen(*a)).collect();
                    if !clip.intersects(Rect::from_points(&v)) { continue }
                    if *dash {
                        p.extend(Shape::dashed_line(&v, sk(*stroke), 6.0 * z.max(0.5), 4.0 * z.max(0.5)));
                    } else {
                        p.add(PathShape { points: v, closed: *closed, fill: *fill, stroke: sk(*stroke).into() });
                    }
                }
                Prim::Ellipse { c, rx, ry, fill, stroke } => {
                    let n = 48;
                    let v: Vec<Pos2> = (0..n).map(|i| {
                        let a = i as f32 / n as f32 * std::f32::consts::TAU;
                        view.to_screen(pos2(c.x + rx * a.cos(), c.y + ry * a.sin()))
                    }).collect();
                    if !clip.intersects(Rect::from_points(&v)) { continue }
                    p.add(PathShape { points: v, closed: true, fill: *fill, stroke: sk(*stroke).into() });
                }
                Prim::Text { pos, text, size, face, color, underline } => {
                    let s = size * z;
                    if s < 3.0 { continue }
                    let q = view.to_screen(*pos);
                    if q.y > clip.bottom() || q.y < clip.top() - 60.0 || q.x > clip.right() { continue }
                    // El tamaño se redondea a medios puntos para no llenar la memoria de letras.
                    let g = p.layout_no_wrap(text.clone(), face.font((s * 2.0).round() / 2.0), *color);
                    let w = g.size();
                    p.galley(q, g, *color);
                    if *underline {
                        p.line_segment([q + vec2(0.0, w.y - 1.0), q + vec2(w.x, w.y - 1.0)], Stroke::new(1.0, *color));
                    }
                }
            }
        }
    }

    pub fn bounds(&self) -> Rect {
        let mut b = Rect::NOTHING;
        for p in &self.prims {
            match p {
                Prim::Rect { r, .. } => b = b.union(*r),
                Prim::Poly { pts, .. } => for q in pts { b.extend_with(*q) },
                Prim::Ellipse { c, rx, ry, .. } => b = b.union(Rect::from_center_size(*c, vec2(rx * 2.0, ry * 2.0))),
                Prim::Text { pos, text, size, face, .. } => {
                    b = b.union(Rect::from_min_size(*pos, vec2(self.width(text, *size, *face), size * 1.3)))
                }
            }
        }
        if b.is_positive() { b } else { Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0)) }
    }

    pub fn to_svg(&self, title: &str) -> String {
        use std::fmt::Write;
        let b = self.bounds().expand(20.0);
        let mut o = String::new();
        let _ = write!(o, r#"<svg xmlns="http://www.w3.org/2000/svg" width="{:.0}" height="{:.0}" viewBox="{:.1} {:.1} {:.1} {:.1}"><title>{}</title><rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" fill="white"/>"#,
            b.width(), b.height(), b.min.x, b.min.y, b.width(), b.height(), esc(title), b.min.x, b.min.y, b.width(), b.height());
        let st = |s: &Stroke, d: bool| if s.width <= 0.0 { "stroke=\"none\"".to_string() } else {
            format!("stroke=\"{}\" stroke-width=\"{:.2}\"{}", hex(s.color), s.width, if d { " stroke-dasharray=\"6 4\"" } else { "" })
        };
        for p in &self.prims {
            let _ = match p {
                Prim::Rect { r, radius, fill, stroke, dash } => write!(o, r#"<rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="{:.1}" {} {}/>"#,
                    r.min.x, r.min.y, r.width(), r.height(), radius, paint(*fill), st(stroke, *dash)),
                Prim::Poly { pts, fill, stroke, closed, dash } => {
                    let s: Vec<String> = pts.iter().map(|p| format!("{:.1},{:.1}", p.x, p.y)).collect();
                    write!(o, r#"<{} points="{}" {} {}/>"#, if *closed { "polygon" } else { "polyline" }, s.join(" "), paint(*fill), st(stroke, *dash))
                }
                Prim::Ellipse { c, rx, ry, fill, stroke } => write!(o, r#"<ellipse cx="{:.1}" cy="{:.1}" rx="{:.1}" ry="{:.1}" {} {}/>"#, c.x, c.y, rx, ry, paint(*fill), st(stroke, false)),
                Prim::Text { pos, text, size, face, color, underline } => write!(o,
                    r#"<text x="{:.1}" y="{:.1}" font-family="{}" font-size="{:.1}"{}{}{} fill="{}" xml:space="preserve">{}</text>"#,
                    pos.x, pos.y + size * 1.06, if *face == Face::Mono { "Consolas, monospace" } else { "Segoe UI, Arial, sans-serif" }, size,
                    if *face == Face::Bold { " font-weight=\"600\"" } else { "" }, if *face == Face::Italic { " font-style=\"italic\"" } else { "" },
                    if *underline { " text-decoration=\"underline\"" } else { "" }, hex(*color), esc(text)),
            };
        }
        o.push_str("</svg>");
        o
    }
}

fn hex(c: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
}
fn paint(c: Color32) -> String {
    if c.a() == 0 { "fill=\"none\"".into() } else if c.a() < 255 { let [r, g, b, a] = c.to_srgba_unmultiplied(); format!("fill=\"#{r:02x}{g:02x}{b:02x}\" fill-opacity=\"{:.2}\"", a as f32 / 255.0) } else { format!("fill=\"{}\"", hex(c)) }
}
pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Convierte un SVG en una imagen PNG al doble de resolución.
pub fn svg_to_png(svg: &str, scale: f32) -> Result<Vec<u8>, String> {
    use resvg::{tiny_skia, usvg};
    let mut opt = usvg::Options::default();
    let db = opt.fontdb_mut();
    let mut n = 0;
    for f in ["segoeui.ttf", "seguisb.ttf", "segoeuib.ttf", "segoeuii.ttf", "consola.ttf"] {
        if db.load_font_file(format!("C:\\Windows\\Fonts\\{f}")).is_ok() { n += 1 }
    }
    if n == 0 { db.load_system_fonts() }
    let tree = usvg::Tree::from_str(svg, &opt).map_err(|e| e.to_string())?;
    let s = tree.size();
    // Un diagrama gigante se reduce para que la imagen quepa en memoria.
    let k = scale.min(12000.0 / s.width().max(s.height()));
    let mut px = tiny_skia::Pixmap::new((s.width() * k).ceil() as u32, (s.height() * k).ceil() as u32).ok_or("Tamaño de imagen no válido")?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(k, k), &mut px.as_mut());
    px.encode_png().map_err(|e| e.to_string())
}

/// Posición y ampliación de la vista de un diagrama.
#[derive(Clone, Copy)]
pub struct View {
    pub origin: Pos2,
    pub pan: egui::Vec2,
    pub zoom: f32,
}
impl View {
    pub fn to_screen(&self, p: Pos2) -> Pos2 {
        self.origin + self.pan + p.to_vec2() * self.zoom
    }
    pub fn to_world(&self, p: Pos2) -> Pos2 {
        ((p - self.origin - self.pan) / self.zoom).to_pos2()
    }
    pub fn rect(&self, r: Rect) -> Rect {
        Rect::from_min_max(self.to_screen(r.min), self.to_screen(r.max))
    }
}
