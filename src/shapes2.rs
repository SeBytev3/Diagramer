//! Figuras de flujo, estrategia, gráficos, tiempos y pantallas.
use crate::kinds::Shape;
use crate::model::*;
use crate::scene::{Face, Scene};
use crate::shapes::{fill_of, mix, status_color, INK, SOFT};
use egui::{pos2, vec2, Color32, Pos2, Rect, Stroke, StrokeKind, Vec2};

const FS: f32 = 12.5;
const NONE: Color32 = Color32::TRANSPARENT;
const SERIES: [Color32; 8] = [Color32::from_rgb(66, 122, 170), Color32::from_rgb(226, 146, 52), Color32::from_rgb(98, 152, 88), Color32::from_rgb(196, 88, 74), Color32::from_rgb(130, 112, 172), Color32::from_rgb(86, 160, 164), Color32::from_rgb(204, 168, 60), Color32::from_rgb(140, 134, 124)];

/// Contorno de las figuras de una sola pieza, en un rectángulo cualquiera.
pub fn outline(s: Shape, r: Rect) -> Option<Vec<Pos2>> {
    let c = r.center();
    let (w, h) = (r.width(), r.height());
    let k = (w * 0.16).min(h * 0.45);
    let p = |x: f32, y: f32| pos2(r.left() + x, r.top() + y);
    Some(match s {
        Shape::Box | Shape::DoubleBox | Shape::Square | Shape::SubProc | Shape::Banded | Shape::ListCard | Shape::Chart | Shape::Legend | Shape::Timing | Shape::FrameRef | Shape::ImageUi | Shape::TableUi => vec![p(0.0, 0.0), p(w, 0.0), p(w, h), p(0.0, h)],
        Shape::DiamondText => vec![pos2(c.x, r.top()), pos2(r.right(), c.y), pos2(c.x, r.bottom()), pos2(r.left(), c.y)],
        Shape::Para => vec![p(k, 0.0), p(w, 0.0), p(w - k, h), p(0.0, h)],
        Shape::Trap => vec![p(0.0, 0.0), p(w, 0.0), p(w - k, h), p(k, h)],
        Shape::Hex => vec![p(k, 0.0), p(w - k, 0.0), p(w, h / 2.0), p(w - k, h), p(k, h), p(0.0, h / 2.0)],
        Shape::Clip => vec![p(k * 0.6, 0.0), p(w, 0.0), p(w, h - k * 0.6), p(w - k * 0.6, h), p(0.0, h), p(0.0, k * 0.6)],
        Shape::Triangle => vec![pos2(c.x, r.top()), p(w, h), p(0.0, h)],
        Shape::Flag => vec![p(0.0, 0.0), p(w, 0.0), p(w - k * 0.5, h * 0.33), p(w, h * 0.66), p(0.0, h * 0.66)],
        _ => return None,
    })
}
fn arc(c: Pos2, q: f32, a: f32, b: f32) -> Vec<Pos2> {
    let n = (((b - a).abs() * 12.0).ceil() as usize).max(2);
    (0..=n).map(|i| c + Vec2::angled(a + (b - a) * i as f32 / n as f32) * q).collect()
}
fn value(a: &Attribute) -> f32 {
    let f = |s: &str| s.trim().trim_end_matches('%').trim().replace(',', ".").parse::<f32>().ok();
    f(&a.default).or_else(|| f(&a.ty)).unwrap_or(0.0)
}

pub fn draw(sc: &mut Scene, s: Shape, r: Rect, e: &Element, st: Stroke, tx: Color32, ster: &str) {
    let fill = fill_of(e);
    let c = r.center();
    let thin = Stroke::new(1.0, INK);
    let title = |sc: &mut Scene, r: Rect, f: Face| {
        if ster.is_empty() { sc.para_c(r, &e.name, FS, f, tx); } else {
            sc.text_c(r.center().x, r.top(), ster, 10.5, Face::Regular, SOFT);
            sc.para_c(r.with_min_y(r.top() + 13.0), &e.name, FS, f, tx);
        }
    };
    let below = |sc: &mut Scene, y: f32| { for (i, l) in sc.wrap(&e.name, FS, Face::Regular, 150.0).into_iter().take(3).enumerate() { sc.text_c(c.x, y + i as f32 * 16.0, l, FS, Face::Regular, INK) } };
    match s {
        Shape::Circle | Shape::CircleSoft => {
            let f = if s == Shape::CircleSoft { Color32::from_rgba_unmultiplied(fill.r(), fill.g(), fill.b(), 130) } else { fill };
            sc.ellipse(c, r.width() / 2.0, r.height() / 2.0, f, st);
            if s == Shape::CircleSoft { sc.text_c(c.x, r.top() + 14.0, &e.name, FS, Face::Bold, tx) } else { title(sc, r.shrink2(vec2(r.width() * 0.13, r.height() * 0.2)), Face::Regular) }
        }
        Shape::Square | Shape::Triangle => { sc.poly(outline(s, r).unwrap(), fill, st); if s == Shape::Triangle { sc.text_c(c.x, r.bottom() - 21.0, "I", 13.0, Face::Bold, INK) } below(sc, r.bottom() + 3.0) }
        Shape::Hourglass => {
            sc.poly(vec![r.left_top(), r.right_top(), c], fill, st);
            sc.poly(vec![r.left_bottom(), r.right_bottom(), c], fill, st);
            below(sc, r.bottom() + 3.0);
        }
        Shape::Wave => {
            let (n, a) = (18, 5.0);
            // Relleno por franjas: la orilla de abajo no es convexa.
            let at = |i: usize| pos2(r.left() + r.width() * i as f32 / n as f32, r.bottom() - a + a * (i as f32 / n as f32 * std::f32::consts::TAU).sin());
            for i in 0..n { let (p, q) = (at(i), at(i + 1)); sc.poly(vec![pos2(p.x, r.top()), pos2(q.x + 0.4, r.top()), pos2(q.x + 0.4, q.y), p], fill, Stroke::NONE) }
            let mut v: Vec<Pos2> = (0..=n).map(at).collect();
            v.extend([r.right_top(), r.left_top(), at(0)]);
            sc.line(v, st, false);
            title(sc, r.shrink2(vec2(8.0, 9.0)), Face::Regular);
        }
        Shape::Chevron | Shape::Burst => {
            if s == Shape::Chevron {
                let k = (r.height() * 0.36).min(r.width() * 0.25);
                let mid = pos2(r.left() + k, c.y);
                sc.poly(vec![r.left_top(), pos2(r.right() - k, r.top()), pos2(r.right(), c.y), mid], fill, Stroke::NONE);
                sc.poly(vec![mid, pos2(r.right(), c.y), pos2(r.right() - k, r.bottom()), r.left_bottom()], fill, Stroke::NONE);
                sc.line(vec![r.left_top(), pos2(r.right() - k, r.top()), pos2(r.right(), c.y), pos2(r.right() - k, r.bottom()), r.left_bottom(), mid, r.left_top()], st, false);
                title(sc, Rect::from_min_max(pos2(r.left() + k + 4.0, r.top() + 6.0), pos2(r.right() - k, r.bottom() - 6.0)), Face::Bold);
            } else {
                let pt = |i: usize| { let q = if i % 2 == 0 { 1.0 } else { 0.76 }; let a = i as f32 * std::f32::consts::TAU / 24.0; pos2(c.x + a.cos() * r.width() / 2.0 * q, c.y + a.sin() * r.height() / 2.0 * q) };
                for i in 0..24 { sc.poly(vec![c, pt(i), pt((i + 1) % 24)], fill, Stroke::NONE) }
                sc.line((0..=24).map(|i| pt(i % 24)).collect(), st, false);
                title(sc, r.shrink2(vec2(r.width() * 0.17, r.height() * 0.2)), Face::Bold);
            }
        }
        Shape::OpenBox => {
            sc.rect(r, 0.0, fill, Stroke::NONE);
            sc.line(vec![r.right_top(), r.left_top(), r.left_bottom(), r.right_bottom()], st, false);
            sc.seg(pos2(r.left() + 22.0, r.top()), pos2(r.left() + 22.0, r.bottom()), thin);
            sc.para_c(r.with_min_x(r.left() + 26.0), &e.name, FS, Face::Regular, tx);
        }
        Shape::DashFrame => {
            let f = if e.fill.is_some() { Color32::from_rgba_unmultiplied(fill.r(), fill.g(), fill.b(), 150) } else { NONE };
            sc.rect(r, 6.0, f, Stroke::NONE);
            let col = if e.kind == "TmBoundary" { Color32::from_rgb(190, 60, 44) } else { st.color };
            sc.line(vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()], Stroke::new(st.width.max(1.4), col), true);
            sc.text(r.min + vec2(10.0, 6.0), &e.name, FS, Face::Bold, if e.kind == "TmBoundary" { col } else { INK });
        }
        Shape::FrameRef => {
            sc.rect(r, 0.0, fill, st);
            sc.poly(vec![r.left_top(), r.left_top() + vec2(34.0, 0.0), r.left_top() + vec2(34.0, 10.0), r.left_top() + vec2(26.0, 18.0), r.left_top() + vec2(0.0, 18.0)], Color32::from_rgb(232, 238, 246), thin);
            sc.text(r.min + vec2(7.0, 1.0), "ref", 11.5, Face::Bold, INK);
            sc.para_c(r.with_min_y(r.top() + 18.0).shrink(4.0), &e.name, FS, Face::Regular, tx);
        }
        Shape::Banded => {
            sc.rect(r, if e.kind == "Choreography" { 9.0 } else { 0.0 }, fill, st);
            let h = 21.0;
            let rows: Vec<&Attribute> = e.attrs.iter().take(2).collect();
            sc.seg(r.left_top() + vec2(0.0, h), r.right_top() + vec2(0.0, h), thin);
            if e.kind == "Choreography" {
                sc.seg(r.left_bottom() - vec2(0.0, h), r.right_bottom() - vec2(0.0, h), thin);
                for (i, a) in rows.iter().enumerate() { let y = if i == 0 { r.top() + 2.0 } else { r.bottom() - h + 2.0 }; let t = sc.fit(&a.name, 11.0, Face::Regular, r.width() - 10.0); sc.text_c(c.x, y, t, 11.0, Face::Regular, tx) }
                sc.para_c(r.shrink2(vec2(6.0, h + 2.0)), &e.name, FS, Face::Regular, tx);
            } else {
                let t = sc.fit(&e.name, FS, Face::Bold, r.width() - 10.0);
                sc.text_c(c.x, r.top() + 2.0, t, FS, Face::Bold, tx);
                for (i, a) in e.attrs.iter().enumerate() { let y = r.top() + h + 3.0 + i as f32 * 15.0; if y + 14.0 < r.bottom() { let t = sc.fit(&format!("{}: {}", a.name, if a.default.is_empty() { &a.ty } else { &a.default }), 11.0, Face::Regular, r.width() - 12.0); sc.text(pos2(r.left() + 6.0, y), t, 11.0, Face::Regular, tx) } }
            }
        }
        Shape::DoubleBox | Shape::SubProc => {
            sc.rect(r, 0.0, fill, st);
            if s == Shape::DoubleBox { sc.rect(r.shrink(4.0), 0.0, NONE, thin) } else { for x in [r.left() + 9.0, r.right() - 9.0] { sc.seg(pos2(x, r.top()), pos2(x, r.bottom()), thin) } }
            title(sc, r.shrink2(vec2(14.0, 6.0)), Face::Regular);
        }
        Shape::ListCard => {
            sc.rect(r, 4.0, fill, st);
            let t = sc.fit(&e.name, FS + 0.5, Face::Bold, r.width() - 18.0);
            sc.text(r.min + vec2(10.0, 7.0), t, FS + 0.5, Face::Bold, tx);
            let mut y = r.top() + 28.0;
            let notes: Vec<String> = e.attrs.iter().map(|a| if a.default.is_empty() { a.name.clone() } else { format!("{}: {}", a.name, a.default) }).chain(e.notes.lines().map(|l| l.to_string())).collect();
            for n in notes {
                for (i, l) in sc.wrap(&n, 11.5, Face::Regular, r.width() - 32.0).into_iter().enumerate() {
                    if y + 15.0 > r.bottom() { return }
                    if i == 0 { sc.ellipse(pos2(r.left() + 13.0, y + 8.0), 1.8, 1.8, tx, Stroke::NONE) }
                    sc.text(pos2(r.left() + 20.0, y), l, 11.5, Face::Regular, tx);
                    y += 15.5;
                }
            }
        }
        Shape::Flag => {
            let k = Rect::from_min_max(r.min, pos2(r.right(), r.top() + r.height() * 0.66));
            sc.rect(k, 3.0, fill, st);
            sc.seg(k.left_bottom(), r.left_bottom(), Stroke::new(1.6, INK));
            sc.ellipse(r.left_bottom(), 3.5, 3.5, INK, Stroke::NONE);
            sc.para_c(k.shrink(4.0), &e.name, FS, Face::Bold, tx);
        }
        Shape::KanbanCol => {
            sc.rect(r, 5.0, if e.fill.is_some() { fill } else { Color32::from_rgb(244, 247, 250) }, st);
            sc.rect(Rect::from_min_size(r.min, vec2(r.width(), 28.0)), 5.0, Color32::from_rgb(216, 226, 238), thin);
            sc.text(r.min + vec2(10.0, 6.0), &e.name, FS, Face::Bold, INK);
        }
        Shape::Timing => {
            sc.rect(r, 0.0, Color32::WHITE, st);
            let head = 96.0;
            sc.rect(r.with_max_x(r.left() + head), 0.0, fill, thin);
            sc.para_c(Rect::from_min_size(r.min + vec2(4.0, 0.0), vec2(head - 8.0, 34.0)), &e.name, FS, Face::Bold, tx);
            let mut names: Vec<&str> = vec![];
            for a in &e.attrs { if !names.contains(&a.name.as_str()) { names.push(&a.name) } }
            if names.is_empty() { return }
            let top = r.top() + 36.0;
            let gap = (r.bottom() - 22.0 - top) / names.len().max(1) as f32;
            let yy = |n: &str| top + gap * (names.iter().position(|x| *x == n).unwrap_or(0) as f32 + 0.5);
            for n in &names { let t = sc.fit(n, 11.0, Face::Regular, head - 10.0); let w = sc.width(&t, 11.0, Face::Regular); sc.text(pos2(r.left() + head - w - 6.0, yy(n) - 8.0), t, 11.0, Face::Regular, tx) }
            let mut pts: Vec<(f32, f32)> = e.attrs.iter().map(|a| (value(a), yy(&a.name))).collect();
            pts.sort_by(|a, b| a.0.total_cmp(&b.0));
            let last = (pts.last().map(|p| p.0).unwrap_or(0.0) * 1.2).max(1.0);
            let xx = |t: f32| r.left() + head + 8.0 + t / last * (r.width() - head - 22.0);
            let mut line = vec![];
            for (i, p) in pts.iter().enumerate() {
                if i > 0 { line.push(pos2(xx(p.0), pts[i - 1].1)) }
                line.push(pos2(xx(p.0), p.1));
                sc.seg(pos2(xx(p.0), r.bottom() - 18.0), pos2(xx(p.0), r.bottom() - 13.0), thin);
                sc.text_c(xx(p.0), r.bottom() - 14.0, format!("{}", p.0), 9.5, Face::Regular, SOFT);
            }
            if let Some(p) = pts.last() { line.push(pos2(r.right() - 10.0, p.1)) }
            sc.seg(pos2(r.left() + head, r.bottom() - 18.0), pos2(r.right(), r.bottom() - 18.0), thin);
            sc.line(line, Stroke::new(2.0, SERIES[0]), false);
        }
        Shape::Chart => {
            sc.rect(r, 3.0, fill, st);
            sc.text_c(c.x, r.top() + 6.0, &e.name, FS, Face::Bold, tx);
            let v: Vec<(&str, f32)> = e.attrs.iter().map(|a| (a.name.as_str(), value(a).max(0.0))).collect();
            let q = Rect::from_min_max(r.min + vec2(14.0, 30.0), r.max - vec2(14.0, 24.0));
            let max = v.iter().map(|x| x.1).fold(0.0, f32::max);
            if v.is_empty() || max <= 0.0 { sc.para_c(q, "Agrega valores en Contenido", 11.0, Face::Regular, SOFT); return }
            if e.kind == "PieChart" {
                let sum: f32 = v.iter().map(|x| x.1).sum();
                let rad = (q.height() / 2.0).min(q.width() * 0.26);
                let o = pos2(q.left() + rad, q.center().y);
                let mut a = -std::f32::consts::FRAC_PI_2;
                for (i, (n, x)) in v.iter().enumerate() {
                    let b = a + x / sum * std::f32::consts::TAU;
                    // En gajos pequeños: el relleno solo admite figuras convexas.
                    let edge = arc(o, rad, a, b);
                    for w in edge.windows(2) { sc.poly(vec![o, w[0], w[1]], SERIES[i % 8], Stroke::new(0.6, SERIES[i % 8])) }
                    a = b;
                    let y = q.top() + i as f32 * 16.0;
                    if y + 14.0 < r.bottom() { sc.rect(Rect::from_min_size(pos2(o.x + rad + 12.0, y + 3.0), Vec2::splat(9.0)), 1.0, SERIES[i % 8], Stroke::NONE); let t = sc.fit(&format!("{n} {:.0} %", x / sum * 100.0), 10.5, Face::Regular, r.right() - o.x - rad - 34.0); sc.text(pos2(o.x + rad + 26.0, y), t, 10.5, Face::Regular, tx) }
                }
            } else {
                let step = q.width() / v.len() as f32;
                sc.seg(q.left_bottom(), q.right_bottom(), thin);
                let y = |x: f32| q.bottom() - x / max * (q.height() - 14.0);
                let mut line = vec![];
                for (i, (n, x)) in v.iter().enumerate() {
                    let cx = q.left() + step * (i as f32 + 0.5);
                    if e.kind == "BarChart" { sc.rect(Rect::from_min_max(pos2(cx - step * 0.32, y(*x)), pos2(cx + step * 0.32, q.bottom())), 1.0, SERIES[i % 8], Stroke::NONE) } else { line.push(pos2(cx, y(*x))) }
                    sc.text_c(cx, y(*x) - 15.0, format!("{x}"), 10.0, Face::Regular, tx);
                    let t = sc.fit(n, 10.5, Face::Regular, step - 3.0);
                    sc.text_c(cx, q.bottom() + 4.0, t, 10.5, Face::Regular, tx);
                }
                if e.kind == "LineChart" { for p in &line { sc.ellipse(*p, 3.0, 3.0, SERIES[0], Stroke::NONE) } sc.line(line, Stroke::new(2.0, SERIES[0]), false) }
            }
        }
        Shape::Legend => {
            sc.rect(r, 3.0, fill, st);
            sc.text(r.min + vec2(10.0, 6.0), &e.name, FS, Face::Bold, tx);
            for (i, s) in crate::kinds::STATUSES.iter().enumerate() { let y = r.top() + 28.0 + i as f32 * 17.0; if y + 14.0 < r.bottom() { sc.rect(Rect::from_min_size(pos2(r.left() + 10.0, y + 2.0), vec2(16.0, 11.0)), 1.0, status_color(s), Stroke::NONE); sc.text(pos2(r.left() + 33.0, y), *s, 11.0, Face::Regular, tx) } }
        }
        Shape::Phone => {
            sc.rect(r, 24.0, Color32::from_rgb(52, 58, 68), st);
            sc.rect(Rect::from_min_max(r.min + vec2(9.0, 34.0), r.max - vec2(9.0, 40.0)), 3.0, fill, Stroke::NONE);
            sc.rect(Rect::from_center_size(pos2(c.x, r.top() + 11.0), vec2(44.0, 5.0)), 2.5, Color32::from_rgb(110, 118, 130), Stroke::NONE);
            sc.text_c(c.x, r.top() + 16.0, &e.name, 10.5, Face::Bold, Color32::WHITE);
            sc.ellipse(pos2(c.x, r.bottom() - 20.0), 11.0, 11.0, NONE, Stroke::new(1.4, Color32::from_rgb(150, 158, 170)));
        }
        Shape::Radio => { sc.ellipse(pos2(r.left() + 7.0, c.y), 7.0, 7.0, fill, st); sc.ellipse(pos2(r.left() + 7.0, c.y), 3.2, 3.2, INK, Stroke::NONE); sc.text(pos2(r.left() + 21.0, c.y - 9.0), &e.name, FS, Face::Regular, INK) }
        Shape::LabelUi => sc.text(pos2(r.left(), c.y - 9.0), &e.name, FS + 1.0, Face::Regular, INK),
        Shape::SliderUi => { sc.seg(pos2(r.left(), c.y), pos2(r.right(), c.y), Stroke::new(4.0, Color32::from_rgb(206, 214, 224))); sc.seg(pos2(r.left(), c.y), pos2(r.left() + r.width() * 0.6, c.y), Stroke::new(4.0, SERIES[0])); sc.ellipse(pos2(r.left() + r.width() * 0.6, c.y), 8.0, 8.0, Color32::WHITE, thin) }
        Shape::Combo => {
            sc.text(r.min, &e.name, 11.0, Face::Regular, INK);
            let b = Rect::from_min_max(pos2(r.left(), r.top() + 18.0), r.max);
            sc.rect(b, 3.0, fill, Stroke::new(st.width, SOFT));
            sc.poly(vec![pos2(b.right() - 20.0, b.center().y - 3.0), pos2(b.right() - 9.0, b.center().y - 3.0), pos2(b.right() - 14.5, b.center().y + 4.0)], INK, Stroke::NONE);
        }
        Shape::Tabs | Shape::TabsBar => {
            sc.rect(r, 2.0, fill, st);
            let names: Vec<String> = if e.attrs.is_empty() { vec![e.name.clone(), "Otra".into(), "Más".into()] } else { e.attrs.iter().map(|a| a.name.clone()).collect() };
            let mut x = r.left();
            for (i, n) in names.iter().enumerate() {
                let w = sc.width(n, 11.5, Face::Regular) + 22.0;
                if x + w > r.right() { break }
                if s == Shape::Tabs { sc.rect(Rect::from_min_size(pos2(x, r.top()), vec2(w, 25.0)), 0.0, if i == 0 { Color32::WHITE } else { Color32::from_rgb(232, 237, 243) }, thin) }
                sc.text(pos2(x + 11.0, r.top() + 4.0), n, 11.5, if i == 0 { Face::Bold } else { Face::Regular }, INK);
                x += w;
            }
            if s == Shape::Tabs { sc.seg(pos2(x, r.top() + 25.0), pos2(r.right(), r.top() + 25.0), thin) }
        }
        Shape::TableUi => {
            sc.rect(r, 0.0, fill, st);
            let cols: Vec<String> = if e.attrs.is_empty() { vec!["Nombre".into(), "Fecha".into(), "Total".into()] } else { e.attrs.iter().map(|a| a.name.clone()).collect() };
            sc.rect(Rect::from_min_size(r.min, vec2(r.width(), 23.0)), 0.0, Color32::from_rgb(226, 233, 241), thin);
            let w = r.width() / cols.len() as f32;
            for (i, n) in cols.iter().enumerate() {
                let x = r.left() + w * i as f32;
                let t = sc.fit(n, 11.0, Face::Bold, w - 10.0);
                sc.text(pos2(x + 6.0, r.top() + 4.0), t, 11.0, Face::Bold, INK);
                if i > 0 { sc.seg(pos2(x, r.top()), pos2(x, r.bottom()), Stroke::new(0.7, Color32::from_rgb(196, 204, 214))) }
            }
            let mut y = r.top() + 45.0;
            while y < r.bottom() - 4.0 { sc.seg(pos2(r.left(), y), pos2(r.right(), y), Stroke::new(0.7, Color32::from_rgb(196, 204, 214))); y += 22.0 }
        }
        Shape::ImageUi => {
            sc.rect(r, 2.0, Color32::from_rgb(236, 241, 246), st);
            sc.seg(r.left_top(), r.right_bottom(), Stroke::new(0.8, SOFT));
            sc.seg(r.right_top(), r.left_bottom(), Stroke::new(0.8, SOFT));
            let w = sc.width(&e.name, 11.0, Face::Regular) + 10.0;
            sc.rect(Rect::from_center_size(c, vec2(w, 18.0)), 2.0, Color32::WHITE, Stroke::NONE);
            sc.text_c(c.x, c.y - 8.0, &e.name, 11.0, Face::Regular, INK);
        }
        _ => {
            sc.poly(outline(s, r).unwrap_or_else(|| vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()]), fill, st);
            let m = if s == Shape::DiamondText { vec2(r.width() * 0.2, r.height() * 0.22) } else if matches!(s, Shape::Box) { vec2(8.0, 5.0) } else { vec2((r.width() * 0.13).min(r.height() * 0.4), 5.0) };
            title(sc, r.shrink2(m), Face::Regular);
        }
    }
    let _ = mix;
}

/// Lo que trae de entrada una figura que muestra valores, para que no nazca vacía.
pub fn starter(kind: &str) -> Vec<Attribute> {
    let v: &[(&str, &str)] = match kind {
        "BarChart" | "LineChart" | "PieChart" => &[("Uno", "12"), ("Dos", "19"), ("Tres", "8")],
        "TimingLine" => &[("Inactivo", "0"), ("Activo", "3"), ("Espera", "7"), ("Inactivo", "10")],
        "Choreography" => &[("Participante A", ""), ("Participante B", "")],
        "VsProcess" => &[("Tiempo de ciclo", "60 s"), ("Personas", "2")],
        "Strength" | "Weakness" | "Opportunity" | "ThreatCard" | "CanvasBlock" => &[("Primer punto", "")],
        "Persona" => &[("Edad", "34"), ("Meta", "Ahorrar tiempo")],
        _ => &[],
    };
    v.iter().map(|(n, d)| Attribute { name: n.to_string(), default: d.to_string(), ..Default::default() }).collect()
}

pub fn mini(p: &egui::Painter, r: Rect, s: Shape, f: Color32, line: Color32) {
    let st = Stroke::new(1.0, line);
    let b = Rect::from_center_size(r.center(), vec2(r.width() - 1.0, r.height() * 0.74));
    let c = r.center();
    match s {
        Shape::Circle | Shape::CircleSoft | Shape::Radio => { p.circle(c, r.width() * 0.42, f, st); if s == Shape::Radio { p.circle_filled(c, 2.6, line); } }
        Shape::Square => { p.rect(Rect::from_center_size(c, Vec2::splat(8.0)), 0, f, st, StrokeKind::Middle); }
        Shape::Chevron => { p.add(egui::Shape::convex_polygon(vec![b.left_top(), pos2(b.right() - 4.0, b.top()), pos2(b.right(), c.y), pos2(b.right() - 4.0, b.bottom()), b.left_bottom()], f, st)); }
        Shape::Burst => { for i in 0..8 { let a = Vec2::angled(i as f32 * std::f32::consts::TAU / 8.0); p.line_segment([c + a * 3.0, c + a * 7.0], st); } p.circle(c, 3.5, f, st); }
        Shape::Hourglass => { p.add(egui::Shape::convex_polygon(vec![b.left_top(), b.right_top(), c], f, st)); p.add(egui::Shape::convex_polygon(vec![b.left_bottom(), b.right_bottom(), c], f, st)); }
        Shape::Wave => { p.rect(b, 1, f, st, StrokeKind::Middle); p.hline(b.x_range().shrink(3.0), c.y, st); }
        Shape::OpenBox => { p.rect_filled(b, 0, f); p.line(vec![b.right_top(), b.left_top(), b.left_bottom(), b.right_bottom()], st); }
        Shape::DashFrame => { p.extend(egui::Shape::dashed_line(&[b.left_top(), b.right_top(), b.right_bottom(), b.left_bottom(), b.left_top()], st, 2.5, 2.0)); }
        Shape::Chart => { for (i, h) in [5.0, 10.0, 7.5].iter().enumerate() { p.rect_filled(Rect::from_min_max(pos2(b.left() + 1.0 + i as f32 * 5.0, b.bottom() - h), pos2(b.left() + 4.5 + i as f32 * 5.0, b.bottom())), 0, SERIES[i]); } p.hline(b.x_range(), b.bottom(), st); }
        Shape::Legend => { for i in 0..3 { let y = b.top() + 1.5 + i as f32 * 4.5; p.rect_filled(Rect::from_min_size(pos2(b.left(), y), vec2(4.0, 3.0)), 0, SERIES[i]); p.hline(b.left() + 6.0..=b.right(), y + 1.5, st); } }
        Shape::Timing => { p.line(vec![pos2(b.left(), b.bottom() - 2.0), pos2(b.left() + 5.0, b.bottom() - 2.0), pos2(b.left() + 5.0, b.top() + 2.0), pos2(b.right() - 4.0, b.top() + 2.0), pos2(b.right() - 4.0, b.bottom() - 2.0), pos2(b.right(), b.bottom() - 2.0)], st); }
        Shape::Phone => { p.rect(Rect::from_center_size(c, vec2(9.0, 15.0)), 2, f, st, StrokeKind::Middle); }
        Shape::LabelUi => { p.text(c, egui::Align2::CENTER_CENTER, "T", crate::ui::bold(13.0), line); }
        Shape::SliderUi => { p.hline(b.x_range(), c.y, st); p.circle(c, 3.0, f, st); }
        Shape::Combo => { p.rect(b.shrink2(vec2(0.0, 2.0)), 1, f, st, StrokeKind::Middle); p.add(egui::Shape::convex_polygon(vec![c + vec2(2.0, -1.5), c + vec2(6.0, -1.5), c + vec2(4.0, 2.0)], line, Stroke::NONE)); }
        Shape::Banded | Shape::KanbanCol | Shape::Tabs | Shape::TabsBar | Shape::TableUi | Shape::ListCard | Shape::FrameRef => { p.rect(b, 1, f, st, StrokeKind::Middle); p.hline(b.x_range(), b.top() + 4.0, st); if s == Shape::TableUi { p.vline(c.x, b.y_range(), st); } }
        Shape::ImageUi => { p.rect(b, 1, f, st, StrokeKind::Middle); p.line_segment([b.left_top(), b.right_bottom()], st); p.line_segment([b.right_top(), b.left_bottom()], st); }
        _ => { p.add(egui::Shape::convex_polygon(outline(s, b).unwrap_or_else(|| vec![b.left_top(), b.right_top(), b.right_bottom(), b.left_bottom()]), f, st)); if matches!(s, Shape::SubProc | Shape::DoubleBox) { p.rect_stroke(b.shrink(2.5), 0, st, StrokeKind::Middle); } }
    }
}
